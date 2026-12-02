//! On-demand MCP tool loading: keep only a compact index in context; search by description and load schemas lazily.
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolEntry { pub server: String, pub name: String, pub description: String, pub schema: Value }

#[derive(Default)]
pub struct ToolIndex { tools: Vec<ToolEntry> }

fn tokens(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if c.is_uppercase() && prev_lower && !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
            cur.extend(c.to_lowercase());
            prev_lower = c.is_lowercase();
        } else {
            if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
            prev_lower = false;
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

impl ToolIndex {
    pub fn new(tools: Vec<ToolEntry>) -> Self { Self { tools } }
    pub fn len(&self) -> usize { self.tools.len() }
    pub fn is_empty(&self) -> bool { self.tools.is_empty() }
    /// Qualified name used by the model: `mcp__<server>__<tool>`.
    pub fn qualified(t: &ToolEntry) -> String { format!("mcp__{}__{}", t.server, t.name) }

    /// BM25 over name (x3 weight) + description + server. Returns best `limit` matches, best first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&ToolEntry> {
        let q = tokens(query);
        if q.is_empty() || self.tools.is_empty() { return vec![] }
        let docs: Vec<Vec<String>> = self.tools.iter().map(|t| {
            let mut d = tokens(&t.name);
            let n = d.clone();
            d.extend(n.clone());
            d.extend(n);
            d.extend(tokens(&t.description));
            d.extend(tokens(&t.server));
            d
        }).collect();
        let avg = docs.iter().map(|d| d.len()).sum::<usize>() as f64 / docs.len() as f64;
        let mut df: HashMap<&str, usize> = HashMap::new();
        for d in &docs { let mut seen: Vec<&str> = d.iter().map(|s| s.as_str()).collect(); seen.sort_unstable(); seen.dedup(); for w in seen { *df.entry(w).or_default() += 1 } }
        let n = docs.len() as f64;
        let mut scored: Vec<(f64, usize)> = docs.iter().enumerate().filter_map(|(i, d)| {
            let mut s = 0.0;
            for w in &q {
                let tf = d.iter().filter(|x| *x == w).count() as f64;
                if tf == 0.0 { continue }
                let dfw = *df.get(w.as_str()).unwrap_or(&0) as f64;
                let idf = ((n - dfw + 0.5) / (dfw + 0.5) + 1.0).ln();
                s += idf * tf * 2.2 / (tf + 1.2 * (0.25 + 0.75 * d.len() as f64 / avg));
            }
            (s > 0.0).then_some((s, i))
        }).collect();
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(a.1.cmp(&b.1)));
        scored.into_iter().take(limit).map(|(_, i)| &self.tools[i]).collect()
    }

    /// Compact listing (name + first sentence), no schemas: what stays in the prompt.
    pub fn compact_listing(&self, max_desc: usize) -> Vec<Value> {
        self.tools.iter().map(|t| {
            let first = t.description.split(['.', '\n']).next().unwrap_or("").trim();
            let d: String = first.chars().take(max_desc).collect();
            json!({"name": Self::qualified(t), "description": d})
        }).collect()
    }
    /// Load full definitions (with schema) only for the requested qualified names.
    pub fn load(&self, names: &[String]) -> Vec<Value> {
        self.tools.iter().filter(|t| names.contains(&Self::qualified(t)))
            .map(|t| json!({"name": Self::qualified(t), "description": t.description, "inputSchema": t.schema})).collect()
    }
    /// Rough token estimate (chars/4) for full vs compact, to report savings.
    pub fn token_estimate(&self, compact: bool) -> usize {
        self.tools.iter().map(|t| if compact { Self::qualified(t).len() + t.description.split('.').next().unwrap_or("").len().min(80) } else { Self::qualified(t).len() + t.description.len() + t.schema.to_string().len() }).sum::<usize>() / 4
    }
}
