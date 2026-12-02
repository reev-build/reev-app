//! Loose frontmatter parsing, compatible with the original runtime semantics.
use serde_json::{Map, Value};

/// Split `---` frontmatter from body. BOM and CRLF are normalised.
pub fn split(content: &str) -> (Option<String>, String) {
    let n = content.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let lines: Vec<&str> = n.split('\n').collect();
    if lines.first().map(|l| l.trim()) != Some("---") {
        return (None, n);
    }
    match lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, l)| l.trim() == "---")
    {
        Some((end, _)) => (Some(lines[1..end].join("\n")), lines[end + 1..].join("\n")),
        None => (None, n),
    }
}

/// Parse `key: value` / `- item` frontmatter into a JSON object.
pub fn parse_loose(fm: &str) -> Map<String, Value> {
    let mut out = Map::new();
    let mut pending: Option<String> = None;
    for raw in fm.lines() {
        let line = raw.trim_end();
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let (Some(rest), Some(key)) = (t.strip_prefix("- "), pending.as_ref()) {
            let v = scalar(rest);
            if let Some(Value::Array(a)) = out.get_mut(key) {
                a.push(v);
            }
            continue;
        }
        pending = None;
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let k = k.trim();
        let valid = k.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && k.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !valid || line.starts_with(char::is_whitespace) {
            continue;
        }
        if v.trim().is_empty() {
            out.insert(k.to_string(), Value::Array(vec![]));
            pending = Some(k.to_string());
        } else {
            out.insert(k.to_string(), scalar(v));
        }
    }
    out
}

fn strip_comment(v: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for (i, c) in v.char_indices() {
        if (c == '"' || c == '\'') && prev != '\\' {
            quote = if quote == Some(c) {
                None
            } else {
                quote.or(Some(c))
            };
        }
        if quote.is_none() && c == '#' && prev.is_whitespace() {
            return v[..i].trim_end();
        }
        prev = c;
    }
    v
}

fn unquote(v: &str) -> String {
    let b = v.as_bytes();
    if b.len() >= 2
        && ((b[0] == b'"' && b[b.len() - 1] == b'"') || (b[0] == b'\'' && b[b.len() - 1] == b'\''))
    {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

fn split_list(v: &str) -> Vec<String> {
    let (mut items, mut cur, mut q, mut depth) = (vec![], String::new(), None::<char>, 0i32);
    for c in v.chars() {
        if (c == '"' || c == '\'') && q.is_none() {
            q = Some(c);
        } else if q == Some(c) {
            q = None;
        }
        if q.is_none() && c == '(' {
            depth += 1;
        }
        if q.is_none() && c == ')' {
            depth = (depth - 1).max(0);
        }
        if q.is_none() && depth == 0 && c == ',' {
            if !cur.trim().is_empty() {
                items.push(cur.trim().to_string());
            }
            cur.clear();
            continue;
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        items.push(cur.trim().to_string());
    }
    items
}

pub fn scalar(raw: &str) -> Value {
    let v = strip_comment(raw.trim());
    match v {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        _ => {}
    }
    if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(n) = v.parse::<u64>() {
            return Value::from(n);
        }
    }
    if v.starts_with('[') && v.ends_with(']') && v.len() >= 2 {
        return Value::Array(
            split_list(&v[1..v.len() - 1])
                .iter()
                .map(|i| Value::String(unquote(strip_comment(i.trim()))))
                .collect(),
        );
    }
    if v.starts_with('{') && v.ends_with('}') {
        return serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.to_string()));
    }
    Value::String(unquote(v))
}

pub fn get_str(m: &Map<String, Value>, k: &str) -> Option<String> {
    m.get(k)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// List value as strings: arrays or comma separated strings.
pub fn get_list(m: &Map<String, Value>, k: &str) -> Option<Vec<String>> {
    let l: Vec<String> = match m.get(k)? {
        Value::Array(a) => a
            .iter()
            .filter_map(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .collect(),
        Value::String(s) => split_list(s),
        _ => return None,
    };
    let l: Vec<String> = l.into_iter().filter(|s| !s.is_empty()).collect();
    (!l.is_empty()).then_some(l)
}

pub fn get_bool(m: &Map<String, Value>, k: &str) -> Option<bool> {
    match m.get(k)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Value::String(s) if s.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

/// Line-oriented split used by command files: first `---` pair anywhere (original semantics).
pub fn split_lines_fm(content: &str) -> (Vec<String>, Vec<String>) {
    let lines: Vec<&str> = content.split('\n').collect();
    let Some(start) = lines.iter().position(|l| l.trim() == "---") else {
        return (vec![], lines.iter().map(|s| s.to_string()).collect());
    };
    let Some(end) = lines
        .iter()
        .enumerate()
        .position(|(i, l)| i > start && l.trim() == "---")
    else {
        return (vec![], lines.iter().map(|s| s.to_string()).collect());
    };
    (
        lines[start + 1..end]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        lines[end + 1..].iter().map(|s| s.to_string()).collect(),
    )
}
