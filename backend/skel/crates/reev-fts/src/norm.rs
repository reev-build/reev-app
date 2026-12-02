//! Search-only text normalization. The stored message text is never changed; only the copy that
//! goes into the FTS index, the query, and find-in-conversation matching is folded.
//!
//! Folds: Arabic diacritics (harakat, shadda, sukun, dagger alef, Quranic marks) and tatweel are
//! dropped; alef with hamza/madda/wasla -> bare alef; alef maqsura and Persian yeh -> yeh; Persian
//! keheh -> kaf; Arabic-Indic and Persian digits -> ASCII; zero-width and bidi controls dropped;
//! everything lowercased. Optionally ta marbuta -> heh. Latin diacritics are left to the FTS5
//! `unicode61 remove_diacritics 2` tokenizer (index/query side) and are NOT folded by `fold_stream`
//! (find-in-conversation), see its docs.

/// Bump when the folding rules change. The index rebuilds itself when the stored value differs.
pub const NORM_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NormOptions {
    pub fold_ta_marbuta: bool,
}
impl Default for NormOptions {
    fn default() -> Self {
        Self { fold_ta_marbuta: false }
    }
}

pub fn is_strip_mark(c: char) -> bool {
    matches!(c as u32,
        0x0640 | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E8 | 0x06EA..=0x06ED | 0x08D3..=0x08FF
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)
}

fn fold_char(c: char, o: &NormOptions) -> Option<char> {
    if is_strip_mark(c) {
        return None;
    }
    Some(match c {
        '\u{0623}' | '\u{0625}' | '\u{0622}' | '\u{0671}' => '\u{0627}',
        '\u{0649}' | '\u{06CC}' => '\u{064A}',
        '\u{06A9}' => '\u{0643}',
        '\u{0629}' if o.fold_ta_marbuta => '\u{0647}',
        '\u{0660}'..='\u{0669}' => char::from(b'0' + (c as u32 - 0x0660) as u8),
        '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (c as u32 - 0x06F0) as u8),
        _ => return Some(c),
    })
}

pub fn normalize_with(s: &str, o: &NormOptions) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if let Some(f) = fold_char(c, o) {
            out.extend(f.to_lowercase());
        }
    }
    out
}
pub fn normalize(s: &str) -> String {
    normalize_with(s, &NormOptions::default())
}

/// Word characters for tokenizing: alphanumerics plus the marks we strip (so a vocalized word stays
/// one word).
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || (is_strip_mark(c) && !matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF))
}

/// Normalized word tokens of a string (what the index stores, split the way the query is split).
pub fn tokens(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if is_word_char(c) {
            cur.push(c);
        } else if !cur.is_empty() {
            let n = normalize(&cur);
            if !n.is_empty() {
                v.push(n);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        let n = normalize(&cur);
        if !n.is_empty() {
            v.push(n);
        }
    }
    v
}

/// Normalized chars with the UTF-16 range each one came from in the original string.
/// Used for substring find. Characters are folded one by one; lowercase expansions map every
/// produced char to the same source range. Latin diacritics are kept as they are here.
pub struct Folded {
    pub chars: Vec<char>,
    pub src: Vec<(u32, u32)>,
}
pub fn fold_stream(s: &str) -> Folded {
    let o = NormOptions::default();
    let mut chars = Vec::new();
    let mut src = Vec::new();
    let mut pos = 0u32;
    for c in s.chars() {
        let w = c.len_utf16() as u32;
        if let Some(f) = fold_char(c, &o) {
            for l in f.to_lowercase() {
                chars.push(l);
                src.push((pos, pos + w));
            }
        }
        pos += w;
    }
    Folded { chars, src }
}
