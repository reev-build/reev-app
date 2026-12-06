//! ToolSearch + ListModels, ported from `tool-search.ts` (with `search/search.ts` inlined
//! function-for-function) and `list-models.ts`.

use crate::contract;
use crate::messaging::{budget_tokens, parse_input};
use crate::ports::{format_model_catalog_id, ModelCatalogPort, ToolSearchCandidate, ToolSearchCatalog};
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

const TOOL_SEARCH_DEFAULT_RESULTS: usize = 5;

// ---------------------------------------------------------------------------
// ToolSearch
// ---------------------------------------------------------------------------

pub struct ToolSearch {
    pub catalog: Arc<dyn ToolSearchCatalog>,
    /// Whether this session has already been told that the catalog is fixed. The catalog is built
    /// once per session and never grows, so a model that keeps searching is asking the same
    /// question of the same set: it is told that once, on the first search, and never again.
    announced: std::sync::atomic::AtomicBool,
}

impl ToolSearch {
    pub fn new(catalog: Arc<dyn ToolSearchCatalog>) -> Self {
        Self { catalog, announced: std::sync::atomic::AtomicBool::new(false) }
    }

    /// The one line that makes a repeated search self-terminating, on the first search only.
    /// It is not a refusal: the answer is unchanged and a second search still returns it.
    fn announce_once(&self) -> Option<&'static str> {
        let first = !self.announced.swap(true, std::sync::atomic::Ordering::Relaxed);
        first.then_some(
            "\n\nThe tool catalog is fixed for this session: further searches look at the same set of tools, \
             so repeating a search returns the same answer.",
        )
    }
}

impl Tool for ToolSearch {
    fn name(&self) -> &str {
        "ToolSearch"
    }
    fn description(&self) -> String {
        contract::get("ToolSearch").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("ToolSearch").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("ToolSearch").unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("ToolSearch").unwrap();
        parse_input(c, &input)?;
        if !self.catalog.enabled() {
            return Err(ToolError::Failed("ToolSearch is not enabled for this request.".into()));
        }
        let catalog = self.catalog.catalog();
        let query = input["query"].as_str().unwrap_or_default();
        let max_results = input.get("max_results").and_then(Value::as_u64).map(|n| n as usize);
        let matches = search_tools(query, &catalog, max_results.unwrap_or(TOOL_SEARCH_DEFAULT_RESULTS));
        let total_deferred = catalog.iter().filter(|t| t.deferred).count();
        let output = json!({"query": query, "matches": matches, "total_deferred_tools": total_deferred});
        // The reference's model content is a list of {type:"tool_reference", toolName} blocks the
        // adapter expands into <functions> definitions; meta carries that structure, the text is
        // the readable form. A discovery that found nothing is a FAILURE the model has to see: an
        // empty list reads as "there is no such tool", which is wrong for a deferred one the query
        // merely missed. Name the query and say how to ask again.
        let announce = self.announce_once().unwrap_or("");
        if matches.is_empty() {
            return Err(ToolError::Failed(format!(
                "No matching deferred tools found for query {query:?} (0 of {total_deferred} deferred tools). \
                 Ask for an exact name with \"select:<tool>\", or search by what the tool does.{announce}"
            )));
        }
        // Local mode has no provider-side `tool_reference` expansion: the discovery result is the
        // only place the model can read the parameters of a tool it was never sent, so a `select:`
        // answer carries the target's canonical input schema (the adapter accepts that shape
        // unchanged). A free-text search stays names and descriptions.
        let mut text = matches.join("\n");
        if query.trim().to_ascii_lowercase().starts_with("select:") {
            for name in &matches {
                if let Some(schema) = self.catalog.schema(name) {
                    text.push_str(&format!("\n\n{name} input schema:\n{}", serde_json::to_string(&schema).unwrap_or_default()));
                }
            }
        }
        if !announce.is_empty() {
            text.push_str(announce);
        }
        Ok(ToolOutput::ok(text).with_meta(output))
    }
}

/// TS `toModelVisibleMcpNamePart` (`core/src/mcp/name.ts`).
fn to_model_visible_mcp_name_part(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut last_underscore = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            last_underscore = false;
        } else if !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    if out.is_empty() {
        "unknown".to_string()
    } else {
        out
    }
}

struct Tokenized {
    coarse: Vec<String>,
    parts: Vec<String>,
    full: String,
    mcp: bool,
}

