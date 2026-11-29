//! Voice Dictation (Home › Voice › Dictate): streams spoken phrases from the operating
//! system's speech recognition engine into the active document without any `unsafe` code.
//!
//! On Windows desktop, a safe background worker starts the built-in .NET
//! `System.Speech.Recognition.SpeechRecognitionEngine` via PowerShell (`CREATE_NO_WINDOW`) and
//! pushes each recognized phrase into a thread-safe queue drained by the UI loop. On macOS,
//! Linux, and headless/test sessions, [`Dictation`] accepts phrases directly through
//! `tools.dictate {"text": "..."}` or falls back gracefully with an actionable status message.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Most queued phrases kept before older unconsumed entries are dropped.
const MAX_QUEUED_PHRASES: usize = 256;

/// Where dictation gets its audio input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DictateBackend {
    /// Use the host OS speech recognition engine when available.
    #[default]
    System,
    /// Hold listening state without starting an OS speech process (tests & headless runs).
    Hold,
}

/// Shared state for an active dictation session on [`crate::Session`].
pub struct Dictation {
    /// Whether [`Self::start`] launches an OS recognizer or holds silently for tests.
    pub backend: DictateBackend,
    /// BCP-47 locale requested for speech recognition (e.g. `"en-US"`).
    pub language: String,
    /// Document that started dictation, so recognized text only lands in that document.
    pub document: Option<u64>,
    active: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    queue: Arc<Mutex<VecDeque<String>>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl Default for Dictation {
    fn default() -> Self {
        Self {
            backend: DictateBackend::System,
            language: "en-US".to_owned(),
            document: None,
            active: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            last_error: Arc::new(Mutex::new(None)),
        }
    }
}

impl Drop for Dictation {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Dictation {
    /// True while dictation is actively listening.
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    /// Number of recognized phrases waiting to be inserted into the document.
    pub fn pending_count(&self) -> usize {
        lock_unpoison(&self.queue).len()
    }

    /// The latest recognizer error message, if any.
    pub fn error(&self) -> Option<String> {
        lock_unpoison(&self.last_error).clone()
    }

    /// Begin listening for speech in `language` (or the current [`Self::language`]).
    pub fn start(&mut self, language: Option<&str>) {
        if let Some(lang) = language.map(str::trim).filter(|s| !s.is_empty()) {
            self.language = lang.to_owned();
        }
        self.stop();
        *lock_unpoison(&self.last_error) = None;
        self.stop_flag = Arc::new(AtomicBool::new(false));
        self.active.store(true, Ordering::Release);
        if self.backend == DictateBackend::Hold {
            return;
        }
        spawn_os_recognizer(
            self.language.clone(),
            Arc::clone(&self.active),
            Arc::clone(&self.stop_flag),
            Arc::clone(&self.queue),
            Arc::clone(&self.last_error),
        );
    }

    /// Stop listening and signal any background OS speech process to exit.
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        self.active.store(false, Ordering::Release);
    }

    /// Push a recognized phrase into the pending queue (used by workers and headless callers).
    pub fn push_phrase(&self, phrase: String) {
        let trimmed = phrase.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut q = lock_unpoison(&self.queue);
        while q.len() >= MAX_QUEUED_PHRASES {
            let _ = q.pop_front();
        }
        q.push_back(trimmed.to_owned());
    }

    /// Drain all recognized phrases in FIFO order.
    pub fn drain_phrases(&self) -> Vec<String> {
        let mut q = lock_unpoison(&self.queue);
        q.drain(..).collect()
    }
}

fn lock_unpoison<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Format a spoken phrase for insertion after `before_caret`: resolves spoken punctuation
/// keywords, adds a separating space when needed, and capitalizes at the start of a sentence.
pub fn format_dictated_text(before_caret: &str, phrase: &str) -> String {
    let trimmed = phrase.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(punct) = spoken_punctuation(&lower) {
        return punct.to_owned();
    }
    let needs_cap = starts_sentence(before_caret);
    let body = if needs_cap { capitalize_first(trimmed) } else { trimmed.to_owned() };
    let needs_space = needs_leading_space(before_caret, &body);
    if needs_space { format!(" {body}") } else { body }
}

fn spoken_punctuation(lower: &str) -> Option<&'static str> {
    match lower {
        "period" | "full stop" => Some("."),
        "comma" => Some(","),
        "question mark" => Some("?"),
        "exclamation mark" | "exclamation point" => Some("!"),
        "colon" => Some(":"),
        "semicolon" => Some(";"),
        "new line" => Some("\n"),
        "new paragraph" => Some("\n"),
        _ => None,
    }
}

fn starts_sentence(before_caret: &str) -> bool {
    let trimmed = before_caret.trim_end();
    if trimmed.is_empty() {
        return true;
    }
    matches!(trimmed.chars().last(), Some('.' | '!' | '?' | '\n'))
}

