//! Draw › Convert › Ink to Math (`draw.inkToMath`): pure-Rust geometric recognizer that turns
//! hand-drawn ink strokes (lasso-selected, on the active page, or passed as polylines) into a
//! native Folio UnicodeMath/OMML equation.

use serde_json::{Value, json};
use wordcraft_doc::Pos;

use super::draw::{delete_object, lasso_selection, strokes_in_drawing_order};
use super::equation::insert_equation_from;
use crate::{CmdError, CmdResult, CommandSpec, Session, p};

/// Minimum longer side (points) for a stroke to count as a math gesture rather than a stray tap.
const MIN_STROKE_SIZE: f32 = 4.0;
/// Maximum recursion depth for nested fractions.
const MAX_NESTING: usize = 6;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("draw.inkToMath", "Ink to Math", "Draw › Convert", ink_to_math).params(
            r#"{"linear"?: string, "latex"?: string, "strokes"?: [[[x, y], …]], "replace"?: bool (default true), "display"?: bool, "edit"?: bool}"#,
        ),
        CommandSpec::new("insert.inkEquation", "Ink Equation", "Insert › Symbols", ink_equation)
            .params(r#"{"linear"?: string, "latex"?: string, "strokes"?: [[[x, y], …]], "display"?: bool, "edit"?: bool}"#),
    ]
}

fn ink_equation(s: &mut Session, v: &Value) -> CmdResult {
    if p::str(v, "linear").is_some() || p::str(v, "latex").is_some() || v.get("strokes").is_some() {
        return ink_to_math(s, v);
    }
    s.push_ui_request(json!({"open": "inkEquation"}));
    Ok(json!({"opened": "inkEquation"}))
}

fn ink_to_math(s: &mut Session, v: &Value) -> CmdResult {
    let display = p::bool(v, "display");
    let edit = p::bool(v, "edit").unwrap_or(true);

    if p::str(v, "linear").is_some() || p::str(v, "latex").is_some() {
        let mut eq = insert_equation_from(s, v)?;
        eq["source"] = json!("explicit");
        return Ok(eq);
    }

    let (strokes, consumed_positions) = if let Some(explicit) = parse_strokes(v)? {
        (explicit, Vec::new())
    } else {
        collect_page_ink(s)
    };

    if strokes.is_empty() {
        return Err(CmdError::Failed("draw or lasso-select ink strokes before converting Ink to Math".into()));
    }

    let linear = recognise_math(&strokes).ok_or_else(|| CmdError::Failed("could not recognize math symbols in the selected ink".into()))?;
    let stroke_count = strokes.len();

    let replace = p::bool(v, "replace").unwrap_or(true);
    let mut removed = 0usize;
    if replace && !consumed_positions.is_empty() {
        let mut positions = consumed_positions;
        positions.sort();
        positions.dedup();
        for pos in positions.iter().rev() {
            if s.doc.para_at(pos).and_then(|para| para.object_at(pos.off)).is_some() {
                delete_object(s, pos)?;
                removed += 1;
            }
        }
        s.view.draw.lasso = None;
    }

    let mut eq_params = json!({"linear": linear, "edit": edit});
    if let Some(d) = display {
        eq_params["display"] = json!(d);
    }
    let mut res = insert_equation_from(s, &eq_params)?;
    res["recognized"] = json!(linear);
    res["strokeCount"] = json!(stroke_count);
    res["removedInk"] = json!(removed);
    Ok(res)
}

