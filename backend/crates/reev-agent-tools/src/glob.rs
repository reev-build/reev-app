//! Glob -> regex (`**`, `*`, `?`, `[..]`, `{a,b}`), used by Glob/Grep filters and permission rules.
use regex::Regex;

pub fn to_regex(glob: &str) -> Option<Regex> {
    let cs: Vec<char> = glob.chars().collect();
    let mut out = String::from("^");
    let mut i = 0;
    let mut brace = 0usize;
    while i < cs.len() {
        let c = cs[i];
        match c {
            '*' => {
                if i + 1 < cs.len() && cs[i + 1] == '*' {
                    i += 1;
                    if i + 1 < cs.len() && cs[i + 1] == '/' {
                        i += 1;
                        out.push_str("(?:.*/)?");
                    } else {
                        out.push_str(".*");
                    }
                } else {
                    out.push_str("[^/]*");
                }
            }
            '?' => out.push_str("[^/]"),
            '[' => {
                // character class passthrough
                let mut j = i + 1;
                while j < cs.len() && cs[j] != ']' {
                    j += 1;
                }
                if j >= cs.len() {
                    out.push_str("\\[");
                } else {
                    let mut body: String = cs[i + 1..j].iter().collect();
                    if body.starts_with('!') {
                        body.replace_range(0..1, "^");
                    }
                    out.push('[');
                    out.push_str(&body.replace('\\', "\\\\"));
                    out.push(']');
                    i = j;
                }
            }
            '{' => {
                brace += 1;
                out.push_str("(?:");
            }
            '}' if brace > 0 => {
                brace -= 1;
                out.push(')');
            }
            ',' if brace > 0 => out.push('|'),
            c => {
                let mut b = [0u8; 4];
                out.push_str(&regex::escape(c.encode_utf8(&mut b)));
            }
        }
        i += 1;
    }
    if brace > 0 {
        return None;
    }
    out.push('$');
    Regex::new(&out).ok()
}

pub fn matches(glob: &str, path: &str) -> bool {
    to_regex(glob).map(|r| r.is_match(path)).unwrap_or(false)
}

/// Pattern without `/` matches the basename anywhere (like ripgrep `--glob`); with `/` it matches the relative path.
pub fn matches_path(glob: &str, rel: &str) -> bool {
    if glob.contains('/') {
        matches(glob.trim_start_matches("./"), rel)
    } else {
        let base = rel.rsplit('/').next().unwrap_or(rel);
        matches(glob, base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn globs() {
        assert!(matches("**/*.rs", "src/a/b.rs"));
        assert!(matches("**/*.rs", "b.rs"));
        assert!(!matches("*.rs", "src/b.rs"));
        assert!(matches("*.{ts,tsx}", "x.tsx"));
        assert!(matches("src/**", "src/a/b"));
        assert!(matches_path("*.md", "docs/ملف.md"));
        assert!(matches("a?c", "abc"));
        assert!(!matches("{a", "a"));
    }
}
