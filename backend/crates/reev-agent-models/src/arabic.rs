//! Arabic-first input handling (Egyptian users mix Arabic prose with English code terms).
//! * `normalize_input`: strips tatweel, maps Arabic presentation forms and fullwidth ASCII to base characters
//!   (the part of NFKC that matters for Arabic), turns NBSP into a space, and converts Arabic-Indic digits to ASCII
//!   ONLY inside code (fences, backticks) and path/command-like tokens. Prose digits are left as typed.
//!   The caller keeps the original text for display and storage; only the normalized copy goes to the model.
//! * `language_instruction`: reply-language text for an input attachment (never the system prompt: byte-stable prefix).
//! * `TokenFactors`: per-model Arabic/English token factor measured once from two probe calls, used by the context
//!   meter and the cost view instead of a constant.
use std::collections::HashMap;
use std::sync::Mutex;

/// Contiguous ranges of Arabic presentation forms (FExx) and their base letters.
const FORMS: &[(u32, u32, &str)] = &[
    (0xFE80, 0xFE80, "ء"), (0xFE81, 0xFE82, "آ"), (0xFE83, 0xFE84, "أ"), (0xFE85, 0xFE86, "ؤ"), (0xFE87, 0xFE88, "إ"), (0xFE89, 0xFE8C, "ئ"),
    (0xFE8D, 0xFE8E, "ا"), (0xFE8F, 0xFE92, "ب"), (0xFE93, 0xFE94, "ة"), (0xFE95, 0xFE98, "ت"), (0xFE99, 0xFE9C, "ث"), (0xFE9D, 0xFEA0, "ج"),
    (0xFEA1, 0xFEA4, "ح"), (0xFEA5, 0xFEA8, "خ"), (0xFEA9, 0xFEAA, "د"), (0xFEAB, 0xFEAC, "ذ"), (0xFEAD, 0xFEAE, "ر"), (0xFEAF, 0xFEB0, "ز"),
    (0xFEB1, 0xFEB4, "س"), (0xFEB5, 0xFEB8, "ش"), (0xFEB9, 0xFEBC, "ص"), (0xFEBD, 0xFEC0, "ض"), (0xFEC1, 0xFEC4, "ط"), (0xFEC5, 0xFEC8, "ظ"),
    (0xFEC9, 0xFECC, "ع"), (0xFECD, 0xFED0, "غ"), (0xFED1, 0xFED4, "ف"), (0xFED5, 0xFED8, "ق"), (0xFED9, 0xFEDC, "ك"), (0xFEDD, 0xFEE0, "ل"),
    (0xFEE1, 0xFEE4, "م"), (0xFEE5, 0xFEE8, "ن"), (0xFEE9, 0xFEEC, "ه"), (0xFEED, 0xFEEE, "و"), (0xFEEF, 0xFEF0, "ى"), (0xFEF1, 0xFEF4, "ي"),
    (0xFEF5, 0xFEF6, "لآ"), (0xFEF7, 0xFEF8, "لأ"), (0xFEF9, 0xFEFA, "لإ"), (0xFEFB, 0xFEFC, "لا"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Normalized {
    pub text: String,
    pub changed: bool,
}

fn digit_to_ascii(c: char) -> Option<char> {
    match c {
        '\u{0660}'..='\u{0669}' => char::from_u32('0' as u32 + (c as u32 - 0x0660)),
        '\u{06F0}'..='\u{06F9}' => char::from_u32('0' as u32 + (c as u32 - 0x06F0)),
        _ => None,
    }
}
fn is_codey(tok: &str) -> bool {
    let has_ascii_letter = tok.chars().any(|c| c.is_ascii_alphabetic());
    let has_sep = tok.chars().any(|c| matches!(c, '/' | '\\' | '_' | '.' | '=' | ':' | '~')) || tok.starts_with('-');
    has_ascii_letter && has_sep || tok.starts_with('/') || tok.starts_with("./") || tok.starts_with("~/")
}

fn base_char(c: char, out: &mut String) {
    let u = c as u32;
    match c {
        '\u{0640}' => {} // tatweel
        '\u{00A0}' | '\u{202F}' | '\u{2007}' => out.push(' '),
        '\u{FF01}'..='\u{FF5E}' => out.push(char::from_u32(u - 0xFEE0).unwrap_or(c)),
        '\u{FE70}'..='\u{FEFC}' => match FORMS.iter().find(|(a, b, _)| u >= *a && u <= *b) {
            Some((_, _, s)) => out.push_str(s),
            None => out.push(c), // tashkeel-only forms stay as they are
        },
        _ => out.push(c),
    }
}

pub fn normalize_input(src: &str) -> Normalized {
    // 1) character level (outside and inside code alike: tatweel and forms never belong in code either)
    let mut base = String::with_capacity(src.len());
    for c in src.chars() { base_char(c, &mut base); }
    // 2) digits: only in fenced code, inline backticks and code-like tokens
    let mut out = String::with_capacity(base.len());
    let mut in_fence = false;
    for (li, line) in base.split('\n').enumerate() {
        if li > 0 { out.push('\n'); }
        if line.trim_start().starts_with("```") { in_fence = !in_fence; out.push_str(line); continue; }
        if in_fence { out.extend(line.chars().map(|c| digit_to_ascii(c).unwrap_or(c))); continue; }
        // split by backtick spans, then by whitespace tokens in the non-code parts
        for (si, seg) in line.split('`').enumerate() {
            if si > 0 { out.push('`'); }
            if si % 2 == 1 { out.extend(seg.chars().map(|c| digit_to_ascii(c).unwrap_or(c))); continue; }
            let mut tok = String::new();
            let flush = |tok: &mut String, out: &mut String| {
                if tok.is_empty() { return; }
                if is_codey(tok) { out.extend(tok.chars().map(|c| digit_to_ascii(c).unwrap_or(c))); } else { out.push_str(tok); }
                tok.clear();
            };
            for c in seg.chars() {
                if c.is_whitespace() { flush(&mut tok, &mut out); out.push(c); } else { tok.push(c); }
            }
            flush(&mut tok, &mut out);
        }
    }
    let changed = out != src;
    Normalized { text: out, changed }
}

/// Reply-language instruction to append as a (non-system) input attachment. `lang` is a BCP-47 tag, e.g. "ar-EG".
pub fn language_instruction(lang: &str) -> String {
    let l = lang.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    match l.as_str() {
        "ar" => "Reply in the user's language (Arabic, Egyptian dialect is fine). Keep code, identifiers, commands, file paths and URLs verbatim in English and left-to-right. Tool outputs and errors stay in English. Keep answers brief unless asked for detail. Write summaries in Arabic and keep code references unchanged.".into(),
        "" | "en" => String::new(),
        other => format!("Reply in the user's language ({other}). Keep code, identifiers, commands, file paths and URLs verbatim."),
    }
}

/// Share of letters that are Arabic (0.0..=1.0).
pub fn arabic_share(text: &str) -> f64 {
    let (mut ar, mut letters) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        letters += 1;
        if matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF) { ar += 1; }
    }
    if letters == 0 { 0.0 } else { ar as f64 / letters as f64 }
}