fn parse_strokes(v: &Value) -> Result<Option<Vec<Vec<[f32; 2]>>>, CmdError> {
    let Some(arr) = v.get("strokes") else { return Ok(None) };
    let list = arr.as_array().ok_or_else(|| CmdError::Params("`strokes` must be an array of polylines".into()))?;
    let mut out = Vec::with_capacity(list.len());
    for poly in list {
        let pts_arr = poly.as_array().ok_or_else(|| CmdError::Params("each stroke must be an array of [x, y] points".into()))?;
        let mut pts = Vec::with_capacity(pts_arr.len());
        for pt in pts_arr {
            let pair = pt.as_array().ok_or_else(|| CmdError::Params("each point must be [x, y]".into()))?;
            let x = pair.first().and_then(Value::as_f64).ok_or_else(|| CmdError::Params("point x must be a number".into()))? as f32;
            let y = pair.get(1).and_then(Value::as_f64).ok_or_else(|| CmdError::Params("point y must be a number".into()))? as f32;
            if x.is_finite() && y.is_finite() {
                pts.push([x, y]);
            }
        }
        if pts.len() >= 2 {
            out.push(pts);
        }
    }
    Ok(Some(out))
}

fn collect_page_ink(s: &mut Session) -> (Vec<Vec<[f32; 2]>>, Vec<Pos>) {
    let lasso_items: Option<Vec<Pos>> = lasso_selection(s).map(|l| l.items.clone());
    let all = strokes_in_drawing_order(s);
    if all.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let chosen: Vec<_> = if let Some(selected) = lasso_items {
        all.into_iter().filter(|(_, k)| selected.contains(&k.pos)).collect()
    } else {
        let target_page = all.last().map_or(0, |(page, _)| *page);
        all.into_iter().filter(|(page, _)| *page == target_page).collect()
    };
    let mut strokes = Vec::new();
    let mut positions = Vec::new();
    for (_, k) in chosen {
        positions.push(k.pos.clone());
        strokes.extend(k.paths());
    }
    (strokes, positions)
}

/// Geometric summary of one cleaned ink stroke.
#[derive(Clone, Debug)]
struct StrokeInfo {
    pts: Vec<[f32; 2]>,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    length: f32,
    gap: f32,
}

