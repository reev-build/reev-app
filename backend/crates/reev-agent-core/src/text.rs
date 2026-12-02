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
