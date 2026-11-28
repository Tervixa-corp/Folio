use super::{CmdError, CmdResult, Pos, Selection, Session, StoryRef, Value, json, p, pos_json};

/// Average adult silent reading speed in words per minute.
pub const READING_WPM: u64 = 238;
/// Average presentation / read-aloud speaking speed in words per minute.
pub const SPEAKING_WPM: u64 = 130;

/// Estimated silent reading time in seconds (0 when empty, rounded up to at least 1 second).
pub fn reading_time_seconds(words: usize) -> u64 {
    if words == 0 { 0 } else { (words as u64).saturating_mul(60).div_ceil(READING_WPM) }
}

/// Estimated silent reading time in whole minutes (0 when empty, rounded up).
pub fn reading_time_minutes(words: usize) -> u64 {
    if words == 0 { 0 } else { (words as u64).div_ceil(READING_WPM) }
}

/// Estimated speaking / presentation time in seconds (0 when empty, rounded up to at least 1 second).
pub fn speaking_time_seconds(words: usize) -> u64 {
    if words == 0 { 0 } else { (words as u64).saturating_mul(60).div_ceil(SPEAKING_WPM) }
}

/// Estimated speaking / presentation time in whole minutes (0 when empty, rounded up).
pub fn speaking_time_minutes(words: usize) -> u64 {
    if words == 0 { 0 } else { (words as u64).div_ceil(SPEAKING_WPM) }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn is_sentence_terminator(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '\n')
}

/// Counts sentences and unpunctuated heading/bullet paragraphs in `text`.
pub(super) fn count_sentences(text: &str) -> usize {
    let mut sentences = 0usize;
    let mut in_sentence = false;
    for c in text.chars() {
        if c.is_alphanumeric() {
            in_sentence = true;
        } else if is_sentence_terminator(c) && in_sentence {
            sentences += 1;
            in_sentence = false;
        }
    }
    if in_sentence {
        sentences += 1;
    }
    sentences
}

fn is_ascii_vowel(b: u8) -> bool {
    matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y')
}

fn word_syllables(word: &str) -> usize {
    let mut has_alpha = false;
    let mut ascii = Vec::new();
    for c in word.chars() {
        if c.is_alphabetic() {
            has_alpha = true;
            if c.is_ascii_alphabetic() {
                ascii.push(c.to_ascii_lowercase() as u8);
            }
        }
    }
    if !has_alpha {
        return 0;
    }
    if ascii.is_empty() {
        return 1;
    }
    let mut count = 0usize;
    let mut prev_vowel = false;
    for &b in &ascii {
        let vowel = is_ascii_vowel(b);
        if vowel && !prev_vowel {
            count += 1;
        }
        prev_vowel = vowel;
    }
    if ascii.len() > 2 && ascii.ends_with(b"e") && !ascii.ends_with(b"le") && count > 1 {
        count -= 1;
    }
    count.max(1)
}

fn count_syllables(text: &str) -> usize {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}').map(word_syllables).sum()
}

fn readability_label(score: f64) -> &'static str {
    if score >= 90.0 {
        "Very Easy"
    } else if score >= 80.0 {
        "Easy"
    } else if score >= 70.0 {
        "Fairly Easy"
    } else if score >= 60.0 {
        "Standard"
    } else if score >= 50.0 {
        "Fairly Difficult"
    } else if score >= 30.0 {
        "Difficult"
    } else {
        "Very Confusing"
    }
}

struct ReadabilityMetrics {
    sentences: usize,
    syllables: usize,
    avg_words_per_sentence: f64,
    flesch_ease: Option<f64>,
    flesch_grade: Option<f64>,
    reading_level: &'static str,
}

fn analyze_readability(text: &str, words: usize) -> ReadabilityMetrics {
    let sentences = count_sentences(text);
    let syllables = count_syllables(text);
    if words == 0 || sentences == 0 {
        return ReadabilityMetrics {
            sentences,
            syllables,
            avg_words_per_sentence: 0.0,
            flesch_ease: None,
            flesch_grade: None,
            reading_level: "",
        };
    }
    let w = words as f64;
    let s = sentences as f64;
    let syl = syllables.max(words) as f64;
    let wps = w / s;
    let spw = syl / w;
    let ease = (206.835 - 1.015 * wps - 84.6 * spw).clamp(0.0, 100.0);
    let grade = (0.39 * wps + 11.8 * spw - 15.59).clamp(0.0, 20.0);
    ReadabilityMetrics {
        sentences,
        syllables,
        avg_words_per_sentence: round1(wps),
        flesch_ease: Some(round1(ease)),
        flesch_grade: Some(round1(grade)),
        reading_level: readability_label(ease),
    }
}

