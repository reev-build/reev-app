//! Port of `engine/hash.ts`: canonical JSON (object keys sorted by UTF-16 code unit order, undefined
//! members absent) and 32-bit FNV-1a over UTF-16 code units, both byte-identical to the reference so a
//! journal written by the original engine replays here and vice versa.

use serde_json::Value;

fn js_number(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    let f = n.as_f64().unwrap_or(0.0);
    if !f.is_finite() {
        return "null".into();
    }
    if f == 0.0 {
        return "0".into();
    }
    // ECMAScript Number::toString
    let neg = f < 0.0;
    let a = f.abs();
    let sci = format!("{:e}", a); // d.ddde[-]x, shortest round-trip digits
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n10 = exp + 1; // position of the decimal point
    let body = if k <= n10 && n10 <= 21 {
        format!("{}{}", digits, "0".repeat((n10 - k) as usize))
    } else if 0 < n10 && n10 <= 21 {
        format!("{}.{}", &digits[..n10 as usize], &digits[n10 as usize..])
    } else if -6 < n10 && n10 <= 0 {
        format!("0.{}{}", "0".repeat((-n10) as usize), digits)
    } else {
        let e = n10 - 1;
        let sign = if e < 0 { '-' } else { '+' };
        if k == 1 {
            format!("{}e{}{}", digits, sign, e.abs())
        } else {
            format!("{}.{}e{}{}", &digits[..1], &digits[1..], sign, e.abs())
        }
    };
    if neg {
        format!("-{body}")
    } else {
        body
    }
}

fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// JS `JSON.stringify` for a string (serde_json matches the escapes JS uses).
fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

pub fn canonical_json(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => js_number(n),
        Value::String(s) => js_string(s),
        Value::Array(a) => format!("[{}]", a.iter().map(canonical_json).collect::<Vec<_>>().join(",")),
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by(|a, b| utf16_cmp(a, b));
            let parts: Vec<String> = keys.into_iter().map(|k| format!("{}:{}", js_string(k), canonical_json(&m[k]))).collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

/// FNV-1a 32-bit over UTF-16 code units (low byte then high byte of each unit), 8 hex digits.
pub fn fnv1a(input: &str) -> String {
    let mut hash: u32 = 0x811c9dc5;
    for u in input.encode_utf16() {
        hash ^= (u & 0xff) as u32;
        hash ^= ((u >> 8) & 0xff) as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    format!("{hash:08x}")
}

pub fn input_hash(v: &Value) -> String {
    fnv1a(&canonical_json(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_sorts_keys_and_matches_js_numbers() {
        assert_eq!(canonical_json(&json!({"b":1,"a":[true,null,"x"]})), r#"{"a":[true,null,"x"],"b":1}"#);
        assert_eq!(canonical_json(&json!(1.0)), "1");
        assert_eq!(canonical_json(&json!(0.1)), "0.1");
        assert_eq!(canonical_json(&json!(1e21)), "1e+21");
        assert_eq!(canonical_json(&json!(1.5e-7)), "1.5e-7");
        assert_eq!(canonical_json(&json!(-2.5)), "-2.5");
        assert_eq!(canonical_json(&json!(123456789012345680000.0)), "123456789012345680000");
    }
    #[test]
    fn key_order_is_utf16_not_codepoint() {
        // U+FF5E (BMP) sorts after U+1F600 (astral, surrogate D83D) in UTF-16 order, before it by code point.
        let v = json!({"\u{ff5e}":1,"\u{1f600}":2});
        assert!(canonical_json(&v).starts_with("{\"\u{1f600}\""));
    }
    #[test]
    fn fnv_vectors() {
        assert_eq!(fnv1a(""), "811c9dc5");
        // 'a' = 0x61: (0x811c9dc5 ^ 0x61 ^ 0) * 0x01000193
        assert_eq!(fnv1a("a"), "e40c292c");
        // Arabic: the high byte is mixed in as well
        assert_ne!(fnv1a("ع"), fnv1a("\u{0039}"));
        assert_eq!(fnv1a("مرحبا").len(), 8);
    }
}
