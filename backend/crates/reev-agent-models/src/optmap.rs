//! Port of `@zcode/model-option-map`: restricted CEL + ordered JSON merge patches.
//! A model's `optionSpecs.reasoningLevel.map` / `maxOutputTokens.map` is a restricted-CEL expression that
//! evaluates to a JSON object patch applied to the provider request body.
use serde_json::{Map, Number, Value};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OptMapError {
    #[error("{msg} at offset {offset}")]
    Cel { msg: String, offset: usize },
    #[error("{0}")]
    Map(String),
}
fn cel<T>(msg: impl Into<String>, offset: usize) -> Result<T, OptMapError> {
    Err(OptMapError::Cel { msg: msg.into(), offset })
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(f64),
    Op(&'static str),
    P(char),
    Eof,
}

fn tokenize(src: &str) -> Result<Vec<(Tok, usize)>, OptMapError> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '\'' || c == '"' {
            let start = i;
            i += 1;
            let mut v = String::new();
            loop {
                let Some(&ch) = cs.get(i) else { return cel("unterminated string literal", start) };
                if ch == c {
                    i += 1;
                    break;
                }
                if ch == '\n' || ch == '\r' {
                    return cel("unterminated string literal", start);
                }
                if ch != '\\' {
                    v.push(ch);
                    i += 1;
                    continue;
                }
                let eo = i;
                i += 1;
                let Some(&e) = cs.get(i) else { return cel("unterminated string escape", eo) };
                match e {
                    '\'' | '"' | '\\' => v.push(e),
                    'b' => v.push('\u{8}'),
                    'f' => v.push('\u{c}'),
                    'n' => v.push('\n'),
                    'r' => v.push('\r'),
                    't' => v.push('\t'),
                    'u' => {
                        let d: String = cs.iter().skip(i + 1).take(4).collect();
                        let Some(n) = (d.len() == 4).then(|| u32::from_str_radix(&d, 16).ok()).flatten() else {
                            return cel("invalid unicode escape", eo);
                        };
                        v.push(char::from_u32(n).unwrap_or('\u{fffd}'));
                        i += 4;
                    }
                    _ => return cel(format!("unsupported string escape \\{e}"), eo),
                }
                i += 1;
            }
            out.push((Tok::Str(v), start));
        } else if c.is_ascii_digit() {
            let start = i;
            let mut j = i;
            if cs[j] == '0' {
                j += 1;
            } else {
                while j < cs.len() && cs[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if j + 1 < cs.len() && cs[j] == '.' && cs[j + 1].is_ascii_digit() {
                j += 1;
                while j < cs.len() && cs[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if j < cs.len() && (cs[j] == 'e' || cs[j] == 'E') {
                let mut k = j + 1;
                if k < cs.len() && (cs[k] == '+' || cs[k] == '-') {
                    k += 1;
                }
                if k < cs.len() && cs[k].is_ascii_digit() {
                    while k < cs.len() && cs[k].is_ascii_digit() {
                        k += 1;
                    }
                    j = k;
                }
            }
            let s: String = cs[start..j].iter().collect();
            out.push((Tok::Num(s.parse().map_err(|_| OptMapError::Cel { msg: "invalid number literal".into(), offset: start })?), start));
            i = j;
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            out.push((Tok::Ident(cs[start..i].iter().collect()), start));
        } else {
            let pair: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            if let Some(op) = ["&&", "||", "==", "!=", "<=", ">="].iter().find(|o| **o == pair) {
                out.push((Tok::Op(op), i));
                i += 2;
            } else if let Some(op) = ["+", "-", "*", "/", "%", "!", "<", ">"].iter().find(|o| o.starts_with(c)) {
                out.push((Tok::Op(op), i));
                i += 1;
            } else if "{}[](),:?.".contains(c) {
                out.push((Tok::P(c), i));
                i += 1;
            } else {
                return cel(format!("unsupported token {:?}", c.to_string()), i);
            }
        }
    }
    out.push((Tok::Eof, cs.len()));
    Ok(out)
}

#[derive(Debug, Clone)]
enum Expr {
    Lit(Value),
    Input,
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    Unary(&'static str, Box<Expr>, usize),
    Binary(&'static str, Box<Expr>, Box<Expr>, usize),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
}
impl Expr {
    fn offset_of(&self) -> usize {
        match self {
            Expr::Unary(_, _, o) | Expr::Binary(_, _, _, o) => *o,
            _ => 0,
        }
    }
}

struct Parser<'a> {
    t: Vec<(Tok, usize)>,
    i: usize,
    var: &'a str,
}
impl Parser<'_> {
    fn cur(&self) -> &(Tok, usize) {
        &self.t[self.i.min(self.t.len() - 1)]
    }
    fn adv(&mut self) -> (Tok, usize) {
        let x = self.cur().clone();
        if x.0 != Tok::Eof {
            self.i += 1;
        }
        x
    }
    fn is_p(&self, c: char) -> bool {
        self.cur().0 == Tok::P(c)
    }
    fn consume(&mut self, c: char) -> bool {
        let y = self.is_p(c);
        if y {
            self.i += 1;
        }
        y
    }
    fn expect(&mut self, c: char) -> Result<(), OptMapError> {
        if self.consume(c) { Ok(()) } else { cel(format!("expected {:?}", c.to_string()), self.cur().1) }
    }
    fn parse(&mut self) -> Result<Expr, OptMapError> {
        let e = self.cond()?;
        let (tok, off) = self.cur().clone();
        match tok {
            Tok::Eof => Ok(e),
            Tok::P('.') => cel("member access is not supported", off),
            Tok::P('(') => cel("function calls are not supported", off),
            other => cel(format!("unexpected token {other:?}"), off),
        }
    }
    fn cond(&mut self) -> Result<Expr, OptMapError> {
        let c = self.bin(0)?;
        if !self.consume('?') {
            return Ok(c);
        }
        let a = self.cond()?;
        self.expect(':')?;
        let b = self.cond()?;
        Ok(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)))
    }
    fn bin(&mut self, level: usize) -> Result<Expr, OptMapError> {
        const LV: [&[&str]; 5] = [&["||"], &["&&"], &["==", "!="], &["<", "<=", ">", ">="], &["+", "-"]];
        if level == LV.len() + 1 {
            return self.unary();
        }
        let ops: &[&str] = if level < LV.len() { LV[level] } else { &["*", "/", "%"] };
        let mut e = self.bin(level + 1)?;
        while let (Tok::Op(o), off) = self.cur().clone() {
            if !ops.contains(&o) {
                break;
            }
            self.i += 1;
            let r = self.bin(level + 1)?;
            e = Expr::Binary(o, Box::new(e), Box::new(r), off);
        }
        Ok(e)
    }
    fn unary(&mut self) -> Result<Expr, OptMapError> {
        if let (Tok::Op(o @ ("!" | "-" | "+")), off) = self.cur().clone() {
            self.i += 1;
            return Ok(Expr::Unary(o, Box::new(self.unary()?), off));
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<Expr, OptMapError> {
        let (tok, off) = self.adv();
        match tok {
            Tok::Num(n) => {
                if !n.is_finite() || (n.fract() == 0.0 && n.abs() > 9007199254740991.0) {
                    return cel("number literal is not JSON-safe", off);
                }
                Ok(Expr::Lit(num(n)))
            }
            Tok::Str(s) => Ok(Expr::Lit(Value::String(s))),
            Tok::Ident(id) => {
                if self.is_p('(') {
                    return cel("function calls are not supported", self.cur().1);
                }
                match id.as_str() {
                    v if v == self.var => Ok(Expr::Input),
                    "true" => Ok(Expr::Lit(Value::Bool(true))),
                    "false" => Ok(Expr::Lit(Value::Bool(false))),
                    "null" => Ok(Expr::Lit(Value::Null)),
                    _ => cel(format!("unknown identifier {id:?}"), off),
                }
            }
            Tok::P('(') => {
                let e = self.cond()?;
                self.expect(')')?;
                Ok(e)
            }
            Tok::P('[') => {
                let mut v = vec![];
                if !self.consume(']') {
                    loop {
                        v.push(self.cond()?);
                        if !self.consume(',') {
                            break;
                        }
                    }
                    self.expect(']')?;
                }
                Ok(Expr::Array(v))
            }
            Tok::P('{') => {
                let mut v: Vec<(String, Expr)> = vec![];
                if !self.consume('}') {
                    loop {
                        let (k, ko) = self.adv();
                        let Tok::Str(k) = k else { return cel("object keys must be string literals", ko) };
                        if v.iter().any(|(x, _)| *x == k) {
                            return cel(format!("duplicate object key {k:?}"), ko);
                        }
                        self.expect(':')?;
                        v.push((k, self.cond()?));
                        if !self.consume(',') {
                            break;
                        }
                    }
                    self.expect('}')?;
                }
                Ok(Expr::Object(v))
            }
            other => cel(format!("unexpected token {other:?}"), off),
        }
    }
}

fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9.007199254740991e15 {
        Value::Number(Number::from(n as i64))
    } else {
        Number::from_f64(n).map(Value::Number).unwrap_or(Value::Null)
    }
}
fn as_num(v: &Value, off: usize) -> Result<f64, OptMapError> {
    v.as_f64().map_or_else(|| cel("numeric operand required", off), Ok)
}
fn as_bool(v: &Value, off: usize) -> Result<bool, OptMapError> {
    v.as_bool().map_or_else(|| cel("boolean operand required", off), Ok)
}
fn safe(n: f64, off: usize) -> Result<Value, OptMapError> {
    if !n.is_finite() || (n.fract() == 0.0 && n.abs() > 9007199254740991.0) {
        return cel("numeric result is not JSON-safe", off);
    }
    Ok(num(n))
}

fn eval(e: &Expr, input: &Value) -> Result<Value, OptMapError> {
    Ok(match e {
        Expr::Lit(v) => v.clone(),
        Expr::Input => input.clone(),
        Expr::Array(a) => Value::Array(a.iter().map(|x| eval(x, input)).collect::<Result<_, _>>()?),
        Expr::Object(o) => {
            let mut m = Map::new();
            for (k, v) in o {
                m.insert(k.clone(), eval(v, input)?);
            }
            Value::Object(m)
        }
        Expr::Unary(op, x, off) => {
            let v = eval(x, input)?;
            if *op == "!" {
                Value::Bool(!as_bool(&v, *off)?)
            } else {
                let n = as_num(&v, *off)?;
                safe(if *op == "-" { -n } else { n }, *off)?
            }
        }
        Expr::Cond(c, a, b) => {
            if as_bool(&eval(c, input)?, c.offset_of())? { eval(a, input)? } else { eval(b, input)? }
        }
        Expr::Binary(op, l, r, off) => {
            let lv = eval(l, input)?;
            match *op {
                "&&" => return Ok(Value::Bool(as_bool(&lv, l.offset_of())? && as_bool(&eval(r, input)?, r.offset_of())?)),
                "||" => return Ok(Value::Bool(as_bool(&lv, l.offset_of())? || as_bool(&eval(r, input)?, r.offset_of())?)),
                _ => {}
            }
            let rv = eval(r, input)?;
            match *op {
                "==" => Value::Bool(json_eq(&lv, &rv)),
                "!=" => Value::Bool(!json_eq(&lv, &rv)),
                "+" => {
                    if let (Some(a), Some(b)) = (lv.as_str(), rv.as_str()) {
                        Value::String(format!("{a}{b}"))
                    } else {
                        safe(as_num(&lv, l.offset_of())? + as_num(&rv, r.offset_of())?, *off)?
                    }
                }
                "-" | "*" | "/" | "%" => {
                    let (a, b) = (as_num(&lv, l.offset_of())?, as_num(&rv, r.offset_of())?);
                    safe(match *op { "-" => a - b, "*" => a * b, "/" => a / b, _ => a % b }, *off)?
                }
                _ => {
                    let ord = match (&lv, &rv) {
                        (Value::Number(a), Value::Number(b)) => a.as_f64().partial_cmp(&b.as_f64()),
                        (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
                        _ => return cel("comparison operands must have the same numeric or string type", *off),
                    }
                    .unwrap_or(std::cmp::Ordering::Equal);
                    Value::Bool(match *op {
                        "<" => ord.is_lt(),
                        "<=" => ord.is_le(),
                        ">" => ord.is_gt(),
                        _ => ord.is_ge(),
                    })
                }
            }
        }
    })
}

fn json_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| json_eq(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| json_eq(v, w))),
        _ => a == b,
    }
}