pub(super) fn word_count(s: &mut Session, v: &Value) -> CmdResult {
    if let Some(b) = p::bool(v, "includeTextBoxes") {
        s.prefs.count_notes = b;
    }
    let stories = s.counted_stories();
    // A selected picture, shape or text box isn't a text selection: count the document.
    let text = if s.sel.is_collapsed() || crate::cmd::objects::object_selection(s).is_some() { s.counted_text() } else { s.selected_text() };
    let words = if s.sel.is_collapsed() || crate::cmd::objects::object_selection(s).is_some() {
        stories.iter().map(|st| s.doc.story_word_count(*st)).sum()
    } else {
        wordcraft_doc::count_words(&text)
    };
    let chars = wordcraft_doc::count_chars(&text);
    let chars_no_spaces = wordcraft_doc::count_chars_no_spaces(&text);
    let paragraphs = text.split('\n').filter(|l| !l.trim().is_empty()).count();
    let lines: usize = {
        let l = s.layout();
        l.pages
            .iter()
            .flat_map(|p| p.items.iter())
            .map(|it| {
                if let wordcraft_layout::Placed::Lines { l0, l1, story, .. } = it
                    && stories.contains(story)
                {
                    l1 - l0
                } else {
                    0
                }
            })
            .sum()
    };
    let pages = s.layout().pages.len();
    let metrics = analyze_readability(&text, words);
    Ok(json!({
        "pages": pages,
        "words": words,
        "characters": chars_no_spaces,
        "charactersWithSpaces": chars,
        "paragraphs": paragraphs,
        "lines": lines,
        "sentences": metrics.sentences,
        "syllables": metrics.syllables,
        "readingTimeSeconds": reading_time_seconds(words),
        "readingTimeMinutes": reading_time_minutes(words),
        "speakingTimeSeconds": speaking_time_seconds(words),
        "speakingTimeMinutes": speaking_time_minutes(words),
        "avgWordsPerSentence": metrics.avg_words_per_sentence,
        "fleschReadingEase": metrics.flesch_ease,
        "fleschKincaidGrade": metrics.flesch_grade,
        "readingLevel": metrics.reading_level,
        "includeTextBoxes": s.prefs.count_notes,
    }))
}

/// Issues (spelling + grammar) in one paragraph as positions, each in its run's language and
/// skipping text left unchecked — the same issues the layout underlines.
fn para_issues(s: &Session, story: StoryRef, path: &wordcraft_doc::Path) -> Vec<(Pos, Pos, wordcraft_proof::Issue)> {
    let Some(p) = s.doc.para(story, path) else { return Vec::new() };
    let runs = wordcraft_layout::para::proof_runs(&s.doc, p, None);
    wordcraft_layout::para::paragraph_issues(p, &runs, &s.prefs.spelling(), true, wordcraft_layout::para::is_list_item(&s.doc, p))
        .into_iter()
        .map(|i| (Pos { story, path: path.clone(), off: i.start }, Pos { story, path: path.clone(), off: i.end }, i))
        .collect()
}

/// The issue under a position.
pub(super) fn issue_at(s: &Session, at: &Pos) -> Option<(Pos, Pos, wordcraft_proof::Issue)> {
    let issues = para_issues(s, at.story, &at.path);
    let selected = s.sel.ordered();
    // F7 can select a spelling issue inside a larger grammar issue. Keep that
    // exact target for either selection direction before falling back to a point.
    if at == &s.sel.focus
        && let Some(issue) = issues.iter().find(|(a, b, _)| a == &selected.0 && b == &selected.1)
    {
        return Some(issue.clone());
    }
    issues.into_iter().find(|(a, b, _)| a.off <= at.off && at.off <= b.off)
}

