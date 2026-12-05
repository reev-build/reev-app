//! Search-only text normalization. The stored message text is never changed; only the copy that
//! goes into the FTS index, the query, and find-in-conversation matching is folded.
//!
//! Folds: Arabic diacritics (harakat, shadda, sukun, dagger alef, Quranic marks) and tatweel are
//! dropped; alef with hamza/madda/wasla -> bare alef; alef maqsura and Persian yeh -> yeh; Persian
//! keheh -> kaf; Arabic-Indic and Persian digits -> ASCII; zero-width and bidi controls dropped;
//! everything lowercased. Ta marbuta -> heh is on by default: it is the one fold that costs no
//! measured precision (docs/arabic-search-eval.md). Hamza on either seat (waw or ya) -> waw, and
//! clitic stripping, stay opt-in.
//! Latin diacritics are left to the FTS5
//! `unicode61 remove_diacritics 2` tokenizer (index/query side) and are NOT folded by `fold_stream`
//! (find-in-conversation), see its docs.

/// Bump when the folding rules change. The index rebuilds itself when the stored value differs.
pub const NORM_VERSION: u32 = 1;

/// Options for [`normalize_with`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NormOptions {
    /// Fold ta marbuta to heh. On by default: it is the one fold with no measured precision cost
    /// (docs/arabic-search-eval.md: macro recall 0.71 -> 0.84, F1 0.81 -> 0.89, precision flat at
    /// 0.94), and without it the dialect -h spellings (عايزه/عايزة, مدرسه/مدرسة) miss each other.
    /// Turning it off still works and changes the normalizer key, so the index rebuilds.
    pub fold_ta_marbuta: bool,
    /// Fold hamza on either seat (waw or ya) to waw. Off by default. Folding both seats to one
    /// letter is what unifies the two legal spellings of a word like مسؤول/مسئول (folding each hamza
    /// to its own carrier leaves them م سوول vs م سيول, still split); as a side effect it also unifies
    /// the Egyptian dropped-hamza spellings (سوال/سؤال, شوون/شؤون). It merges distinct words that
    /// differ only by a seat (ذئب/ذوب, سئم/سوم, لؤلؤ/لولو), which costs precision - measured in
    /// docs/arabic-search-eval.md.
    pub fold_hamza_seats: bool,
    /// Strip common Arabic clitics per token (definite article and leading conjunctions/prepositions,
    /// pronominal suffixes). Off by default. A light stemmer: it improves recall on inflected text and
    /// can over-strip (a false prefix or suffix comes off a word that happens to start or end with one),
    /// which costs precision. See docs/arabic-search-eval.md.
    pub strip_clitics: bool,
}

impl Default for NormOptions {
    fn default() -> Self {
        Self { fold_ta_marbuta: true, fold_hamza_seats: false, strip_clitics: false }
    }
}

/// Leading clitics, longest first. Applied after char folding, so alef variants are already bare alef.
const PREFIXES: [&str; 9] = ["\u{0648}\u{0627}\u{0644}", "\u{0641}\u{0627}\u{0644}", "\u{0628}\u{0627}\u{0644}", "\u{0643}\u{0627}\u{0644}", "\u{0644}\u{0644}", "\u{0627}\u{0644}", "\u{0648}", "\u{0641}", "\u{0628}"];
// وال, فال, بال, كال, لل, ال, و, ف, ب
/// Trailing clitics (pronominal suffixes), longest first.
const SUFFIXES: [&str; 9] = ["\u{0647}\u{0645}", "\u{0647}\u{0646}", "\u{0643}\u{0645}", "\u{0643}\u{0646}", "\u{0646}\u{0627}", "\u{0647}\u{0627}", "\u{0647}", "\u{0643}", "\u{064A}"];
// هم, هن, كم, كن, نا, ها, ه, ك, ي
/// A stem keeps at least this many characters; shorter remainders mean the "clitic" was really part of the
/// word (في, به, على, علي, بحر, بيت all keep their spelling). 3, not 2, on purpose.
const MIN_STEM: usize = 3;