/// A compiled option map for one option variable (`reasoningLevel` or `maxOutputTokens`).
#[derive(Debug, Clone)]
pub struct OptionMap {
    pub source: String,
    expr: Expr,
}
impl OptionMap {
    pub fn compile(source: &str, variable: &str) -> Result<Self, OptMapError> {
        let src = source.trim();
        if src.is_empty() {
            return cel("expression must not be empty", 0);
        }
        let expr = Parser { t: tokenize(src)?, i: 0, var: variable }.parse()?;
        fn obj_result(e: &Expr) -> Result<(), OptMapError> {
            match e {
                Expr::Object(_) => Ok(()),
                Expr::Cond(_, a, b) => obj_result(a).and_then(|_| obj_result(b)),
                _ => cel("model option map must return a JSON object", e.offset_of()),
            }
        }
        obj_result(&expr)?;
        Ok(Self { source: src.into(), expr })
    }
    /// `input` must be a JSON string or number.
    pub fn evaluate(&self, input: &Value) -> Result<Map<String, Value>, OptMapError> {
        if !(input.is_string() || input.is_number()) {
            return cel("input value must be a string or number", 0);
        }
        match eval(&self.expr, input)? {
            Value::Object(m) => Ok(m),
            _ => cel("model option map must return a JSON object", 0),
        }
    }
}

