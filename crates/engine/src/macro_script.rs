//! Sandboxed Folio Macro Script engine (`View › Macros › Script Editor`).
//!
//! Executes pure-Rust, local-first document automation scripts without arbitrary OS/file access.
//! Supports variables (`let name = "val"` / `Dim name = "val"`), string interpolation (`${name}`),
//! loops (`repeat N { ... }`, `for i in 1..=N { ... }`, VBA-style `For i = 1 To N ... Next`),
//! conditionals (`if contains("text") { ... } else { ... }`, `if empty`, `if words > N`),
//! Word-style document commands (`insert`, `newPara`, `replaceAll`, `bold`, `italic`, `font`,
//! `color`, `align`, `style`, `heading`, `table`, `comment`, `selectAll`), and safe invocation
//! of engine commands via `run("command.id", { ... })`.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordcraft_doc::StoryRef;

use crate::{CmdError, Session};

/// Maximum script size in bytes (64 KiB).
pub const MAX_SCRIPT_BYTES: usize = 64 * 1024;
/// Maximum total statement/command operations executed per script run.
pub const MAX_SCRIPT_OPS: usize = 5_000;
/// Maximum nested loop/conditional depth.
pub const MAX_BLOCK_DEPTH: usize = 8;
/// Maximum iterations allowed for any single loop.
pub const MAX_LOOP_ITERS: usize = 1_000;
/// Maximum number of variables in script scope.
pub const MAX_SCRIPT_VARS: usize = 128;

/// Built-in starter scripts shown in Folio's Macro Script Editor.
pub const SCRIPT_TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "Signature Block",
        "Insert a formatted author sign-off block",
        "// Insert a formatted signature block\nlet author = \"Tervixa Corp\"\nlet role = \"Document Engineering\"\nnewPara()\ninsert(\"Best regards,\")\nnewPara()\nbold(true)\ninsert(\"${author}\")\nbold(false)\nnewPara()\nitalic(true)\ninsert(\"${role}\")\nitalic(false)\n",
    ),
    (
        "Batch Find & Replace",
        "Normalize common abbreviations across the whole document",
        "// Batch replace abbreviations across the document\nreplaceAll(\"TBD\", \"To Be Confirmed\")\nreplaceAll(\"WIP\", \"In Progress\")\nreplaceAll(\"ASAP\", \"As Soon As Possible\")\nlog(\"Batch replacements completed\")\n",
    ),
    (
        "Numbered Action List",
        "Generate a numbered checklist using a loop and variables",
        "// Create a structured action checklist\nlet title = \"Action Items\"\nheading(2)\ninsert(\"${title}\")\nnewPara()\nstyle(\"Normal\")\nfor i in 1..=5 {\n    insert(\"${i}. [ ] Milestone ${i} deliverable\")\n    newPara()\n}\n",
    ),
    (
        "Executive Report Skeleton",
        "Build a structured report with headings, summary, and KPI table",
        "// Build an executive report skeleton\nlet quarter = \"Q4 2026\"\nheading(1)\ninsert(\"Executive Report — ${quarter}\")\nnewPara()\nstyle(\"Normal\")\ninsert(\"Prepared with Folio by Tervixa Corp.\")\nnewPara()\nheading(2)\ninsert(\"Key Metrics\")\nnewPara()\nstyle(\"Normal\")\ntable(3, 3)\n",
    ),
];

/// Outcome of executing a Folio Macro Script.
#[derive(Clone, Debug)]
pub struct ScriptOutcome {
    pub ops: usize,
    pub vars: BTreeMap<String, String>,
    pub log: Vec<String>,
}

#[derive(Clone, Debug)]
enum Stmt {
    Let { name: String, expr: String },
    Call { name: String, raw_args: String },
    Repeat { count_expr: String, body: Vec<Stmt> },
    ForRange { var: String, start_expr: String, end_expr: String, inclusive: bool, body: Vec<Stmt> },
    If { cond: String, then_body: Vec<Stmt>, else_body: Vec<Stmt> },
}

