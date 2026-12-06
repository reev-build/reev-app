//! BM25 fallback for ToolSearch. The reference keyword scorer (`catalog::search_tools`) matches whole
//! words only; when it finds nothing, rank deferred tools with `reev_extensions::tool_search::ToolIndex`
//! (camelCase-aware tokens, name weighted x3, description + hint + server) so a query like
//! "pull request comments" still finds `mcp__github__list_pull_request_reviews`.

use crate::ports::ToolSearchCandidate;
use reev_extensions::tool_search::{ToolEntry, ToolIndex};
use serde_json::Value;
use std::collections::HashMap;

/// Best deferred tool names for `query`, best first. Empty when nothing matches. `limit` of `None`
/// means every match, so the caller can count them before cutting.
pub fn bm25_fallback(query: &str, catalog: &[ToolSearchCandidate], limit: Option<usize>) -> Vec<String> {
    let mut entries = Vec::new();
    let mut back: HashMap<String, String> = HashMap::new();
    for t in catalog.iter().filter(|t| t.deferred) {
        let (server, name) = match &t.mcp {
            Some((s, n)) => (s.clone(), n.clone()),
            None => ("builtin".to_string(), t.name.clone()),
        };
        let mut description = t.description.clone().unwrap_or_default();
        if let Some(h) = &t.search_hint { description.push(' '); description.push_str(h); }
        for a in &t.aliases { description.push(' '); description.push_str(a); }
        let entry = ToolEntry { server, name, description, schema: Value::Null };
        back.insert(ToolIndex::qualified(&entry), t.name.clone());
        entries.push(entry);
    }
    let cap = limit.unwrap_or(entries.len());
    let index = ToolIndex::new(entries);
    index.search(query, cap).into_iter().filter_map(|e| back.get(&ToolIndex::qualified(e)).cloned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, desc: &str, mcp: Option<(&str, &str)>, deferred: bool) -> ToolSearchCandidate {
        ToolSearchCandidate { name: name.into(), description: Some(desc.into()), search_hint: None, deferred, aliases: vec![], mcp: mcp.map(|(a, b)| (a.into(), b.into())) }
    }

    #[test]
    fn finds_by_description_and_skips_resident() {
        let cat = vec![
            c("mcp__github__list_reviews", "List code review comments on a pull request", Some(("github", "list_reviews")), true),
            c("mcp__slack__post", "Post a message to a channel", Some(("slack", "post")), true),
            c("Read", "Read a file from the filesystem", None, false),
        ];
        assert_eq!(bm25_fallback("pull request comments", &cat, Some(5)), ["mcp__github__list_reviews"]);
        assert!(bm25_fallback("filesystem", &cat, Some(5)).is_empty()); // resident tools are not searched
        assert!(bm25_fallback("zzzz", &cat, Some(5)).is_empty());
        assert!(bm25_fallback("", &cat, Some(5)).is_empty());
    }

    #[test]
    fn maps_back_builtin_and_sanitised_mcp_names() {
        let cat = vec![
            c("NotebookEdit", "Edit a Jupyter notebook cell", None, true),
            c("mcp__my_server__do_thing", "Does the frobnicate thing", Some(("my server", "do thing")), true),
        ];
        assert_eq!(bm25_fallback("jupyter notebook", &cat, Some(3)), ["NotebookEdit"]);
        assert_eq!(bm25_fallback("frobnicate", &cat, Some(3)), ["mcp__my_server__do_thing"]);
    }

    #[test]
    fn respects_limit() {
        let cat: Vec<_> = (0..6).map(|i| c(&format!("T{i}"), "shared words here", None, true)).collect();
        assert_eq!(bm25_fallback("shared", &cat, Some(2)).len(), 2);
    }

    #[test]
    fn search_tools_falls_back_only_when_reference_scoring_is_empty() {
        let cat = vec![c("mcp__github__list_reviews", "List code review comments on a pull request", Some(("github", "list_reviews")), true)];
        // "comment" is not a whole word in the description, reference scoring misses, BM25 tokens do not match either: stays empty
        assert!(crate::catalog::search_tools("+zzz comments", &cat, Some(5)).names.is_empty());
        // whole-word hit still uses the reference path
        assert_eq!(crate::catalog::search_tools("review", &cat, Some(5)).names, ["mcp__github__list_reviews"]);
        // reference path finds nothing for the sub-word query, fallback does not either (no token overlap) -> empty, no panic
        assert!(crate::catalog::search_tools("qqq", &cat, Some(5)).names.is_empty());
    }
}