impl StrokeInfo {
    fn from_points(raw: &[[f32; 2]]) -> Option<Self> {
        let pts: Vec<[f32; 2]> = raw.iter().copied().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        if pts.len() < 2 {
            return None;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &[x, y] in &pts {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let w = max_x - min_x;
        let h = max_y - min_y;
        if w.max(h) < MIN_STROKE_SIZE {
            return None;
        }
        let length = pts.windows(2).map(|pair| pair.first().zip(pair.get(1)).map_or(0.0, |(a, b)| dist(*a, *b))).sum();
        let gap = pts.first().zip(pts.last()).map_or(0.0, |(a, b)| dist(*a, *b));
        Some(Self { pts, min_x, min_y, max_x, max_y, length, gap })
    }

    fn width(&self) -> f32 {
        (self.max_x - self.min_x).max(0.001)
    }

    fn height(&self) -> f32 {
        (self.max_y - self.min_y).max(0.001)
    }

    fn center_x(&self) -> f32 {
        0.5 * (self.min_x + self.max_x)
    }

    fn center_y(&self) -> f32 {
        0.5 * (self.min_y + self.max_y)
    }

    fn diag(&self) -> f32 {
        self.width().hypot(self.height())
    }

    fn is_straight(&self) -> bool {
        self.length > 0.0 && self.gap >= 0.80 * self.length
    }

    fn is_horizontal_bar(&self) -> bool {
        self.is_straight() && self.width() >= 2.2 * self.height()
    }

    fn is_vertical_bar(&self) -> bool {
        self.is_straight() && self.height() >= 2.2 * self.width()
    }

    fn diagonal_slope(&self) -> Option<f32> {
        if !self.is_straight() {
            return None;
        }
        let (first, last) = (self.pts.first()?, self.pts.last()?);
        let dx = last[0] - first[0];
        let dy = last[1] - first[1];
        let ratio = dy.abs() / dx.abs().max(0.001);
        if (0.4..=2.5).contains(&ratio) { Some(dy / dx.max(0.001).copysign(dx)) } else { None }
    }

    fn is_closed_loop(&self) -> bool {
        let aspect = self.width() / self.height();
        self.gap <= 0.42 * self.diag() && self.length >= 1.85 * self.diag() && (0.35..=2.2).contains(&aspect)
    }
}

/// Recognized token placed in page space before left-to-right & script assembly.
#[derive(Clone, Debug)]
struct Token {
    text: String,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    is_operator: bool,
}

impl Token {
    fn width(&self) -> f32 {
        (self.max_x - self.min_x).max(0.001)
    }

    fn height(&self) -> f32 {
        (self.max_y - self.min_y).max(0.001)
    }

    fn center_y(&self) -> f32 {
        0.5 * (self.min_y + self.max_y)
    }
}

/// Recognize a UnicodeMath linear expression from hand-drawn strokes.
pub fn recognise_math(raw_strokes: &[Vec<[f32; 2]>]) -> Option<String> {
    let strokes: Vec<StrokeInfo> = raw_strokes.iter().filter_map(|pts| StrokeInfo::from_points(pts)).collect();
    if strokes.is_empty() {
        return None;
    }
    let expr = recognise_group(&strokes, 0)?;
    let trimmed = expr.trim();
    if trimmed.is_empty() { None } else { Some(trimmed.to_owned()) }
}

fn recognise_group(strokes: &[StrokeInfo], depth: usize) -> Option<String> {
    if strokes.is_empty() || depth > MAX_NESTING {
        return None;
    }
    let mut used = vec![false; strokes.len()];
    let mut tokens: Vec<Token> = Vec::new();

    // 1. Fraction bars (wide horizontal bar with strokes above AND below its X span).
    extract_fractions(strokes, &mut used, &mut tokens, depth);
    // 2. Multi-stroke symbols (+, =, ×, π).
    extract_multi_stroke_symbols(strokes, &mut used, &mut tokens);
    // 3. Remaining individual strokes.
    for (idx, s) in strokes.iter().enumerate() {
        if used.get(idx).copied().unwrap_or(true) {
            continue;
        }
        let (sym, is_op) = classify_single(s);
        tokens.push(Token { text: sym.to_owned(), min_x: s.min_x, min_y: s.min_y, max_x: s.max_x, max_y: s.max_y, is_operator: is_op });
    }

    if tokens.is_empty() {
        return None;
    }
    tokens.sort_by(|a, b| a.min_x.total_cmp(&b.min_x).then_with(|| a.min_y.total_cmp(&b.min_y)));
    Some(assemble_tokens(&tokens))
}

fn extract_fractions(strokes: &[StrokeInfo], used: &mut [bool], tokens: &mut Vec<Token>, depth: usize) {
    for (i, bar) in strokes.iter().enumerate() {
        if used.get(i).copied().unwrap_or(true) || !bar.is_horizontal_bar() {
            continue;
        }
        let pad = (bar.width() * 0.25).max(8.0);
        let x0 = bar.min_x - pad;
        let x1 = bar.max_x + pad;
        let mut above = Vec::new();
        let mut below = Vec::new();
        for (j, other) in strokes.iter().enumerate() {
            if i == j || used.get(j).copied().unwrap_or(true) {
                continue;
            }
            let cx = other.center_x();
            if cx < x0 || cx > x1 {
                continue;
            }
            if other.max_y <= bar.center_y() + 4.0 && other.center_y() < bar.min_y {
                above.push(j);
            } else if other.min_y >= bar.center_y() - 4.0 && other.center_y() > bar.max_y {
                below.push(j);
            }
        }
        if above.is_empty() || below.is_empty() {
            continue;
        }
        let num_strokes: Vec<StrokeInfo> = above.iter().filter_map(|&idx| strokes.get(idx).cloned()).collect();
        let den_strokes: Vec<StrokeInfo> = below.iter().filter_map(|&idx| strokes.get(idx).cloned()).collect();
        let (Some(num), Some(den)) = (recognise_group(&num_strokes, depth + 1), recognise_group(&den_strokes, depth + 1)) else {
            continue;
        };
        if let Some(slot) = used.get_mut(i) {
            *slot = true;
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (bar.min_x, bar.min_y, bar.max_x, bar.max_y);
        for idx in above.into_iter().chain(below) {
            if let Some(slot) = used.get_mut(idx) {
                *slot = true;
            }
            if let Some(st) = strokes.get(idx) {
                min_x = min_x.min(st.min_x);
                min_y = min_y.min(st.min_y);
                max_x = max_x.max(st.max_x);
                max_y = max_y.max(st.max_y);
            }
        }
        tokens.push(Token { text: format!("({num})/({den})"), min_x, min_y, max_x, max_y, is_operator: false });
    }
}

fn extract_multi_stroke_symbols(strokes: &[StrokeInfo], used: &mut [bool], tokens: &mut Vec<Token>) {
    // Check 3-stroke π (top horizontal bar over two vertical legs).
    for (i, top) in strokes.iter().enumerate() {
        if used.get(i).copied().unwrap_or(true) || !top.is_horizontal_bar() {
            continue;
        }
        let legs: Vec<usize> = strokes
            .iter()
            .enumerate()
            .filter(|&(j, s)| {
                j != i
                    && !used.get(j).copied().unwrap_or(true)
                    && s.is_vertical_bar()
                    && s.center_x() >= top.min_x - 4.0
                    && s.center_x() <= top.max_x + 4.0
                    && s.min_y >= top.min_y - 6.0
                    && s.min_y <= top.max_y + top.width() * 0.45
            })
            .map(|(j, _)| j)
            .collect();
        if let [leg_a, leg_b] = legs.as_slice() {
            mark_combined(strokes, used, &[i, *leg_a, *leg_b], "π", false, tokens);
        }
    }

    // Check 2-stroke pairs: `+`, `=`, `×`.
    for i in 0..strokes.len() {
        if used.get(i).copied().unwrap_or(true) {
            continue;
        }
        for j in (i + 1)..strokes.len() {
            if used.get(j).copied().unwrap_or(true) {
                continue;
            }
            let (Some(a), Some(b)) = (strokes.get(i), strokes.get(j)) else { continue };
            if is_plus_pair(a, b) {
                mark_combined(strokes, used, &[i, j], "+", true, tokens);
                break;
            }
            if is_equals_pair(a, b) {
                mark_combined(strokes, used, &[i, j], "=", true, tokens);
                break;
            }
            if is_cross_pair(a, b) {
                mark_combined(strokes, used, &[i, j], "×", true, tokens);
                break;
            }
        }
    }
}

fn mark_combined(strokes: &[StrokeInfo], used: &mut [bool], indices: &[usize], text: &str, is_operator: bool, tokens: &mut Vec<Token>) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &idx in indices {
        if let Some(slot) = used.get_mut(idx) {
            *slot = true;
        }
        if let Some(st) = strokes.get(idx) {
            min_x = min_x.min(st.min_x);
            min_y = min_y.min(st.min_y);
            max_x = max_x.max(st.max_x);
            max_y = max_y.max(st.max_y);
        }
    }
    tokens.push(Token { text: text.to_owned(), min_x, min_y, max_x, max_y, is_operator });
}

fn is_plus_pair(a: &StrokeInfo, b: &StrokeInfo) -> bool {
    let (horiz, vert) = if a.is_horizontal_bar() && b.is_vertical_bar() {
        (a, b)
    } else if b.is_horizontal_bar() && a.is_vertical_bar() {
        (b, a)
    } else {
        return false;
    };
    let tol_x = (horiz.width() * 0.25).max(6.0);
    let tol_y = (vert.height() * 0.25).max(6.0);
    vert.center_x() >= horiz.min_x - tol_x
        && vert.center_x() <= horiz.max_x + tol_x
        && horiz.center_y() >= vert.min_y - tol_y
        && horiz.center_y() <= vert.max_y + tol_y
}

fn is_equals_pair(a: &StrokeInfo, b: &StrokeInfo) -> bool {
    if !a.is_horizontal_bar() || !b.is_horizontal_bar() {
        return false;
    }
    let overlap = (a.max_x.min(b.max_x) - a.min_x.max(b.min_x)).max(0.0);
    let min_w = a.width().min(b.width());
    let dy = (a.center_y() - b.center_y()).abs();
    overlap >= 0.55 * min_w && dy > 3.0 && dy <= a.width().max(b.width()) * 1.1
}

fn is_cross_pair(a: &StrokeInfo, b: &StrokeInfo) -> bool {
    let (Some(sa), Some(sb)) = (a.diagonal_slope(), b.diagonal_slope()) else { return false };
    if sa * sb >= 0.0 {
        return false;
    }
    let ox = (a.max_x.min(b.max_x) - a.min_x.max(b.min_x)).max(0.0);
    let oy = (a.max_y.min(b.max_y) - a.min_y.max(b.min_y)).max(0.0);
    ox > 0.3 * a.width().min(b.width()) && oy > 0.3 * a.height().min(b.height())
}

fn classify_single(s: &StrokeInfo) -> (&'static str, bool) {
    if s.is_horizontal_bar() {
        return ("-", true);
    }
    if s.is_vertical_bar() {
        return ("1", false);
    }
    if s.is_closed_loop() {
        return ("0", false);
    }
    if let Some(slope) = s.diagonal_slope() {
        return if slope < 0.0 { ("/", true) } else { ("\\", true) };
    }
    if let Some(paren) = classify_paren(s) {
        return (paren, false);
    }
    if is_seven(s) {
        return ("7", false);
    }
    if is_two(s) {
        return ("2", false);
    }
    ("x", false)
}

fn classify_paren(s: &StrokeInfo) -> Option<&'static str> {
    if s.height() < 1.5 * s.width() {
        return None;
    }
    let (first, last) = (s.pts.first()?, s.pts.last()?);
    let mid = s.pts.get(s.pts.len() / 2)?;
    let ends_x = 0.5 * (first[0] + last[0]);
    let bulge = mid[0] - ends_x;
    if bulge.abs() < s.width() * 0.35 {
        return None;
    }
    if bulge < 0.0 { Some("(") } else { Some(")") }
}

fn is_seven(s: &StrokeInfo) -> bool {
    let (Some(first), Some(last)) = (s.pts.first(), s.pts.last()) else { return false };
    let starts_top_left = first[0] <= s.min_x + s.width() * 0.35 && first[1] <= s.min_y + s.height() * 0.25;
    let ends_bottom = last[1] >= s.max_y - s.height() * 0.25 && last[0] <= s.min_x + s.width() * 0.65;
    let hits_top_right = s.pts.iter().any(|p| p[0] >= s.max_x - s.width() * 0.2 && p[1] <= s.min_y + s.height() * 0.3);
    starts_top_left && ends_bottom && hits_top_right && s.height() >= 0.9 * s.width()
}

fn is_two(s: &StrokeInfo) -> bool {
    let (Some(first), Some(last)) = (s.pts.first(), s.pts.last()) else { return false };
    let starts_top = first[1] <= s.min_y + s.height() * 0.4;
    let ends_bottom_right = last[0] >= s.max_x - s.width() * 0.25 && last[1] >= s.max_y - s.height() * 0.25;
    let hits_bottom_left = s.pts.iter().any(|p| p[0] <= s.min_x + s.width() * 0.25 && p[1] >= s.max_y - s.height() * 0.25);
    starts_top && ends_bottom_right && hits_bottom_left && s.length >= 1.8 * s.diag()
}

fn assemble_tokens(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut prev: Option<&Token> = None;
    for tok in tokens {
        if let Some(base) = prev {
            let gap_x = tok.min_x - base.max_x;
            let close_horizontally = gap_x <= base.width().max(base.height()) * 1.1;
            let can_script = !base.is_operator && !tok.is_operator && close_horizontally;
            if can_script && tok.center_y() < base.min_y + base.height() * 0.35 && tok.height() <= base.height() * 0.85 {
                out.push('^');
                out.push_str(&tok.text);
                prev = Some(tok);
                continue;
            }
            if can_script && tok.center_y() > base.max_y - base.height() * 0.35 && tok.height() <= base.height() * 0.85 {
                out.push('_');
                out.push_str(&tok.text);
                prev = Some(tok);
                continue;
            }
            if tok.is_operator || base.is_operator {
                out.push(' ');
            }
        }
        out.push_str(&tok.text);
        prev = Some(tok);
    }
    out
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, InlineObject, StoryRef};