/// Commands blocked from `run(...)` inside macro scripts to prevent recursion or filesystem escape.
fn is_blocked_command(id: &str) -> bool {
    matches!(
        id,
        "tools.runScript"
            | "tools.macros"
            | "tools.recordMacro"
            | "file.open"
            | "file.save"
            | "file.saveAs"
            | "file.export"
            | "file.closeDocument"
            | "file.exit"
            | "collab.host"
            | "collab.join"
    )
}

/// Parses and executes a sandboxed Folio Macro Script against `session`.
pub fn execute(session: &mut Session, source: &str) -> Result<ScriptOutcome, CmdError> {
    if source.len() > MAX_SCRIPT_BYTES {
        return Err(CmdError::Params(format!("macro script exceeds {MAX_SCRIPT_BYTES} bytes")));
    }
    let lines = preprocess_lines(source);
    let mut cursor = 0usize;
    let stmts = parse_block(&lines, &mut cursor, 0, false)?;
    if cursor < lines.len() {
        return Err(CmdError::Params(format!("unexpected closing block at line {}", cursor + 1)));
    }
    let mut ctx = ExecCtx { vars: BTreeMap::new(), log: Vec::new(), ops: 0 };
    ctx.vars.insert("author".into(), session.author.clone());
    exec_block(session, &stmts, &mut ctx, 0)?;
    Ok(ScriptOutcome { ops: ctx.ops, vars: ctx.vars, log: ctx.log })
}

struct ExecCtx {
    vars: BTreeMap<String, String>,
    log: Vec<String>,
    ops: usize,
}

impl ExecCtx {
    fn bump_op(&mut self) -> Result<(), CmdError> {
        self.ops = self.ops.saturating_add(1);
        if self.ops > MAX_SCRIPT_OPS {
            return Err(CmdError::Failed(format!("macro script exceeded limit of {MAX_SCRIPT_OPS} operations")));
        }
        Ok(())
    }

    fn set_var(&mut self, name: String, value: String) -> Result<(), CmdError> {
        if !self.vars.contains_key(&name) && self.vars.len() >= MAX_SCRIPT_VARS {
            return Err(CmdError::Failed(format!("macro script exceeded limit of {MAX_SCRIPT_VARS} variables")));
        }
        self.vars.insert(name, value);
        Ok(())
    }
}