fn needs_leading_space(before_caret: &str, body: &str) -> bool {
    let Some(prev) = before_caret.chars().last() else { return false };
    if prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | '"' | '“' | '‘' | '/' | '-') {
        return false;
    }
    let Some(next) = body.chars().next() else { return false };
    !matches!(next, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '"' | '”' | '’')
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else { return String::new() };
    let mut out = String::with_capacity(text.len());
    out.extend(first.to_uppercase());
    out.push_str(chars.as_str());
    out
}

#[cfg(target_os = "windows")]
fn spawn_os_recognizer(
    language: String,
    active: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    queue: Arc<Mutex<VecDeque<String>>>,
    last_error: Arc<Mutex<Option<String>>>,
) {
    use std::io::{BufRead, BufReader};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let safe_lang: String = language.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(16).collect();
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         Add-Type -AssemblyName System.Speech; \
         $culture = try {{ [System.Globalization.CultureInfo]::new('{safe_lang}') }} catch {{ [System.Globalization.CultureInfo]::CurrentUICulture }}; \
         $rec = try {{ [System.Speech.Recognition.SpeechRecognitionEngine]::new($culture) }} catch {{ [System.Speech.Recognition.SpeechRecognitionEngine]::new() }}; \
         $rec.LoadGrammar([System.Speech.Recognition.DictationGrammar]::new()); \
         $rec.SetInputToDefaultAudioDevice(); \
         [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         while ($true) {{ \
           $res = $rec.Recognize([TimeSpan]::FromSeconds(2)); \
           if ($null -ne $res -and -not [string]::IsNullOrWhiteSpace($res.Text)) {{ [Console]::WriteLine($res.Text); [Console]::Out.Flush() }} \
         }}"
    );

    let _ = std::thread::Builder::new().name("folio-dictate".into()).spawn(move || {
        let mut child = match Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(err) => {
                *lock_unpoison(&last_error) = Some(format!("Windows Speech Recognition could not start: {err}"));
                active.store(false, Ordering::Release);
                return;
            }
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            active.store(false, Ordering::Release);
            return;
        };

        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            if stop_flag.load(Ordering::Acquire) {
                break;
            }
            match line {
                Ok(text) => {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        let mut q = lock_unpoison(&queue);
                        while q.len() >= MAX_QUEUED_PHRASES {
                            let _ = q.pop_front();
                        }
                        q.push_back(trimmed.to_owned());
                    }
                }
                Err(_) => break,
            }
        }

        let _ = child.kill();
        let status = child.wait();
        if !stop_flag.load(Ordering::Acquire) && !status.is_ok_and(|s| s.success()) {
            *lock_unpoison(&last_error) =
                Some("Windows Speech Recognition stopped. Check your microphone or press Win+H for Windows Voice Typing.".to_owned());
        }
        active.store(false, Ordering::Release);
    });
}

#[cfg(not(target_os = "windows"))]
fn spawn_os_recognizer(
    _language: String,
    _active: Arc<AtomicBool>,
    _stop_flag: Arc<AtomicBool>,
    _queue: Arc<Mutex<VecDeque<String>>>,
    last_error: Arc<Mutex<Option<String>>>,
) {
    *lock_unpoison(&last_error) = Some(
        "Dictation is ready. Use your system voice input (macOS Dictation or Linux speech input) or send phrases via tools.dictate."
            .to_owned(),
    );
}

#[cfg(test)]
mod tests {
    use super::{DictateBackend, Dictation, format_dictated_text};

    #[test]
    fn format_dictated_text_handles_spacing_caps_and_punctuation() {
        assert_eq!(format_dictated_text("", "hello world"), "Hello world");
        assert_eq!(format_dictated_text("Hello", "world"), " world");
        assert_eq!(format_dictated_text("Hello world.", "next sentence"), " Next sentence");
        assert_eq!(format_dictated_text("Hello world", "period"), ".");
        assert_eq!(format_dictated_text("Hello", "comma"), ",");
        assert_eq!(format_dictated_text("Hello", "question mark"), "?");
        assert_eq!(format_dictated_text("Hello (", "inside"), "inside");
        assert_eq!(format_dictated_text("Line one", "new paragraph"), "\n");
    }

    #[test]
    fn hold_backend_toggles_and_queues_phrases_without_os_threads() {
        let mut d = Dictation { backend: DictateBackend::Hold, ..Default::default() };
        assert!(!d.is_active());
        d.start(Some("en-GB"));
        assert!(d.is_active());
        assert_eq!(d.language, "en-GB");
        d.push_phrase("first phrase".to_owned());
        d.push_phrase("   ".to_owned());
        d.push_phrase("second phrase".to_owned());
        assert_eq!(d.pending_count(), 2);
        assert_eq!(d.drain_phrases(), vec!["first phrase", "second phrase"]);
        assert_eq!(d.pending_count(), 0);
        d.stop();
        assert!(!d.is_active());
    }
}