/// Both maps of a model, compiled once.
#[derive(Debug, Clone)]
pub struct CompiledOptionMaps {
    reasoning: OptionMap,
    max_output: OptionMap,
}
impl CompiledOptionMaps {
    pub fn compile(reasoning_map: &str, max_output_map: &str) -> Result<Self, OptMapError> {
        Ok(Self {
            reasoning: OptionMap::compile(reasoning_map, "reasoningLevel")?,
            max_output: OptionMap::compile(max_output_map, "maxOutputTokens")?,
        })
    }
    /// Recompile keeping the max-output map but swapping the reasoning map (user editor override).
    pub fn with_reasoning_map(&self, reasoning_map: &str) -> Result<Self, OptMapError> {
        Self::compile(reasoning_map, &self.max_output.source)
    }
    /// Apply reasoning patch then max-output patch to `body`; overlapping written paths are an error.
    /// `reasoning_level: None` means the model has no level: the reasoning map is not evaluated at all,
    /// so no effort field reaches the body.
    pub fn apply(&self, body: &Value, reasoning_level: Option<&str>, max_output_tokens: u64) -> Result<Value, OptMapError> {
        let p1 = match reasoning_level {
            Some(l) => self.reasoning.evaluate(&Value::String(l.into()))?,
            None => Map::new(),
        };
        let p2 = self.max_output.evaluate(&Value::Number(Number::from(max_output_tokens)))?;
        apply_ordered_patches(body, &[("reasoningLevel", p1), ("maxOutputTokens", p2)])
    }
}

