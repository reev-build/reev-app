//! §34.19 (2P Mode): Arabic normalization for search. Reference: packages/server/src/
//! dbArabicNormalize.ts. The guarantee lives in code, not in prompt instructions: the model
//! forgets a REPLACE level, the module does not.
//!
//! Field root cause (reference, measured on the user's DB): the name column collation is
//! `SQL_Latin1_General_CP1_CI_AS`, so SQL Server treats hamza forms, ta marbuta and alef
//! maqsura as distinct - `N'أحمد' = N'احمد'` returns 0 rows and `LIKE N'%احمد%'` misses the
//! stored `أحمد`. 67 of 100 names needed normalization; an unnormalized search returns a
//! FALSE ZERO, which is worse than a short result because it answers "no such person".
//!
//! Two rules from the reference field report (§34.21) are load-bearing:
//! 1. Arabic literals inside the SQL text get mangled on the way to the driver, so every
//!    replacement pair travels as a bound parameter, never as an inline literal.
//! 2. The column collation makes Arabic letters compare EQUAL in REPLACE (`REPLACE(name,
//!    N'ة', N'ه')` also replaced «و», turning «متوسط» into «مهوسط»), so the input is forced
//!    to a binary collation before the REPLACE chain.

use unicode_normalization::UnicodeNormalization;

/// Single source for three consumers: the T-SQL expression, the Rust normalization, and tests.
/// Both sides are normalized with the same map - any divergence loses rows.
pub const ARABIC_REPLACEMENTS: [(char, &str); 21] = [
    // hamza forms -> bare alef
    ('\u{0623}', "\u{0627}"), // أ -> ا
    ('\u{0625}', "\u{0627}"), // إ -> ا
    ('\u{0622}', "\u{0627}"), // آ -> ا
    ('\u{0671}', "\u{0627}"), // ٱ -> ا
    ('\u{0672}', "\u{0627}"), // ٲ -> ا
    ('\u{0673}', "\u{0627}"), // ٳ -> ا
    // alef maqsura -> ya
    ('\u{0649}', "\u{064A}"), // ى -> ي
    // ta marbuta -> ha
    ('\u{0629}', "\u{0647}"), // ة -> ه
    // tatweel (kashida): decorative, no meaning in search
    ('\u{0640}', ""), // ـ
    // diacritics
    ('\u{064B}', ""), // ً
    ('\u{064C}', ""), // ٌ
    ('\u{064D}', ""), // ٍ
    ('\u{064E}', ""), // َ
    ('\u{064F}', ""), // ُ
    ('\u{0650}', ""), // ِ
    ('\u{0651}', ""), // ّ
    ('\u{0652}', ""), // ْ
    ('\u{0653}', ""), // ٓ
    ('\u{0654}', ""), // ٔ
    ('\u{0655}', ""), // ٕ
    ('\u{0670}', ""), // ٰ
];

/// Binary collation forced on the input before the REPLACE chain (reference §34.21).
pub const BINARY_COLLATION: &str = "Latin1_General_100_BIN2";

/// Rust-side normalization (NFC first, then the map, then whitespace collapse).
pub fn normalize_arabic_text(value: &str) -> String {
    let mut out: String = value.nfc().collect();
    for (from, to) in ARABIC_REPLACEMENTS {
        if out.contains(from) {
            out = out.replace(from, to);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Does the text need normalization? (diagnostics only - search always normalizes)
pub fn needs_arabic_normalization(value: &str) -> bool {
    ARABIC_REPLACEMENTS.iter().any(|(from, _)| value.contains(*from))
}

/// Search key matching the SQL expression's semantics: normalized, spaces removed, lowercase.
pub fn build_search_key(value: &str) -> String {
    normalize_arabic_text(value).split_whitespace().collect::<String>().to_lowercase()
}

/// Parameterized T-SQL search-key expression. Returns the SQL (referencing `@P{n}` starting at
/// `first_param`) and the bound values in parameter order. The caller must bind them as
/// `@P{first_param}` .. `@P{first_param + values.len() - 1}` on a parameterized query - never
/// inline them (reference §34.21 root cause 1).
pub fn build_tsql_search_key_expression(expression: &str, first_param: usize) -> (String, Vec<String>) {
    let mut values = Vec::with_capacity(ARABIC_REPLACEMENTS.len() * 2 + 1);
    let mut expr = format!("({expression} COLLATE {BINARY_COLLATION})");
    let mut n = first_param;
    for (from, to) in ARABIC_REPLACEMENTS {
        expr = format!("REPLACE({expr}, @P{n}, @P{})", n + 1);
        values.push(from.to_string());
        values.push(to.to_string());
        n += 2;
    }
    // The ASCII space stays literal: no encoding ambiguity.
    expr = format!("LOWER(REPLACE({expr}, @P{n}, ''))");
    values.push(" ".to_string());
    (expr, values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hamza_forms_collapse_to_bare_alef() {
        assert_eq!(normalize_arabic_text("أحمد"), "احمد");
        assert_eq!(normalize_arabic_text("إبراهيم"), "ابراهيم");
        assert_eq!(normalize_arabic_text("آدم"), "ادم");
    }

    #[test]
    fn ta_marbuta_and_alef_maqsura_fold() {
        assert_eq!(normalize_arabic_text("فاطمة"), "فاطمه");
        assert_eq!(normalize_arabic_text("مصطفى"), "مصطفي");
    }

    #[test]
    fn diacritics_and_tatweel_are_removed() {
        assert_eq!(normalize_arabic_text("مُحَمَّد"), "محمد");
        assert_eq!(normalize_arabic_text("محـــمد"), "محمد");
    }

    #[test]
    fn whitespace_collapses_and_trims() {
        assert_eq!(normalize_arabic_text("  أحمد   محمد "), "احمد محمد");
    }

    #[test]
    fn search_key_drops_spaces_and_lowercases() {
        assert_eq!(build_search_key("أحمد محمد"), "احمدمحمد");
        assert_eq!(build_search_key("Ahmed  ALI"), "ahmedali");
    }

    #[test]
    fn expression_forces_binary_collation_and_parameterizes_every_replacement() {
        let (expr, values) = build_tsql_search_key_expression("c.[Name]", 1);
        assert!(expr.contains("COLLATE Latin1_General_100_BIN2"), "binary collation is load-bearing: {expr}");
        assert!(expr.starts_with("LOWER(REPLACE("));
        // one pair per replacement plus the literal space
        assert_eq!(values.len(), ARABIC_REPLACEMENTS.len() * 2 + 1);
        assert_eq!(values[0], "أ");
        assert_eq!(values[1], "ا");
        assert_eq!(values[values.len() - 1], " ");
        // no Arabic literal may appear inside the SQL text itself
        assert!(!expr.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)), "SQL text must carry no Arabic literals: {expr}");
        assert!(expr.contains("@P1") && expr.contains(&format!("@P{}", values.len())));
    }

    #[test]
    fn parameter_offset_is_honored() {
        let (expr, values) = build_tsql_search_key_expression("x", 5);
        assert!(expr.contains("@P5"));
        assert!(expr.contains(&format!("@P{}", 5 + values.len() - 1)));
    }

    #[test]
    fn needs_normalization_detects_hamza() {
        assert!(needs_arabic_normalization("أحمد"));
        assert!(!needs_arabic_normalization("احمد"));
    }
}