/// Frequent function words (normalized forms) that are never stripped: otherwise عليكم would collapse to
/// the name علي, فيها to في, and so on. Keep this list short; every entry is a word whose stripped stem is
/// another real word.
const PROTECTED: [&str; 24] = [
    "\u{0639}\u{0644}\u{064A}", "\u{0639}\u{0644}\u{064A}\u{0643}", "\u{0639}\u{0644}\u{064A}\u{0643}\u{0645}", "\u{0639}\u{0644}\u{064A}\u{0647}", "\u{0639}\u{0644}\u{064A}\u{0647}\u{0627}", "\u{0639}\u{0644}\u{064A}\u{0647}\u{0645}", "\u{0639}\u{0644}\u{064A}\u{0646}\u{0627}",
    // علي عليك عليكم عليه عليها عليهم علينا
    "\u{0641}\u{064A}", "\u{0641}\u{064A}\u{0647}", "\u{0641}\u{064A}\u{0647}\u{0627}", "\u{0641}\u{064A}\u{0647}\u{0645}", "\u{0641}\u{064A}\u{0643}", "\u{0641}\u{064A}\u{0643}\u{0645}", "\u{0641}\u{064A}\u{0646}\u{0627}",
    // في فيه فيها فيهم فيك فيكم فينا
    "\u{0645}\u{0646}\u{0647}", "\u{0645}\u{0646}\u{0647}\u{0627}", "\u{0645}\u{0646}\u{0647}\u{0645}", "\u{0645}\u{0646}\u{064A}", "\u{0645}\u{0646}\u{0646}\u{0627}",
    // منه منها منهم مني مننا
    "\u{0639}\u{0646}\u{0647}", "\u{0639}\u{0646}\u{0647}\u{0627}", "\u{0639}\u{0646}\u{0647}\u{0645}", "\u{0639}\u{0646}\u{064A}", "\u{0645}\u{0639}\u{064A}",
    // عنه عنها عنهم عني معي
];

/// Strip one prefix and one suffix from a normalized token when a stem of at least MIN_STEM chars remains.
pub fn strip_clitics(token: &str) -> &str {
    if PROTECTED.contains(&token) {
        return token;
    }
    let mut t = token;
    for p in PREFIXES {
        if let Some(rest) = t.strip_prefix(p) {
            if rest.chars().count() >= MIN_STEM {
                t = rest;
                break;
            }
        }
    }
    for s in SUFFIXES {
        if let Some(rest) = t.strip_suffix(s) {
            if rest.chars().count() >= MIN_STEM {
                t = rest;
                break;
            }
        }
    }
    t}

/// True for characters that normalization drops: Arabic marks, tatweel, zero-width and bidi controls.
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
        '\u{0624}' | '\u{0626}' if o.fold_hamza_seats => '\u{0648}',
        '\u{0660}'..='\u{0669}' => char::from(b'0' + (c as u32 - 0x0660) as u8),
        '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (c as u32 - 0x06F0) as u8),
        _ => return Some(c),
    })
}

/// Normalize `s` with explicit options: fold Arabic variants, drop marks and controls, lowercase.
pub fn normalize_with(s: &str, o: &NormOptions) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if let Some(f) = fold_char(c, o) {
            out.extend(f.to_lowercase());
        }
    }
    out
}
/// Normalize `s` with default options.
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
    tokens_with(s, &NormOptions::default())
}

/// [`tokens`] with explicit options. With `strip_clitics` each token also loses one clitic prefix and
/// suffix (see [`strip_clitics`]).
pub fn tokens_with(s: &str, o: &NormOptions) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let push = |cur: &mut String, v: &mut Vec<String>| {
        if !cur.is_empty() {
            let n = normalize_with(cur, o);
            if !n.is_empty() {
                let n = if o.strip_clitics { strip_clitics(&n).to_string() } else { n };
                if !n.is_empty() {
                    v.push(n);
                }
            }
            cur.clear();
        }
    };
    for c in s.chars() {
        if is_word_char(c) {
            cur.push(c);
        } else {
            push(&mut cur, &mut v);
        }
    }
    push(&mut cur, &mut v);
    v
}

/// The string stored in the FTS index for `s`. Default options keep the whole normalized text (the FTS5
/// tokenizer splits it); with `strip_clitics` the per-token stripped tokens are joined, because the FTS5
/// tokenizer knows nothing about clitics.
pub fn index_text(s: &str, o: &NormOptions) -> String {
    if o.strip_clitics {
        tokens_with(s, o).join(" ")
    } else {
        normalize_with(s, o)
    }
}

/// The meta-key value recording which normalizer and options built the index; a change forces a rebuild.
pub fn norm_key(o: &NormOptions) -> String {
    let mut k = NORM_VERSION.to_string();
    if o.fold_ta_marbuta {
        k.push_str("+tm");
    }
    if o.fold_hamza_seats {
        k.push_str("+hz");
    }
    if o.strip_clitics {
        k.push_str("+clitics");
    }
    k
}

/// Normalized chars with the UTF-16 range each one came from in the original string.
/// Used for substring find. Characters are folded one by one; lowercase expansions map every
/// produced char to the same source range. Latin diacritics are kept as they are here.
pub struct Folded {
    /// Normalized characters.
    pub chars: Vec<char>,
    /// For each normalized character, the UTF-16 range `(start, end)` it came from in the original string.
    pub src: Vec<(u32, u32)>,
}
/// Normalize `s` character by character, keeping the source UTF-16 range of every output character, for substring find.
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