    use super::recognise_math;
    use crate::Session;

    fn loop_points(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<[f32; 2]> {
        (0..=24)
            .map(|i| {
                let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                [cx + rx * a.cos(), cy + ry * a.sin()]
            })
            .collect()
    }

    #[test]
    fn recognises_addition_and_equality() {
        let strokes = vec![
            // "1"
            vec![[10.0, 10.0], [10.0, 40.0]],
            // "+"
            vec![[25.0, 25.0], [45.0, 25.0]],
            vec![[35.0, 15.0], [35.0, 35.0]],
            // "0"
            loop_points(65.0, 25.0, 8.0, 14.0),
            // "="
            vec![[85.0, 20.0], [105.0, 20.0]],
            vec![[85.0, 30.0], [105.0, 30.0]],
            // "1"
            vec![[120.0, 10.0], [120.0, 40.0]],
        ];
        assert_eq!(recognise_math(&strokes).as_deref(), Some("1 + 0 = 1"));
    }

    #[test]
    fn recognises_fraction_and_superscript() {
        let fraction = vec![
            // Numerator "1"
            vec![[50.0, 10.0], [50.0, 30.0]],
            // Fraction bar
            vec![[20.0, 40.0], [80.0, 40.0]],
            // Denominator "0"
            loop_points(50.0, 62.0, 8.0, 12.0),
        ];
        assert_eq!(recognise_math(&fraction).as_deref(), Some("(1)/(0)"));

        let power = vec![
            // Base "0"
            loop_points(30.0, 50.0, 12.0, 20.0),
            // Superscript "1" (smaller, upper-right)
            vec![[50.0, 22.0], [50.0, 38.0]],
        ];
        assert_eq!(recognise_math(&power).as_deref(), Some("0^1"));
    }

    #[test]
    fn ink_to_math_command_inserts_native_equation_object() {
        let mut s = Session::new(Document::new());
        let res = s
            .run(
                "draw.inkToMath",
                &json!({
                    "strokes": [
                        [[10.0, 10.0], [10.0, 40.0]],
                        [[25.0, 25.0], [45.0, 25.0]],
                        [[35.0, 15.0], [35.0, 35.0]],
                        [[60.0, 10.0], [60.0, 40.0]]
                    ],
                    "edit": false
                }),
            )
            .unwrap();
        assert_eq!(res["recognized"], "1 + 1");
        assert_eq!(res["strokeCount"], 4);

        let has_eq = s
            .doc
            .para_paths(StoryRef::Body)
            .into_iter()
            .filter_map(|p| s.doc.para(StoryRef::Body, &p))
            .flat_map(|p| p.objects.iter())
            .any(|o| matches!(o, InlineObject::Equation { .. }));
        assert!(has_eq, "draw.inkToMath should insert an InlineObject::Equation");
    }

    #[test]
    fn insert_ink_equation_supports_strokes_linear_and_dialog_request() {
        let mut s = Session::new(Document::new());
        let opened = s.run("insert.inkEquation", &json!({})).unwrap();
        assert_eq!(opened["opened"], "inkEquation");

        let from_strokes = s
            .run(
                "insert.inkEquation",
                &json!({
                    "strokes": [
                        [[10.0, 10.0], [10.0, 40.0]],
                        [[25.0, 25.0], [45.0, 25.0]],
                        [[35.0, 15.0], [35.0, 35.0]],
                        [[60.0, 10.0], [60.0, 40.0]]
                    ],
                    "edit": false
                }),
            )
            .unwrap();
        assert_eq!(from_strokes["recognized"], "1 + 1");

        let from_linear = s.run("insert.inkEquation", &json!({"linear": "x^2 + y^2", "edit": false})).unwrap();
        assert_eq!(from_linear["source"], "explicit");
    }
}