fn issue_json(s: &Session, a: &Pos, b: &Pos, i: &wordcraft_proof::Issue) -> Value {
    let word = s.doc.para_at(a).and_then(|p| p.text.get(a.off..b.off)).unwrap_or("").to_string();
    let sugg = if i.kind == wordcraft_proof::IssueKind::Spelling { wordcraft_proof::suggest_in(&word, 6, i.lang) } else { i.suggestions.clone() };
    json!({
        "start": pos_json(a), "end": pos_json(b), "text": word,
        "kind": if i.kind == wordcraft_proof::IssueKind::Spelling { "spelling" } else { "grammar" },
        "message": i.message, "suggestions": sugg, "lang": i.lang.tag(),
    })
}

/// F7: select the next issue after the caret and return it with suggestions.
pub(super) fn next_issue(s: &mut Session, v: &Value) -> CmdResult {
    let caret = s.sel.ordered().1;
    let story = caret.story;
    let paths = s.doc.para_paths(story);
    let start = paths.iter().position(|p| *p == caret.path).unwrap_or(0);
    let wrap = p::bool(v, "wrap").unwrap_or(true);
    // Scan forward first, including the rest of the caret's paragraph. A second pass
    // optionally visits the earlier part; never select the first typo repeatedly in
    // a single-paragraph story. Dialogs disable wrapping so Ignore Once can finish.
    for (path, before) in paths
        .iter()
        .skip(start)
        .map(|path| (path, false))
        .chain(paths.iter().take(if wrap { start.saturating_add(1) } else { 0 }).map(|path| (path, true)))
    {
        for (a, b, i) in para_issues(s, story, path) {
            if *path == caret.path && (a.off < caret.off) != before {
                continue;
            }
            let r = issue_json(s, &a, &b, &i);
            s.sel = Selection { anchor: a, focus: b };
            return Ok(r);
        }
    }
    s.status = "The spelling and grammar check is complete.".into();
    Ok(json!({"done": true}))
}

pub(super) fn all_issues(s: &mut Session, _: &Value) -> CmdResult {
    let mut out = Vec::new();
    for path in s.doc.para_paths(StoryRef::Body) {
        for (a, b, i) in para_issues(s, StoryRef::Body, &path) {
            out.push(issue_json(s, &a, &b, &i));
            if out.len() >= 500 {
                return Ok(Value::Array(out));
            }
        }
    }
    Ok(Value::Array(out))
}

pub(super) fn suggestions(s: &mut Session, v: &Value) -> CmdResult {
    // Explicit positions are point lookups, even when they equal the selection focus.
    // Only an implicit or unparseable position keeps the exact selected issue.
    let issue = match v.get("pos").and_then(crate::cmd::parse_pos) {
        Some(at) => para_issues(s, at.story, &at.path).into_iter().find(|(a, b, _)| a.off <= at.off && at.off <= b.off),
        None => issue_at(s, &s.sel.focus),
    };
    match issue {
        Some((a, b, i)) => Ok(issue_json(s, &a, &b, &i)),
        None => Ok(Value::Null),
    }
}

/// A tiny built-in thesaurus of common words (our own list).
pub(super) fn thesaurus(s: &mut Session, v: &Value) -> CmdResult {
    const T: &[(&str, &[&str])] = &[
        ("good", &["fine", "excellent", "decent", "solid", "worthy"]),
        ("bad", &["poor", "inferior", "faulty", "unpleasant"]),
        ("big", &["large", "huge", "sizable", "vast", "major"]),
        ("small", &["little", "tiny", "compact", "minor", "modest"]),
        ("fast", &["quick", "rapid", "swift", "speedy"]),
        ("slow", &["unhurried", "gradual", "leisurely", "sluggish"]),
        ("happy", &["glad", "cheerful", "content", "joyful", "pleased"]),
        ("sad", &["unhappy", "sorrowful", "downcast", "gloomy"]),
        ("important", &["significant", "key", "vital", "essential", "major"]),
        ("show", &["display", "reveal", "present", "demonstrate"]),
        ("make", &["create", "build", "produce", "craft", "form"]),
        ("use", &["employ", "apply", "utilize", "operate"]),
        ("help", &["assist", "aid", "support", "serve"]),
        ("start", &["begin", "launch", "open", "initiate"]),
        ("end", &["finish", "close", "conclude", "stop"]),
        ("say", &["state", "tell", "remark", "mention"]),
        ("think", &["believe", "consider", "reckon", "suppose"]),
        ("new", &["fresh", "novel", "recent", "modern"]),
        ("old", &["aged", "former", "ancient", "vintage"]),
        ("beautiful", &["lovely", "attractive", "gorgeous", "stunning"]),
        ("easy", &["simple", "effortless", "straightforward"]),
        ("hard", &["difficult", "tough", "demanding", "firm"]),
        ("work", &["labor", "effort", "job", "task", "operate"]),
        ("idea", &["concept", "notion", "thought", "plan"]),
        ("change", &["alter", "modify", "adjust", "shift"]),
        ("great", &["excellent", "superb", "terrific", "considerable"]),
        ("very", &["extremely", "highly", "truly", "really"]),
        ("shared", &["common", "joint", "communal", "mutual"]),
        ("community", &["group", "society", "collective", "circle"]),
    ];
    let word = match p::str(v, "word") {
        Some(w) => w.to_lowercase(),
        None => {
            let f = s.sel.focus.clone();
            let p = s.doc.para_at(&f).ok_or_else(|| CmdError::Failed("no word".into()))?;
            let (a, b) = p.word_at(f.off);
            p.text.get(a..b).unwrap_or("").trim().to_lowercase()
        }
    };
    let syn = T.iter().find(|(w, _)| *w == word).map(|(_, l)| l.to_vec()).unwrap_or_default();
    Ok(json!({"word": word, "synonyms": syn}))
}

