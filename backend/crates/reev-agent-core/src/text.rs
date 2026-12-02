//! Arabic-aware text helpers.

/// Strip bidi/format control marks (LRM, RLM, ALM, embeddings, isolates, ZW joiners except none) and
/// tatweel so titles and previews are clean; keeps the letters and ZWNJ (needed for Persian/Arabic).
pub fn strip_marks(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(*c as u32,
                0x200E | 0x200F | 0x061C | 0x202A..=0x202E | 0x2066..=0x2069 | 0x0640 | 0xFEFF)
        })
        .collect()
}

/// Map Arabic-Indic and Persian digits to ASCII (for search/normalisation only).
pub fn normalize_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c as u32 {
            0x0660..=0x0669 => char::from_u32(c as u32 - 0x0660 + '0' as u32).unwrap(),
            0x06F0..=0x06F9 => char::from_u32(c as u32 - 0x06F0 + '0' as u32).unwrap(),
            _ => c,
        })
        .collect()
}

pub fn has_arabic(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF))
}

/// Single-line title: first non-empty line, marks stripped, whitespace collapsed, cut at `max`
/// *characters* (never inside a UTF-8 sequence or between a base letter and its combining marks).
pub fn make_title(s: &str, max: usize) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let clean = strip_marks(line);
    let collapsed = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = collapsed.chars().collect();
    if chars.len() <= max {
        return collapsed;
    }
    let mut end = max;
    // do not leave a dangling combining mark (harakat, U+064B..U+065F, U+0670) at the cut
    while end < chars.len() && matches!(chars[end] as u32, 0x064B..=0x065F | 0x0670 | 0x0300..=0x036F) {
        end += 1;
    }
    let mut out: String = chars[..end].iter().collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_arabic_cut() {
        let t = make_title("\u{200F}  ازيك يا باشا، عايز أعمل تطبيق أندرويد بالكامل بدون نود وبسرعة كبيرة جدا", 20);
        assert!(t.ends_with('…'));
        assert_eq!(t.chars().count(), 21);
        assert!(!t.contains('\u{200F}'));
    }
    #[test]
    fn digits() {
        assert_eq!(normalize_digits("٢٠٢٦ ۱۲"), "2026 12");
    }
    #[test]
    fn harakat_not_split() {
        let s = "كَتَبَ كَتَبَ كَتَبَ";
        let t = make_title(s, 2);
        // cut after 'كَ' (letter + fatha) and no mark dangling as first char after the ellipsis point
        assert!(t.starts_with("كَ"));
    }
}

/// Split into (is_code, segment): fenced blocks and inline backtick spans are code, the rest is prose.
fn code_split(s: &str) -> Vec<(bool, &str)> {
    let mut out = vec![];
    let (mut i, mut start) = (0usize, 0usize);
    let b = s.as_bytes();
    while i < b.len() {
        if b[i] == b'`' {
            let n = b[i..].iter().take_while(|c| **c == b'`').count();
            let fence = &s[i..i + n];
            if let Some(end) = s[i + n..].find(fence) {
                if start < i {
                    out.push((false, &s[start..i]));
                }
                let e = i + n + end + n;
                out.push((true, &s[i..e]));
                i = e;
                start = e;
                continue;
            }
            i += n;
            continue;
        }
        i += 1;
    }
    if start < s.len() {
        out.push((false, &s[start..]));
    }
    out
}

fn technical_token(t: &str) -> bool {
    t.chars().any(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '\\' | '_')) || t.starts_with(['-', '~', '$'])
}

/// Model-facing copy of a user message (the stored original is never changed):
/// * prose that contains Arabic: NFKC (folds presentation forms), tatweel stripped;
/// * Arabic-Indic / Persian digits become ASCII only where they must be exact: inside code spans and fences, and in
///   tokens that look like paths, flags, identifiers or commands (an ASCII letter, `/`, `\`, `_`, or a leading `-`, `~`, `$`);
///   digits in plain Arabic prose stay as typed;
/// * prose without Arabic and code (apart from digits) are left byte for byte.
pub fn normalize_user_input(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(s.len());
    for (code, seg) in code_split(s) {
        if code {
            out.push_str(&normalize_digits(seg));
            continue;
        }
        let seg: String = if has_arabic(seg) { seg.nfkc().filter(|c| *c != '\u{0640}').collect() } else { seg.to_string() };
        let mut word = String::new();
        let mut flush = |w: &mut String, out: &mut String| {
            if !w.is_empty() {
                if technical_token(w) {
                    out.push_str(&normalize_digits(w));
                } else {
                    out.push_str(w);
                }
                w.clear();
            }
        };
        for c in seg.chars() {
            if c.is_whitespace() {
                flush(&mut word, &mut out);
                out.push(c);
            } else {
                word.push(c);
            }
        }
        flush(&mut word, &mut out);
    }
    out
}

/// System-prompt rule for Arabic-first replies (English on purpose: instructions and tool text stay English).
pub const REPLY_LANGUAGE_RULE: &str = "Reply in the language the user writes in (for example Egyptian Arabic). Keep code, identifiers, file paths, commands and error text in English, written left to right and inside code spans or blocks. Summaries use the user's language; code references stay verbatim.";