/// Per-model Arabic token factor: (tokens per Arabic char) / (tokens per English char). Measured once with a probe.
#[derive(Default)]
pub struct TokenFactors { map: Mutex<HashMap<String, f64>> }
pub const DEFAULT_AR_FACTOR: f64 = 1.5; // measured range 1.3 to 1.8 across the supported models
impl TokenFactors {
    pub fn new() -> Self { Self::default() }
    /// Probe texts to send once per model (same meaning, similar length).
    pub fn probe_texts() -> (&'static str, &'static str) {
        ("اقرأ الملف ثم اشرح لي الدالة الرئيسية وبعدين شغّل الاختبارات وقولي أي اختبار فشل وليه",
         "Read the file, explain the main function to me, then run the tests and tell me which test failed and why")
    }
    /// `ar_tokens`/`en_tokens` are the prompt tokens the provider reported for each probe minus the shared overhead.
    pub fn record_probe(&self, model: &str, ar_tokens: u64, ar_chars: usize, en_tokens: u64, en_chars: usize) -> Option<f64> {
        if ar_tokens == 0 || en_tokens == 0 || ar_chars == 0 || en_chars == 0 { return None; }
        let f = (ar_tokens as f64 / ar_chars as f64) / (en_tokens as f64 / en_chars as f64);
        let f = f.clamp(0.5, 4.0);
        self.map.lock().unwrap_or_else(|e| e.into_inner()).insert(model.into(), f);
        Some(f)
    }
    pub fn set(&self, model: &str, f: f64) { self.map.lock().unwrap_or_else(|e| e.into_inner()).insert(model.into(), f.clamp(0.5, 4.0)); }
    pub fn is_calibrated(&self, model: &str) -> bool { self.map.lock().unwrap_or_else(|e| e.into_inner()).contains_key(model) }
    pub fn factor(&self, model: &str) -> f64 { self.map.lock().unwrap_or_else(|e| e.into_inner()).get(model).copied().unwrap_or(DEFAULT_AR_FACTOR) }
    /// Token estimate (about 4 chars per English token) scaled by the model's Arabic factor for the Arabic share of the text.
    /// Learn from a real call: `text` was sent and the provider reported `reported_tokens` for exactly that text
    /// (minus fixed overhead). Needs a mostly-Arabic sample (Arabic share >= 0.3) to separate the factor from the
    /// 4 chars per token base. Smoothed 50/50 with the previous value so one odd call does not swing it.
    pub fn observe(&self, model: &str, text: &str, reported_tokens: u64) -> Option<f64> {
        let share = arabic_share(text);
        let chars = text.chars().count();
        if share < 0.3 || chars < 40 || reported_tokens == 0 { return None; }
        let ratio = reported_tokens as f64 / (chars as f64 / 4.0);
        let raw = (1.0 + (ratio - 1.0) / share).clamp(0.5, 4.0);
        let mut m = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let f = match m.get(model) { Some(old) => (old + raw) / 2.0, None => raw };
        m.insert(model.into(), f);
        Some(f)
    }
    pub fn estimate(&self, model: &str, text: &str) -> usize {
        let base = text.chars().count() as f64 / 4.0;
        let share = arabic_share(text);
        (base * (1.0 + share * (self.factor(model) - 1.0))).ceil() as usize
    }
    pub fn to_json(&self) -> serde_json::Value {
        let m = self.map.lock().unwrap_or_else(|e| e.into_inner());
        serde_json::json!({"default":DEFAULT_AR_FACTOR,"models":m.clone()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tatweel_forms_and_fullwidth() {
        assert_eq!(normalize_input("مـــرحبـــا").text, "مرحبا");
        assert_eq!(normalize_input("ﻣﺮﺣﺒﺎ").text, "مرحبا");
        assert_eq!(normalize_input("ﻻ").text, "لا");
        assert_eq!(normalize_input("ｌｓ -ｌａ").text, "ls -la");
    }
    #[test]
    fn digits_only_in_code_and_paths() {
        assert_eq!(normalize_input("عندي ٣ ملفات").text, "عندي ٣ ملفات");
        assert_eq!(normalize_input("افتح src/file٢.rs دلوقتي").text, "افتح src/file2.rs دلوقتي");
        assert_eq!(normalize_input("شغّل `npm run test٣` و٥").text, "شغّل `npm run test3` و٥");
        assert_eq!(normalize_input("```\nx = ١٢\n```\nالسعر ١٢").text, "```\nx = 12\n```\nالسعر ١٢");
        assert_eq!(normalize_input("ok").changed, false);
        assert!(normalize_input("مـرحبا").changed);
    }
    #[test]
    fn factor_and_language() {
        let f = TokenFactors::new();
        assert_eq!(f.factor("m"), DEFAULT_AR_FACTOR);
        let v = f.record_probe("m", 60, 80, 25, 100).unwrap();
        assert!((v - (60.0 / 80.0) / (25.0 / 100.0)).abs() < 1e-9);
        assert!(f.estimate("m", "اقرأ الملف") > f.estimate("other", "read me aa") / 2);
        assert!(arabic_share("abc مرحبا") > 0.4 && arabic_share("abc") == 0.0);
        assert!(language_instruction("ar-EG").contains("left-to-right"));
        assert!(language_instruction("en-US").is_empty());
    }
}