#[cfg(test)]
mod tests {
    use super::{
        analyze_readability, count_sentences, reading_time_minutes, reading_time_seconds, speaking_time_minutes, speaking_time_seconds,
        word_syllables,
    };
    use crate::Session;
    use serde_json::json;

    #[test]
    fn reading_and_speaking_time_scale_cleanly() {
        assert_eq!(reading_time_seconds(0), 0);
        assert_eq!(reading_time_minutes(0), 0);
        assert_eq!(speaking_time_seconds(0), 0);
        assert_eq!(speaking_time_minutes(0), 0);

        assert!(reading_time_seconds(1) >= 1);
        assert_eq!(reading_time_minutes(1), 1);
        assert_eq!(reading_time_minutes(238), 1);
        assert_eq!(reading_time_minutes(239), 2);

        assert_eq!(speaking_time_minutes(130), 1);
        assert_eq!(speaking_time_minutes(131), 2);
        assert!(speaking_time_seconds(200) > reading_time_seconds(200));
    }

    #[test]
    fn sentence_and_syllable_counters_handle_prose_and_cjk() {
        assert_eq!(count_sentences(""), 0);
        assert_eq!(count_sentences("   ...  "), 0);
        assert_eq!(count_sentences("First sentence. Second! Third?"), 3);
        assert_eq!(count_sentences("Heading\nBody text."), 2);
        assert_eq!(count_sentences("Wait... really?!"), 2);
        assert_eq!(count_sentences("こんにちは。元気ですか？"), 2);

        assert_eq!(word_syllables("cat"), 1);
        assert_eq!(word_syllables("table"), 2);
        assert_eq!(word_syllables("document"), 3);
        assert_eq!(word_syllables("1234"), 0);
    }

    #[test]
    fn word_count_command_includes_document_insights() {
        let mut s = Session::new(crate::sample::sample_document());
        let res = s.run("review.wordCount", &json!({}));
        assert!(res.is_ok(), "review.wordCount should succeed: {res:?}");
        if let Ok(v) = res {
            assert_eq!(v["words"].as_u64(), Some(361));
            assert!(v["sentences"].as_u64().unwrap_or(0) >= 15);
            assert_eq!(v["readingTimeMinutes"].as_u64(), Some(2));
            assert_eq!(v["speakingTimeMinutes"].as_u64(), Some(3));
            let ease = v["fleschReadingEase"].as_f64().unwrap_or(-1.0);
            assert!((0.0..=100.0).contains(&ease), "unexpected ease {ease}");
            let grade = v["fleschKincaidGrade"].as_f64().unwrap_or(-1.0);
            assert!((0.0..=20.0).contains(&grade), "unexpected grade {grade}");
            assert!(!v["readingLevel"].as_str().unwrap_or("").is_empty());
        }
        let empty = analyze_readability("", 0);
        assert_eq!(empty.sentences, 0);
        assert!(empty.flesch_ease.is_none());
        assert!(empty.reading_level.is_empty());
    }
}