/// TS `tokenize`.
fn tokenize(tool: &ToolSearchCandidate) -> Tokenized {
    let name = &tool.name;
    let mcp_parts: Option<(String, String)> = match &tool.mcp {
        Some((server, tool_name)) => Some((server.clone(), tool_name.clone())),
        None => parse_mcp_name(name),
    };
    match mcp_parts {
        Some((a, b)) => {
            let coarse: Vec<String> = vec![a.to_lowercase(), b.to_lowercase()];
            let parts: Vec<String> = coarse
                .iter()
                .flat_map(|s| s.split(|c: char| c.is_whitespace() || c == '_' || c == '.').map(str::to_string).collect::<Vec<_>>())
                .filter(|s| !s.is_empty())
                .collect();
            Tokenized { full: parts.join(" "), coarse, parts, mcp: true }
        }
        None => {
            // camelCase -> space separated, then underscores -> spaces, lowercase, split.
            let mut spaced = String::with_capacity(name.len() + 8);
            let mut prev_lower_or_digit = false;
            for ch in name.chars() {
                if ch.is_ascii_uppercase() && prev_lower_or_digit {
                    spaced.push(' ');
                }
                prev_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
                spaced.push(ch);
            }
            let lowered = spaced.replace('_', " ").to_lowercase();
            let parts: Vec<String> = lowered.split_whitespace().map(str::to_string).filter(|s| !s.is_empty()).collect();
            Tokenized { full: parts.join(" "), coarse: vec![name.to_lowercase()], parts, mcp: false }
        }
    }
}

fn parse_mcp_name(name: &str) -> Option<(String, String)> {
    // /^mcp__(.+?)__(.+)$/
    let rest = name.strip_prefix("mcp__")?;
    let idx = rest.find("__")?;
    let (server, tool) = rest.split_at(idx);
    let tool = &tool[2..];
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some((server.to_string(), tool.to_string()))
}

fn resolve_name<'a>(name: &str, catalog: &'a [ToolSearchCandidate], deferred_only: bool) -> Option<&'a ToolSearchCandidate> {
    catalog.iter().find(|t| (!deferred_only || t.deferred) && (t.name == name || t.aliases.iter().any(|a| a == name)))
}

fn word_boundary_pattern(term: &str) -> Option<regex::Regex> {
    // \b<escaped term>\b, as the reference builds it.
    regex::Regex::new(&format!(r"\b{}\b", regex::escape(term))).ok()
}