fn preprocess_lines(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in source.lines() {
        let trimmed = strip_comment(raw).trim();
        if trimmed.is_empty() {
            continue;
        }
        // Split inline `} else {` onto separate logical lines for clean block parsing.
        if trimmed.starts_with('}') && trimmed.len() > 1 {
            out.push("}".to_string());
            let rest = trimmed.get(1..).unwrap_or("").trim();
            if !rest.is_empty() {
                out.push(rest.to_string());
            }
        } else {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while let Some(&b) = bytes.get(i) {
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if b == b'\\' && in_quotes {
            escaped = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }
        if !in_quotes {
            if b == b'#' || (b == b'\'' && i == line.len().saturating_sub(line.trim_start().len())) {
                return line.get(..i).unwrap_or("");
            }
            if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                return line.get(..i).unwrap_or("");
            }
        }
        i += 1;
    }
    line
}

fn parse_block(lines: &[String], cursor: &mut usize, depth: usize, expect_end: bool) -> Result<Vec<Stmt>, CmdError> {
    if depth > MAX_BLOCK_DEPTH {
        return Err(CmdError::Params(format!("macro script nesting exceeds {MAX_BLOCK_DEPTH} levels")));
    }
    let mut out = Vec::new();
    while let Some(line) = lines.get(*cursor) {
        let lower = line.to_ascii_lowercase();
        if line == "}" || lower == "end" || lower == "next" || lower.starts_with("next ") || lower == "end if" || lower == "endif" {
            if expect_end {
                *cursor += 1;
                return Ok(out);
            }
            return Err(CmdError::Params(format!("unexpected `{line}`")));
        }
        if lower == "else" || lower == "else {" || lower == "else{" {
            if expect_end {
                return Ok(out);
            }
            return Err(CmdError::Params("unexpected `else` without matching `if`".into()));
        }
        *cursor += 1;
        out.push(parse_stmt(line, lines, cursor, depth)?);
    }
    if expect_end {
        return Err(CmdError::Params("unclosed block: expected `}`, `end`, or `Next`".into()));
    }
    Ok(out)
}

fn parse_stmt(line: &str, lines: &[String], cursor: &mut usize, depth: usize) -> Result<Stmt, CmdError> {
    let clean = line.trim().trim_end_matches(';').trim();
    let lower = clean.to_ascii_lowercase();

    if let Some(rest) = strip_keyword(clean, "let").or_else(|| strip_keyword(clean, "set")).or_else(|| strip_keyword(clean, "dim")) {
        let (name, expr) = rest.split_once('=').ok_or_else(|| CmdError::Params(format!("expected `=` in `{clean}`")))?;
        let var = name.trim();
        if !is_ident(var) {
            return Err(CmdError::Params(format!("invalid variable name `{var}`")));
        }
        return Ok(Stmt::Let { name: var.to_string(), expr: expr.trim().to_string() });
    }
    if let Some(rest) = strip_keyword(clean, "repeat") {
        let count_expr = rest.trim_end_matches('{').trim().to_string();
        let body = parse_block(lines, cursor, depth + 1, true)?;
        return Ok(Stmt::Repeat { count_expr, body });
    }
    if let Some(rest) = strip_keyword(clean, "for") {
        return parse_for(rest, lines, cursor, depth);
    }
    if let Some(rest) = strip_keyword(clean, "if") {
        let cond = rest.trim_end_matches('{').trim();
        let cond = strip_suffix_ci(cond, " then").unwrap_or(cond).trim().to_string();
        let then_body = parse_block(lines, cursor, depth + 1, true)?;
        let else_body = if let Some(next_line) = lines.get(*cursor) {
            let nl = next_line.to_ascii_lowercase();
            if nl == "else" || nl == "else {" || nl == "else{" {
                *cursor += 1;
                parse_block(lines, cursor, depth + 1, true)?
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        return Ok(Stmt::If { cond, then_body, else_body });
    }
    if lower.starts_with("sub ") || lower == "end sub" {
        return Ok(Stmt::Call { name: "noop".into(), raw_args: String::new() });
    }
    parse_call(clean)
}

fn parse_for(rest: &str, lines: &[String], cursor: &mut usize, depth: usize) -> Result<Stmt, CmdError> {
    let header = rest.trim_end_matches('{').trim();
    // Modern: `for i in 1..=5` or `for i in 1..5`
    if let Some((var_part, range_part)) = split_keyword_ci(header, " in ") {
        let var = var_part.trim();
        if !is_ident(var) {
            return Err(CmdError::Params(format!("invalid loop variable `{var}`")));
        }
        let (start, end, inclusive) = if let Some((a, b)) = range_part.split_once("..=") {
            (a.trim().to_string(), b.trim().to_string(), true)
        } else if let Some((a, b)) = range_part.split_once("..") {
            (a.trim().to_string(), b.trim().to_string(), false)
        } else {
            return Err(CmdError::Params(format!("expected `start..=end` or `start..end` in `for {header}`")));
        };
        let body = parse_block(lines, cursor, depth + 1, true)?;
        return Ok(Stmt::ForRange { var: var.to_string(), start_expr: start, end_expr: end, inclusive, body });
    }
    // Classic VBA: `For i = 1 To 5`
    if let Some((var_part, rhs)) = header.split_once('=')
        && let Some((start_part, end_part)) = split_keyword_ci(rhs, " to ")
    {
        let var = var_part.trim();
        if !is_ident(var) {
            return Err(CmdError::Params(format!("invalid loop variable `{var}`")));
        }
        let body = parse_block(lines, cursor, depth + 1, true)?;
        return Ok(Stmt::ForRange {
            var: var.to_string(),
            start_expr: start_part.trim().to_string(),
            end_expr: end_part.trim().to_string(),
            inclusive: true,
            body,
        });
    }
    Err(CmdError::Params(format!("unsupported `for` syntax: `{header}`")))
}

fn parse_call(line: &str) -> Result<Stmt, CmdError> {
    if let Some(open) = line.find('(') {
        if !line.ends_with(')') {
            return Err(CmdError::Params(format!("missing closing `)` in `{line}`")));
        }
        let name = line.get(..open).unwrap_or("").trim();
        let raw_args = line.get(open + 1..line.len().saturating_sub(1)).unwrap_or("").trim();
        if !is_ident(name) {
            return Err(CmdError::Params(format!("invalid command name `{name}`")));
        }
        return Ok(Stmt::Call { name: name.to_ascii_lowercase(), raw_args: raw_args.to_string() });
    }
    if is_ident(line) {
        return Ok(Stmt::Call { name: line.to_ascii_lowercase(), raw_args: String::new() });
    }
    Err(CmdError::Params(format!("could not parse macro statement `{line}`")))
}

fn exec_block(session: &mut Session, stmts: &[Stmt], ctx: &mut ExecCtx, depth: usize) -> Result<(), CmdError> {
    if depth > MAX_BLOCK_DEPTH {
        return Err(CmdError::Failed(format!("macro recursion exceeded {MAX_BLOCK_DEPTH}")));
    }
    for stmt in stmts {
        ctx.bump_op()?;
        match stmt {
            Stmt::Let { name, expr } => {
                let value = eval_expr(expr, &ctx.vars);
                ctx.set_var(name.clone(), value)?;
            }
            Stmt::Repeat { count_expr, body } => {
                let n = eval_int(count_expr, &ctx.vars)?;
                if n < 0 || n as usize > MAX_LOOP_ITERS {
                    return Err(CmdError::Params(format!("repeat count `{n}` must be 0..={MAX_LOOP_ITERS}")));
                }
                for _ in 0..n {
                    exec_block(session, body, ctx, depth + 1)?;
                }
            }
            Stmt::ForRange { var, start_expr, end_expr, inclusive, body } => {
                let start = eval_int(start_expr, &ctx.vars)?;
                let end = eval_int(end_expr, &ctx.vars)?;
                let upper = if *inclusive { end.saturating_add(1) } else { end };
                let count = upper.saturating_sub(start).max(0);
                if count as usize > MAX_LOOP_ITERS {
                    return Err(CmdError::Params(format!("for loop exceeds limit of {MAX_LOOP_ITERS} iterations")));
                }
                for val in start..upper {
                    ctx.set_var(var.clone(), val.to_string())?;
                    exec_block(session, body, ctx, depth + 1)?;
                }
            }
            Stmt::If { cond, then_body, else_body } => {
                let branch = if eval_cond(session, cond, &ctx.vars)? { then_body } else { else_body };
                exec_block(session, branch, ctx, depth + 1)?;
            }
            Stmt::Call { name, raw_args } => {
                exec_call(session, name, raw_args, ctx)?;
            }
        }
    }
    Ok(())
}

fn exec_call(session: &mut Session, name: &str, raw_args: &str, ctx: &mut ExecCtx) -> Result<(), CmdError> {
    let args = split_args(raw_args)?;
    match name {
        "noop" => Ok(()),
        "insert" | "type" => {
            let text = arg_str(&args, 0, &ctx.vars)?;
            let _ = session.run("text.insert", &json!({"text": text}))?;
            Ok(())
        }
        "newpara" | "newline" => {
            let _ = session.run("text.newParagraph", &json!({}))?;
            Ok(())
        }
        "pagebreak" => {
            let _ = session.run("insert.pageBreak", &json!({}))?;
            Ok(())
        }
        "selectall" => {
            let _ = session.run("select.all", &json!({}))?;
            Ok(())
        }
        "select" => {
            let text = arg_str(&args, 0, &ctx.vars)?;
            let _ = session.run("edit.find", &json!({"text": text}))?;
            Ok(())
        }
        "replace" => {
            let find = arg_str(&args, 0, &ctx.vars)?;
            let with = arg_str(&args, 1, &ctx.vars)?;
            let _ = session.run("edit.find", &json!({"text": find}))?;
            let _ = session.run("edit.replace", &json!({"text": find, "with": with}))?;
            Ok(())
        }
        "replaceall" => {
            let find = arg_str(&args, 0, &ctx.vars)?;
            let with = arg_str(&args, 1, &ctx.vars)?;
            let _ = session.run("edit.replaceAll", &json!({"text": find, "with": with}))?;
            Ok(())
        }
        "bold" | "italic" | "underline" => {
            let cmd = format!("format.{name}");
            let params = if args.is_empty() { json!({}) } else { json!({"value": arg_bool(&args, 0, &ctx.vars)?}) };
            let _ = session.run(&cmd, &params)?;
            Ok(())
        }
        "font" => {
            let font_name = arg_str(&args, 0, &ctx.vars)?;
            let _ = session.run("format.font", &json!({"name": font_name}))?;
            if args.len() >= 2 {
                let sz = arg_f64(&args, 1, &ctx.vars)?;
                let _ = session.run("format.size", &json!({"size": sz}))?;
            }
            Ok(())
        }
        "fontsize" | "size" => {
            let sz = arg_f64(&args, 0, &ctx.vars)?;
            let _ = session.run("format.size", &json!({"size": sz}))?;
            Ok(())
        }
        "color" => {
            let c = arg_str(&args, 0, &ctx.vars)?;
            let clean = c.trim_start_matches('#');
            let _ = session.run("format.color", &json!({"color": clean}))?;
            Ok(())
        }
        "align" => {
            let a = arg_str(&args, 0, &ctx.vars)?;
            let _ = session.run("para.align", &json!({"value": a.to_ascii_lowercase()}))?;
            Ok(())
        }
        "style" => {
            let st = arg_str(&args, 0, &ctx.vars)?;
            let _ = session.run("styles.apply", &json!({"style": st}))?;
            Ok(())
        }
        "heading" => {
            let lvl = arg_int(&args, 0, &ctx.vars)?;
            if !(1..=9).contains(&lvl) {
                return Err(CmdError::Params("heading level must be 1..=9".into()));
            }
            let _ = session.run("styles.apply", &json!({"style": format!("Heading {lvl}")}))?;
            Ok(())
        }
        "table" => {
            let rows = arg_int(&args, 0, &ctx.vars)?;
            let cols = arg_int(&args, 1, &ctx.vars)?;
            let _ = session.run("insert.table", &json!({"rows": rows, "cols": cols}))?;
            Ok(())
        }
        "comment" => {
            let text = arg_str(&args, 0, &ctx.vars)?;
            let _ = session.run("review.newComment", &json!({"text": text}))?;
            Ok(())
        }
        "log" => {
            let msg = arg_str(&args, 0, &ctx.vars)?;
            if ctx.log.len() < 128 {
                ctx.log.push(msg);
            }
            Ok(())
        }
        "run" => {
            let cmd = arg_str(&args, 0, &ctx.vars)?;
            if is_blocked_command(&cmd) {
                return Err(CmdError::Disabled(format!("command `{cmd}` is blocked inside sandboxed macro scripts")));
            }
            let params: Value = match args.get(1) {
                Some(raw) => {
                    let expanded = interpolate(raw.trim(), &ctx.vars);
                    serde_json::from_str(&expanded).map_err(|e| CmdError::Params(format!("invalid JSON params for `{cmd}`: {e}")))?
                }
                None => json!({}),
            };
            let _ = session.run(&cmd, &params)?;
            Ok(())
        }
        other => Err(CmdError::Params(format!("unknown macro script action `{other}`"))),
    }
}

fn eval_cond(session: &Session, cond: &str, vars: &BTreeMap<String, String>) -> Result<bool, CmdError> {
    let trimmed = cond.trim();
    if let Some(inner) = trimmed.strip_prefix('!').or_else(|| strip_keyword(trimmed, "not")) {
        return Ok(!eval_cond(session, inner, vars)?);
    }
    let lower = trimmed.to_ascii_lowercase();
    let text = session.doc.plain_text(StoryRef::Body);
    if lower == "empty" {
        return Ok(text.trim().is_empty());
    }
    if lower == "true" {
        return Ok(true);
    }
    if lower == "false" {
        return Ok(false);
    }
    if let Some(open) = trimmed.find('(')
        && trimmed.ends_with(')')
    {
        let fn_name = trimmed.get(..open).unwrap_or("").trim().to_ascii_lowercase();
        let raw = trimmed.get(open + 1..trimmed.len().saturating_sub(1)).unwrap_or("");
        if fn_name == "contains" {
            let args = split_args(raw)?;
            let needle = arg_str(&args, 0, vars)?;
            return Ok(text.contains(&needle));
        }
    }
    for op in [">=", "<=", "==", "!=", ">", "<"] {
        if let Some((lhs, rhs)) = trimmed.split_once(op) {
            let left = eval_metric_or_value(lhs.trim(), &text, vars);
            let right = eval_metric_or_value(rhs.trim(), &text, vars);
            if let (Ok(a), Ok(b)) = (left.parse::<i64>(), right.parse::<i64>()) {
                return Ok(match op {
                    ">=" => a >= b,
                    "<=" => a <= b,
                    "==" => a == b,
                    "!=" => a != b,
                    ">" => a > b,
                    "<" => a < b,
                    _ => false,
                });
            }
            return Ok(match op {
                "==" => left == right,
                "!=" => left != right,
                _ => false,
            });
        }
    }
    Err(CmdError::Params(format!("unsupported condition `{cond}`")))
}

fn eval_metric_or_value(token: &str, body_text: &str, vars: &BTreeMap<String, String>) -> String {
    match token.to_ascii_lowercase().as_str() {
        "words" => wordcraft_doc::count_words(body_text).to_string(),
        "chars" => wordcraft_doc::count_chars(body_text).to_string(),
        _ => eval_expr(token, vars),
    }
}

fn eval_expr(expr: &str, vars: &BTreeMap<String, String>) -> String {
    let t = expr.trim();
    if let Some(s) = unquote(t) {
        return interpolate(&s, vars);
    }
    if let Some((a, b)) = t.split_once(" + ")
        && let (Ok(x), Ok(y)) = (eval_expr(a, vars).parse::<i64>(), eval_expr(b, vars).parse::<i64>())
    {
        return (x.saturating_add(y)).to_string();
    }
    if let Some((a, b)) = t.split_once(" - ")
        && let (Ok(x), Ok(y)) = (eval_expr(a, vars).parse::<i64>(), eval_expr(b, vars).parse::<i64>())
    {
        return (x.saturating_sub(y)).to_string();
    }
    if let Some(val) = vars.get(t) {
        return val.clone();
    }
    interpolate(t, vars)
}

fn eval_int(expr: &str, vars: &BTreeMap<String, String>) -> Result<i64, CmdError> {
    let val = eval_expr(expr, vars);
    val.trim().parse::<i64>().map_err(|_| CmdError::Params(format!("expected integer, got `{val}`")))
}

fn interpolate(input: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find("${") {
        out.push_str(rest.get(..pos).unwrap_or(""));
        let after = rest.get(pos + 2..).unwrap_or("");
        if let Some(end) = after.find('}') {
            let key = after.get(..end).unwrap_or("").trim();
            if let Some(v) = vars.get(key) {
                out.push_str(v);
            }
            rest = after.get(end + 1..).unwrap_or("");
        } else {
            out.push_str("${");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn unquote(s: &str) -> Option<String> {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = s.get(1..s.len() - 1)?;
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        return Some(out);
    }
    None
}

fn split_args(raw: &str) -> Result<Vec<String>, CmdError> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    let mut brace_depth = 0usize;
    let mut bracket_depth = 0usize;
    for ch in raw.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            cur.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            cur.push(ch);
            continue;
        }
        if !in_quotes {
            match ch {
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '[' => bracket_depth += 1,
                ']' => bracket_depth = bracket_depth.saturating_sub(1),
                ',' if brace_depth == 0 && bracket_depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur.clear();
                    continue;
                }
                _ => {}
            }
        }
        cur.push(ch);
    }
    if in_quotes {
        return Err(CmdError::Params("unterminated string literal in macro script".into()));
    }
    out.push(cur.trim().to_string());
    Ok(out)
}

fn arg_str(args: &[String], idx: usize, vars: &BTreeMap<String, String>) -> Result<String, CmdError> {
    let raw = args.get(idx).ok_or_else(|| CmdError::Params(format!("missing argument #{}", idx + 1)))?;
    Ok(eval_expr(raw, vars))
}

fn arg_int(args: &[String], idx: usize, vars: &BTreeMap<String, String>) -> Result<i64, CmdError> {
    let raw = args.get(idx).ok_or_else(|| CmdError::Params(format!("missing integer argument #{}", idx + 1)))?;
    eval_int(raw, vars)
}

fn arg_f64(args: &[String], idx: usize, vars: &BTreeMap<String, String>) -> Result<f64, CmdError> {
    let s = arg_str(args, idx, vars)?;
    s.trim().parse::<f64>().map_err(|_| CmdError::Params(format!("expected number, got `{s}`")))
}

fn arg_bool(args: &[String], idx: usize, vars: &BTreeMap<String, String>) -> Result<bool, CmdError> {
    let s = arg_str(args, idx, vars)?;
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        other => Err(CmdError::Params(format!("expected boolean, got `{other}`"))),
    }
}