fn written_paths(patch: &Map<String, Value>, prefix: &[String], out: &mut Vec<Vec<String>>) {
    for (k, v) in patch {
        let mut p = prefix.to_vec();
        p.push(k.clone());
        match v {
            Value::Object(o) if !o.is_empty() => written_paths(o, &p, out),
            _ => out.push(p),
        }
    }
}
fn overlap(a: &[String], b: &[String]) -> bool {
    a.iter().zip(b).all(|(x, y)| x == y)
}
/// RFC-7386-style merge (null deletes, objects recurse, arrays replace) with per-option path ownership.
pub fn apply_ordered_patches(body: &Value, patches: &[(&str, Map<String, Value>)]) -> Result<Value, OptMapError> {
    let mut owned: Vec<(String, Vec<String>)> = vec![];
    let mut result = body.clone();
    for (name, patch) in patches {
        let mut paths = vec![];
        written_paths(patch, &[], &mut paths);
        for p in paths {
            if let Some((o, _)) = owned.iter().find(|(_, q)| overlap(q, &p)) {
                return Err(OptMapError::Map(format!(
                    "Model option maps write conflicting JSON path $.{}: {o} and {name}",
                    p.join(".")
                )));
            }
            owned.push((name.to_string(), p));
        }
        result = merge(&result, &Value::Object(patch.clone()));
    }
    Ok(result)
}
fn merge(target: &Value, patch: &Value) -> Value {
    let Value::Object(p) = patch else { return patch.clone() };
    let mut t = match target {
        Value::Object(o) => o.clone(),
        _ => Map::new(),
    };
    for (k, v) in p {
        if v.is_null() {
            t.shift_remove(k);
        } else if v.is_object() {
            let cur = t.get(k).cloned().unwrap_or(Value::Null);
            t.insert(k.clone(), merge(&cur, v));
        } else {
            t.insert(k.clone(), v.clone());
        }
    }
    Value::Object(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn ev(src: &str, v: Value) -> Result<Value, OptMapError> {
        let var = if v.is_number() { "maxOutputTokens" } else { "reasoningLevel" };
        OptionMap::compile(src, var)?.evaluate(&v).map(Value::Object)
    }
    #[test]
    fn conditional_and_nested() {
        let m = r#"reasoningLevel == "disabled" ? {"thinking":{"type":"disabled"}} : {"thinking":{"type":"adaptive"},"output_config":{"effort": reasoningLevel == "enabled" ? "high" : reasoningLevel}}"#;
        assert_eq!(ev(m, json!("disabled")).unwrap(), json!({"thinking":{"type":"disabled"}}));
        assert_eq!(ev(m, json!("enabled")).unwrap(), json!({"thinking":{"type":"adaptive"},"output_config":{"effort":"high"}}));
        assert_eq!(ev(m, json!("max")).unwrap()["output_config"]["effort"], "max");
    }
    #[test]
    fn numbers_and_single_quotes() {
        assert_eq!(ev("{'max_tokens': maxOutputTokens}", json!(32000)).unwrap(), json!({"max_tokens":32000}));
        assert_eq!(ev("{'a': maxOutputTokens / 2 + 1}", json!(10)).unwrap(), json!({"a":6}));
    }
    #[test]
    fn rejects_unsafe() {
        assert!(OptionMap::compile("reasoningLevel", "reasoningLevel").is_err()); // not an object
        assert!(OptionMap::compile("{'a': foo()}", "reasoningLevel").is_err());
        assert!(OptionMap::compile("{'a': x}", "reasoningLevel").is_err());
        assert!(OptionMap::compile("{'a':1,'a':2}", "reasoningLevel").is_err());
        assert!(OptionMap::compile("{'a': reasoningLevel.length}", "reasoningLevel").is_err());
        assert!(OptionMap::compile("  ", "reasoningLevel").is_err());
        assert!(ev("{'a': reasoningLevel + 1}", json!("x")).is_err());
    }
    #[test]
    fn merge_patch_semantics_and_conflicts() {
        let maps = CompiledOptionMaps::compile(r#"{"thinking":{"type":"enabled"},"enable_thinking":null}"#, "{'max_tokens': maxOutputTokens}").unwrap();
        let base = json!({"model":"m","enable_thinking":true,"thinking":{"budget_tokens":5}});
        let out = maps.apply(&base, Some("high"), 1000).unwrap();
        assert_eq!(out, json!({"model":"m","thinking":{"budget_tokens":5,"type":"enabled"},"max_tokens":1000}));
        let c = CompiledOptionMaps::compile(r#"{"max_tokens": 1}"#, "{'max_tokens': maxOutputTokens}").unwrap();
        assert!(c.apply(&base, Some("x"), 1).is_err());
    }
    #[test]
    fn no_level_writes_no_reasoning_field() {
        let maps = CompiledOptionMaps::compile(r#"{"thinking":{"type":"enabled"}}"#, "{'max_tokens': maxOutputTokens}").unwrap();
        let out = maps.apply(&json!({"model":"m"}), None, 1000).unwrap();
        assert_eq!(out, json!({"model":"m","max_tokens":1000}), "None must not evaluate the reasoning map at all");
    }
    #[test]
    fn arabic_string_literal() {
        assert_eq!(ev("{'t': reasoningLevel == 'عالي' ? 'ok' : 'no'}", json!("عالي")).unwrap(), json!({"t":"ok"}));
    }
}