/// TS `searchTools`, same scoring weights and the same selection order.
pub fn search_tools(query: &str, catalog: &[ToolSearchCandidate], max_results: usize) -> Vec<String> {
    let deferred: Vec<&ToolSearchCandidate> = catalog.iter().filter(|t| t.deferred).collect();

    // select:Name1,Name2 — direct fetch by name/alias, then MCP tool-name fallback.
    if query.len() >= 7 && query[..7].eq_ignore_ascii_case("select:") {
        let rest = &query[7..];
        let mut seen: Vec<String> = Vec::new();
        for value in rest.split(',') {
            let name = value.trim();
            if let Some(exact) = resolve_name(name, catalog, true).or_else(|| resolve_name(name, catalog, false)) {
                if !seen.contains(&exact.name) {
                    seen.push(exact.name.clone());
                }
                continue;
            }
            for tool in catalog.iter().filter(|t| t.mcp.is_some()) {
                let (_, tool_name) = tool.mcp.as_ref().unwrap();
                if (tool_name == name || to_model_visible_mcp_name_part(tool_name) == name)
                    && !seen.contains(&tool.name) {
                        seen.push(tool.name.clone());
                    }
            }
        }
        return seen;
    }

    let text = query.trim().to_lowercase();
    // exact name match (deferred first, then the whole catalog)
    if let Some(exact) = deferred
        .iter()
        .find(|t| t.name.to_lowercase() == text)
        .copied()
        .or_else(|| catalog.iter().find(|t| t.name.to_lowercase() == text))
    {
        return vec![exact.name.clone()];
    }
    // mcp__ prefix narrowing
    if text.starts_with("mcp__") && text.len() > 5 {
        let names: Vec<String> = deferred
            .iter()
            .filter(|t| t.name.to_lowercase().starts_with(&text))
            .take(max_results)
            .map(|t| t.name.clone())
            .collect();
        if !names.is_empty() {
            return names;
        }
    }

    let terms: Vec<&str> = text.split_whitespace().collect();
    let required: Vec<&str> = terms.iter().filter(|t| t.starts_with('+') && t.len() > 1).map(|t| &t[1..]).collect();
    let keywords: Vec<&str> = if required.is_empty() {
        terms.clone()
    } else {
        required
            .iter()
            .cloned()
            .chain(terms.iter().filter(|t| !(t.starts_with('+') && t.len() > 1)).cloned())
            .collect()
    };
    let patterns: Vec<(&str, Option<regex::Regex>)> = keywords.iter().map(|t| (*t, word_boundary_pattern(t))).collect();

    let mut scored: Vec<(String, i64)> = deferred
        .iter()
        .map(|tool| {
            let name = tokenize(tool);
            let description = tool.description.as_deref().unwrap_or("").to_lowercase();
            let hint = tool.search_hint.as_deref().unwrap_or("").to_lowercase();
            let required_ok = required.iter().all(|term| {
                name.parts.iter().any(|p| p.contains(term))
                    || name.coarse.iter().any(|p| p.contains(term))
                    || patterns
                        .iter()
                        .find(|(t, _)| t == term)
                        .and_then(|(_, re)| re.as_ref())
                        .map(|re| re.is_match(&description) || re.is_match(&hint))
                        .unwrap_or(false)
            });
            if !required_ok {
                return (tool.name.clone(), 0);
            }
            let mut score: i64 = 0;
            for (term, re) in &patterns {
                let mcp_boost = |base: i64| if name.mcp { base + 2 } else { base };
                if name.parts.iter().any(|p| p == term) {
                    score += mcp_boost(10);
                } else if name.parts.iter().any(|p| p.contains(term)) {
                    score += mcp_boost(5);
                }
                if name.coarse.iter().any(|p| p == term) {
                    score += mcp_boost(10);
                } else if name.coarse.iter().any(|p| p.contains(term)) {
                    score += mcp_boost(3);
                }
                if name.full.contains(term) && score == 0 {
                    score += 3;
                }
                if !hint.is_empty() && re.as_ref().map(|r| r.is_match(&hint)).unwrap_or(false) {
                    score += 4;
                }
                if re.as_ref().map(|r| r.is_match(&description)).unwrap_or(false) {
                    score += 2;
                }
            }
            (tool.name.clone(), score)
        })
        .filter(|(_, score)| *score > 0)
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1));
    let hits: Vec<String> = scored.into_iter().take(max_results).map(|(name, _)| name).collect();
    if hits.is_empty() && !terms.iter().any(|t| t.starts_with('+')) {
        // Reference scoring found nothing: fall back to BM25 over name + description + hint.
        return crate::search_fallback::bm25_fallback(&text, catalog, max_results);
    }
    hits
}

// ---------------------------------------------------------------------------
// ListModels
// ---------------------------------------------------------------------------

pub struct ListModels {
    pub port: Arc<dyn ModelCatalogPort>,
}

impl Tool for ListModels {
    fn name(&self) -> &str {
        "ListModels"
    }
    fn description(&self) -> String {
        contract::get("ListModels").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("ListModels").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("ListModels").unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("ListModels").unwrap();
        parse_input(c, &input)?;
        // The reference returns a business failure (never a silent empty list) when the host did
        // not provide a catalog; registration-with-port makes that unreachable here, so the port
        // itself is the capability boundary.
        let entries = self.port.list_models();
        let current = entries.iter().find(|e| e.current);
        let mut models = Vec::with_capacity(entries.len());
        for entry in &entries {
            let mut m = json!({
                "id": format_model_catalog_id(entry),
                "providerId": entry.provider_id,
                "modelId": entry.model_id,
                // no levels -> empty array, never absent: the reader learns "no `$` suffix" from it
                "reasoningLevels": entry.reasoning_levels,
            });
            if let Some(l) = &entry.provider_label {
                m["providerLabel"] = json!(l);
            }
            if let Some(l) = &entry.default_reasoning_level {
                m["defaultReasoningLevel"] = json!(l);
            }
            if let Some(w) = entry.context_window {
                m["contextWindow"] = json!(w);
            }
            if let Some(r) = &entry.disabled_reason {
                m["disabledReason"] = json!(r);
            }
            models.push(m);
        }
        let mut output = json!({"models": models});
        // absent (not empty string) when nothing is marked current
        if let Some(cur) = current {
            output["current"] = json!(format_model_catalog_id(cur));
        }
        Ok(ToolOutput::ok(format_list_models_model_content(&output)).with_meta(output))
    }
}