fn strip_keyword<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    if line.len() > kw.len()
        && line.get(..kw.len()).is_some_and(|p| p.eq_ignore_ascii_case(kw))
        && line.as_bytes().get(kw.len()).is_some_and(u8::is_ascii_whitespace)
    {
        return line.get(kw.len() + 1..).map(str::trim_start);
    }
    None
}

fn split_keyword_ci<'a>(s: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let lower = s.to_ascii_lowercase();
    let pos = lower.find(needle)?;
    Some((s.get(..pos)?, s.get(pos + needle.len()..)?))
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    if s.len() >= suffix.len() && s.get(s.len() - suffix.len()..).is_some_and(|t| t.eq_ignore_ascii_case(suffix)) {
        return s.get(..s.len() - suffix.len());
    }
    None
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return false };
    (first.is_ascii_alphabetic() || first == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, StoryRef};

    use crate::Session;

    #[test]
    fn runs_variables_loops_conditionals_and_batch_replace() {
        let mut s = Session::new(Document::new());
        let script = r#"
            // Generate structured items and normalize placeholders
            let org = "Tervixa Corp"
            heading(1)
            insert("Report by ${org}")
            newPara()
            style("Normal")
            for i in 1..=3 {
                insert("Task ${i}: TBD")
                newPara()
            }
            if contains("TBD") {
                replaceAll("TBD", "Scheduled")
            }
            if words > 5 {
                log("Enough words")
            }
        "#;
        let out = super::execute(&mut s, script).expect("execute macro script");
        let text = s.doc.plain_text(StoryRef::Body);
        assert!(text.contains("Report by Tervixa Corp"), "text: {text}");
        assert!(text.contains("Task 1: Scheduled"), "text: {text}");
        assert!(text.contains("Task 3: Scheduled"), "text: {text}");
        assert!(!text.contains("TBD"), "replaceAll ran: {text}");
        assert_eq!(out.log, vec!["Enough words"]);
    }

    #[test]
    fn supports_vba_style_for_next_loop() {
        let mut s = Session::new(Document::new());
        let script = "Dim label = \"Row\"\nFor k = 1 To 2\ninsert(\"${label}-${k} \")\nNext\n";
        super::execute(&mut s, script).expect("vba loop");
        assert_eq!(s.doc.plain_text(StoryRef::Body).trim(), "Row-1 Row-2");
    }

    #[test]
    fn blocks_unsafe_and_recursive_commands_and_runaway_loops() {
        let mut s = Session::new(Document::new());
        assert!(super::execute(&mut s, r#"run("file.save", {"path": "/tmp/x.docx"})"#).is_err());
        assert!(super::execute(&mut s, r#"run("tools.runScript", {"script": "insert(\"a\")"})"#).is_err());
        assert!(super::execute(&mut s, "repeat 99999 {\ninsert(\"x\")\n}").is_err());
    }

    #[test]
    fn engine_tools_run_script_and_define_script_persist_and_run() {
        let mut s = Session::new(Document::new());
        s.run("tools.macros", &json!({"defineScript": {"name": "Greet", "script": "insert(\"Hello Folio!\")"}})).unwrap();
        let res = s.run("tools.macros", &json!({"run": "Greet"})).unwrap();
        assert_eq!(res["ran"], "Greet");
        assert_eq!(s.doc.plain_text(StoryRef::Body), "Hello Folio!");
        let listed = s.run("tools.macros", &json!({})).unwrap();
        assert!(listed.get("Greet").is_some());
    }
}