/// TS `formatListModelsModelContent`: one line per model, `<models count="N">` wrapper.
fn format_list_models_model_content(output: &Value) -> String {
    let Some(models) = output.get("models").and_then(Value::as_array) else {
        return "ListModels returned an invalid result.".to_string();
    };
    let current = output.get("current").and_then(Value::as_str);
    if models.is_empty() {
        return [
            r#"<models count="0">"#,
            "No models are configured on this host. Omit `subagent_model`: the workflow's subagents run on the session model.",
            "</models>",
        ]
        .join("\n");
    }
    let mut lines = Vec::with_capacity(models.len());
    for model in models {
        let id = model["id"].as_str().unwrap_or_default();
        let mut line = id.to_string();
        if let Some(label) = model.get("providerLabel").and_then(Value::as_str) {
            line.push_str(" — ");
            line.push_str(label);
        }
        let levels: Vec<&str> = model
            .get("reasoningLevels")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        if !levels.is_empty() {
            let fallback = model
                .get("defaultReasoningLevel")
                .and_then(Value::as_str)
                .map(|d| format!(" (default {d})"))
                .unwrap_or_default();
            line.push_str(&format!("; levels: {}{}", levels.join(","), fallback));
        }
        // [current] / [disabled] go last: they are the two exclusion marks the model scans for.
        if Some(id) == current {
            line.push_str(" [current]");
        }
        if let Some(reason) = model.get("disabledReason").and_then(Value::as_str) {
            line.push_str(&format!(" [disabled: {reason}]"));
        }
        lines.push(line);
    }
    [format!(r#"<models count="{}">"#, models.len())]
        .into_iter()
        .chain(lines)
        .chain(["</models>".to_string()])
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perm::{DenyAsker, Permissions};
    use crate::ports::fakes::*;
    use crate::ports::ModelCatalogEntry;
    use serde_json::json;

    fn tctx() -> ToolCtx {
        ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(DenyAsker))
    }

    fn cand(name: &str, deferred: bool) -> ToolSearchCandidate {
        ToolSearchCandidate { name: name.into(), description: None, search_hint: None, deferred, aliases: vec![], mcp: None }
    }

    #[test]
    fn search_tools_port() {
        let catalog = vec![
            ToolSearchCandidate {
                description: Some("send messages to agent teammates".into()),
                search_hint: Some("send messages to agent teammates".into()),
                ..cand("SendMessage", true)
            },
            cand("TodoWrite", true),
            cand("Read", false),
            ToolSearchCandidate { mcp: Some(("github".into(), "create_issue".into())), ..cand("mcp__github__create_issue", true) },
            ToolSearchCandidate { mcp: Some(("github".into(), "list_repos".into())), ..cand("mcp__github__list_repos", true) },
        ];
        // direct selection, deferred preferred, dedup, unknown skipped with mcp fallback
        assert_eq!(search_tools("select:SendMessage,Read", &catalog, 5), vec!["SendMessage", "Read"]);
        assert_eq!(search_tools("select:TodoWrite,TodoWrite,nope", &catalog, 5), vec!["TodoWrite"]);
        assert_eq!(search_tools("select:create_issue", &catalog, 5), vec!["mcp__github__create_issue"]);
        // exact name (case-insensitive), resident allowed
        assert_eq!(search_tools("read", &catalog, 5), vec!["Read"]);
        assert_eq!(search_tools("sendmessage", &catalog, 5), vec!["SendMessage"]);
        // mcp prefix narrowing
        assert_eq!(search_tools("mcp__github", &catalog, 5), vec!["mcp__github__create_issue", "mcp__github__list_repos"]);
        assert_eq!(search_tools("mcp__github__list", &catalog, 5), vec!["mcp__github__list_repos"]);
        // camelCase keyword tokenization + scoring
        assert_eq!(search_tools("todo", &catalog, 5), vec!["TodoWrite"]);
        let r = search_tools("message teammate", &catalog, 5);
        assert!(r.contains(&"SendMessage".to_string()), "{r:?}");
        // +required term filters: both github tools carry "github" in the name, create_issue
        // ranks first on the extra "issue" hits (reference scoring: 40 vs 24)
        let r = search_tools("+github issue", &catalog, 5);
        assert_eq!(r, vec!["mcp__github__create_issue", "mcp__github__list_repos"]);
        // no match -> empty
        assert!(search_tools("zzzqqq", &catalog, 5).is_empty());
    }

    #[test]
    fn tool_search_tool_gate_and_output() {
        let cat = Arc::new(FakeSearch { enabled: false, tools: vec![] });
        let t = ToolSearch::new(cat);
        let ctx = tctx();
        let e = t.call(&ctx, json!({"query": "x"})).unwrap_err();
        assert_eq!(e.to_string(), "ToolSearch is not enabled for this request.");

        let cat = Arc::new(FakeSearch { enabled: true, tools: vec![ToolSearchCandidate { description: Some("send messages to agent teammates".into()), search_hint: None, ..cand("SendMessage", true) }] });
        let t = ToolSearch::new(cat);
        let out = t.call(&ctx, json!({"query": "select:SendMessage"})).unwrap();
        // The first search of a session now also carries the one line that says the catalog is
        // fixed (the_frozen_catalog_is_announced_once pins that), so the answer is a prefix of
        // the text rather than the whole of it.
        assert!(out.text.starts_with("SendMessage"), "{}", out.text);
        assert!(out.text.contains("fixed for this session"), "{}", out.text);
        assert_eq!(out.meta["total_deferred_tools"], json!(1));
        assert_eq!(out.meta["matches"], json!(["SendMessage"]));
        let out = t.call(&ctx, json!({"query": "zzzqqq"})).unwrap_err();
        assert!(out.to_string().contains("zzzqqq"), "a failed discovery names the query: {out}");
        assert!(out.to_string().contains("0 of 1 deferred tools"), "{out}");
    }

    #[test]
    fn the_frozen_catalog_is_announced_once() {
        let cat = Arc::new(FakeSearch { enabled: true, tools: vec![ToolSearchCandidate { description: Some("send messages to agent teammates".into()), search_hint: None, ..cand("SendMessage", true) }] });
        let t = ToolSearch::new(cat);
        let ctx = tctx();
        let first = t.call(&ctx, json!({"query": "select:SendMessage"})).unwrap();
        assert!(first.text.contains("fixed for this session"), "the first search says the set is fixed: {}", first.text);
        let second = t.call(&ctx, json!({"query": "select:SendMessage"})).unwrap();
        assert!(!second.text.contains("fixed for this session"), "and it is not said twice: {}", second.text);
        // The answer itself is unchanged: this is an exhaustion signal, not a refusal.
        assert!(second.text.starts_with("SendMessage"), "{}", second.text);
    }

    #[test]
    fn list_models_format() {
        let port = Arc::new(FakeCatalog(vec![
            ModelCatalogEntry {
                provider_id: "zai".into(),
                model_id: "glm-5".into(),
                provider_label: Some("Z.AI".into()),
                reasoning_levels: vec!["low".into(), "high".into()],
                default_reasoning_level: Some("high".into()),
                context_window: Some(200_000),
                disabled_reason: None,
                current: true,
            },
            ModelCatalogEntry {
                provider_id: "openai".into(),
                model_id: "gpt-x".into(),
                provider_label: None,
                reasoning_levels: vec![],
                default_reasoning_level: None,
                context_window: None,
                disabled_reason: Some("no API key".into()),
                current: false,
            },
        ]));
        let t = ListModels { port };
        let ctx = tctx();
        let out = t.call(&ctx, json!({})).unwrap();
        assert_eq!(
            out.text,
            "<models count=\"2\">\nzai/glm-5 — Z.AI; levels: low,high (default high) [current]\nopenai/gpt-x [disabled: no API key]\n</models>"
        );
        assert_eq!(out.meta["current"], "zai/glm-5");
        assert_eq!(out.meta["models"][1]["reasoningLevels"], json!([]));

        // empty catalog wording (never a bare empty container)
        let t = ListModels { port: Arc::new(FakeCatalog(vec![])) };
        let out = t.call(&ctx, json!({})).unwrap();
        assert_eq!(
            out.text,
            "<models count=\"0\">\nNo models are configured on this host. Omit `subagent_model`: the workflow's subagents run on the session model.\n</models>"
        );
        assert!(out.meta.get("current").is_none());
    }
}
