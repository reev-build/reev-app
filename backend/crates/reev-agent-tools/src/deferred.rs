//! Deferred tool loading (ToolSearch phase 2), ported from `tool/search/exposure.ts`,
//! `tool/deferred-call.ts` and `tool/handlers/deferred-tool-call.ts`: which tools are deferred,
//! the ToolSearch catalog/exposure decision, the added/removed announcements, and the
//! DeferredToolCall resolution boundary.
//!
//! The session-history side of the reference (`collectToolSearchHistory` /
//! `projectToolReferences` over `RuntimeMessageEntry`, and the persisted hydration schemas) is
//! runtime-lane: it owns message entries. This module takes the facts that side computes
//! (discovered sets, prior announcement deltas) as plain inputs, so nothing here reaches into
//! session history.

use crate::ports::ToolSearchCandidate;
use serde_json::Value;

pub const TOOL_SEARCH_NAME: &str = "ToolSearch";
pub const DEFERRED_TOOL_CALL_NAME: &str = "DeferredToolCall";

/// Verbatim notice prefixes (exposure.ts). The tool names are substituted at build time.
pub fn added_tools_notice() -> String {
    format!("The following deferred tools are now available via {TOOL_SEARCH_NAME}. Their schemas are NOT loaded — calling them directly will fail with InputValidationError. Use {TOOL_SEARCH_NAME} with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:")
}
pub fn local_added_tools_notice() -> String {
    format!("The following deferred tools are available via {TOOL_SEARCH_NAME}. Use query \"select:<name>[,<name>...]\" to load their complete schemas, then call them through {DEFERRED_TOOL_CALL_NAME} with {{name, input}}. Call resident tools directly:")
}
pub const AMBIENT_CONTEXT_NOTICE: &str =
    "This is ambient context — do not narrate it to the user unless they ask or it is directly relevant to their request.";
const MAX_REMOVED_NAME_LINES: usize = 30;

/// TS `ToolSearchMode` (the `auto` value is a request input; resolution maps it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSearchMode {
    Auto,
    Native,
    Local,
    Off,
}

/// TS `ResolvedToolSearchMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedMode {
    Native,
    Local,
    Off,
}

/// Model capabilities the mode decision reads (TS `Model.requestCapabilities.toolSearch` and
/// `Model.properties.supportsToolCall`). Passed as data so this crate stays model-agnostic.
#[derive(Debug, Clone, Copy, Default)]
pub struct ToolSearchCapability {
    pub protocol_supported: bool,
    pub default_enabled: bool,
    pub supports_tool_call: bool,
}

/// `resolveToolSearchMode`: exact error wordings included (the CLI surfaces them).
pub fn resolve_tool_search_mode(
    caps: ToolSearchCapability,
    mode: ToolSearchMode,
) -> Result<ResolvedMode, String> {
    if mode == ToolSearchMode::Off {
        return Ok(ResolvedMode::Off);
    }
    if mode == ToolSearchMode::Native {
        if !caps.protocol_supported {
            return Err("--toolsearch-mode native requires an Anthropic Messages provider.".to_string());
        }
        return Ok(ResolvedMode::Native);
    }
    if mode == ToolSearchMode::Auto && caps.protocol_supported && caps.default_enabled {
        return Ok(ResolvedMode::Native);
    }
    if caps.supports_tool_call {
        return Ok(ResolvedMode::Local);
    }
    if mode == ToolSearchMode::Local {
        return Err("--toolsearch-mode local requires a provider that supports tool calls.".to_string());
    }
    Ok(ResolvedMode::Off)
}

/// One tool's deferral facts (TS: the `ModelToolContract` plus its registry-entry metadata).
#[derive(Debug, Clone, Default)]
pub struct ExposureRow {
    pub name: String,
    pub description: Option<String>,
    pub aliases: Vec<String>,
    pub search_hint: Option<String>,
    /// Registry metadata `providerNative` (provider-side tool; never deferred).
    pub provider_native: bool,
    /// Registry metadata `alwaysLoad`.
    pub always_load: bool,
    /// Registry metadata `shouldDefer` (contract meta flag in this crate).
    pub should_defer: bool,
    /// Registry metadata `mcpPresentation` as `(serverName, toolName)`.
    pub mcp_presentation: Option<(String, String)>,
}

/// `isDeferredTool`.
pub fn is_deferred_tool(row: &ExposureRow) -> bool {
    row.name != TOOL_SEARCH_NAME
        && row.name != DEFERRED_TOOL_CALL_NAME
        && !row.provider_native
        && !row.always_load
        && (row.should_defer || row.mcp_presentation.is_some())
}

/// Why the exposure came out disabled (TS `reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisabledReason {
    ProviderDisabled,
    NoDeferredTools,
    ToolUnavailable,
}

/// `resolveToolSearchCatalog`: the catalog, the deferred name set, whether the controls are on,
/// and the resolved mode + disabled reason.
#[derive(Debug, Clone)]
pub struct CatalogResolution {
    pub catalog: Vec<ToolSearchCandidate>,
    pub deferred: Vec<String>,
    pub enabled: bool,
    pub mode: ResolvedMode,
    pub reason: Result<ResolvedMode, DisabledReason>,
}

pub fn resolve_tool_search_catalog(
    caps: ToolSearchCapability,
    mode: ToolSearchMode,
    rows: &[ExposureRow],
    pre_compact_discovered: &std::collections::HashSet<String>,
) -> CatalogResolution {
    let requested = match resolve_tool_search_mode(caps, mode) {
        Ok(m) => m,
        Err(_) => ResolvedMode::Off,
    };
    let mut has_configured_deferred = false;
    let catalog: Vec<ToolSearchCandidate> = rows
        .iter()
        .filter(|row| requested == ResolvedMode::Local || row.name != DEFERRED_TOOL_CALL_NAME)
        .map(|row| {
            let configured = is_deferred_tool(row);
            has_configured_deferred |= configured;
            ToolSearchCandidate {
                name: row.name.clone(),
                description: row.description.clone(),
                search_hint: row.search_hint.clone(),
                aliases: row.aliases.clone(),
                mcp: row.mcp_presentation.clone(),
                deferred: configured
                    && !(requested == ResolvedMode::Local && pre_compact_discovered.contains(&row.name)),
            }
        })
        .collect();
    let deferred: Vec<String> = catalog.iter().filter(|t| t.deferred).map(|t| t.name.clone()).collect();
    let controls_available = catalog.iter().any(|t| t.name == TOOL_SEARCH_NAME)
        && (requested != ResolvedMode::Local || catalog.iter().any(|t| t.name == DEFERRED_TOOL_CALL_NAME));
    // 全部提升后仍需要控制入口处理后续目录变化，不能用剩余 deferred 数量关闭 Local。(reference comment:
    // the controls stay on even with zero deferred left, to handle later catalog changes)
    let enabled = requested != ResolvedMode::Off && has_configured_deferred && controls_available;
    let resolved_mode = if enabled { requested } else { ResolvedMode::Off };
    let reason = if enabled {
        Ok(resolved_mode)
    } else if requested == ResolvedMode::Off {
        Err(DisabledReason::ProviderDisabled)
    } else if !has_configured_deferred {
        Err(DisabledReason::NoDeferredTools)
    } else {
        Err(DisabledReason::ToolUnavailable)
    };
    CatalogResolution { catalog, deferred, enabled, mode: resolved_mode, reason }
}

/// One prior announcement's facts (TS `ToolSearchAnnouncementSchema` metadata).
#[derive(Debug, Clone, Default)]
pub struct AnnouncementDelta {
    pub added_names: Vec<String>,
    pub removed_names: Vec<String>,
    pub readded_names: Vec<String>,
}

/// The built announcement (TS `buildToolSearchAnnouncement`'s attachment content + metadata).
#[derive(Debug, Clone)]
pub struct Announcement {
    pub content: String,
    pub delta: AnnouncementDelta,
}

/// `buildToolSearchAnnouncement`. `available` is the current scope's full tool-name set
/// (deferred or not); `prior` is every previous announcement delta in history order.
pub fn build_tool_search_announcement(
    caps: ToolSearchCapability,
    mode: ToolSearchMode,
    rows: &[ExposureRow],
    pre_compact_discovered: &std::collections::HashSet<String>,
    available: &std::collections::HashSet<String>,
    prior: &[AnnouncementDelta],
) -> Option<Announcement> {
    if matches!(resolve_tool_search_mode(caps, mode), Ok(ResolvedMode::Off) | Err(_)) && mode == ToolSearchMode::Off {
        return None;
    }
    let mut announced = std::collections::HashSet::new();
    let mut listed = std::collections::HashSet::new();
    for delta in prior {
        let readded: std::collections::HashSet<&String> = delta.readded_names.iter().collect();
        for name in &delta.added_names {
            announced.insert(name.clone());
            if !readded.contains(name) {
                listed.insert(name.clone());
            }
        }
        for name in &delta.removed_names {
            announced.remove(name);
        }
    }
    let res = resolve_tool_search_catalog(caps, mode, rows, pre_compact_discovered);
    if !res.enabled {
        return None;
    }
    let mut names = res.deferred.clone();
    names.sort();
    let added_names: Vec<String> =
        names.iter().filter(|n| !announced.contains(*n) || !listed.contains(*n)).cloned().collect();
    let readded_names: Vec<String> =
        names.iter().filter(|n| !announced.contains(*n) && listed.contains(*n)).cloned().collect();
    // deferred 转 alwaysLoad 后工具仍然可用，删除必须对照完整的当前作用域目录。(reference: a tool
    // that flipped to alwaysLoad is still available; removals compare the full current scope)
    let mut removed_names: Vec<String> = announced.iter().filter(|n| !available.contains(*n)).cloned().collect();
    removed_names.sort();
    if added_names.is_empty() && removed_names.is_empty() {
        return None;
    }
    let readded: std::collections::HashSet<&String> = readded_names.iter().collect();
    let listed_names: Vec<&String> = added_names.iter().filter(|n| !readded.contains(n)).collect();
    let mut paragraphs: Vec<String> = vec![];
    if !listed_names.is_empty() {
        let notice = if res.mode == ResolvedMode::Local { local_added_tools_notice() } else { added_tools_notice() };
        let body = listed_names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
        paragraphs.push(format!("{notice}\n{body}"));
    }
    // 目录变化只证明当前可用性，不能据此推断 MCP 连接状态或其他变化原因。
    if !readded_names.is_empty() {
        let plural = if readded_names.len() == 1 { " is" } else { "s are" };
        paragraphs.push(format!(
            "{} deferred tool{plural} available again (names announced earlier in this conversation): {}. Load via {TOOL_SEARCH_NAME} as before.",
            readded_names.len(),
            summarize_tool_names(&readded_names),
        ));
    }
    if !removed_names.is_empty() {
        paragraphs.push(if removed_names.len() > MAX_REMOVED_NAME_LINES {
            format!(
                "{} deferred tools are no longer available: {}. Do not search for them — {TOOL_SEARCH_NAME} will return no match.",
                removed_names.len(),
                summarize_tool_names(&removed_names),
            )
        } else {
            format!(
                "The following deferred tools are no longer available. Do not search for them — {TOOL_SEARCH_NAME} will return no match:\n{}",
                removed_names.join("\n"),
            )
        });
        paragraphs.push(AMBIENT_CONTEXT_NOTICE.to_string());
    }
    Some(Announcement {
        content: paragraphs.join("\n\n"),
        delta: AnnouncementDelta { added_names, removed_names, readded_names },
    })
}

/// `summarizeToolNames`: group MCP tools by server (`mcp__server__*`), count, sort, join.
/// The sort mirrors JS `localeCompare`'s base-letter ordering (case-insensitive on ASCII), NOT
/// byte order — `mcp__…` must sort with the lowercase letters, after `N` and before `X`.
fn summarize_tool_names(names: &[String]) -> String {
    let mut counts: Vec<(String, usize)> = vec![];
    for name in names {
        let group = if name.starts_with("mcp__") {
            let mut parts = name.splitn(3, "__");
            let a = parts.next().unwrap_or("");
            let b = parts.next().unwrap_or("");
            format!("{a}__{b}__*")
        } else {
            name.clone()
        };
        match counts.iter_mut().find(|(g, _)| *g == group) {
            Some((_, c)) => *c += 1,
            None => counts.push((group, 1)),
        }
    }
    counts.sort_by(|(a, _), (b, _)| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
    counts
        .iter()
        .map(|(name, count)| if *count > 1 { format!("{name} ({count})") } else { name.clone() })
        .collect::<Vec<_>>()
        .join(", ")
}

// ---------------------------------------------------------------------------
// DeferredToolCall resolution boundary (deferred-call.ts)
// ---------------------------------------------------------------------------

/// What a DeferredToolCall input parses to (contract `DeferredToolCallInputSchema`).
pub struct DeferredCallInput<'a> {
    pub name: &'a str,
    pub input: Value,
}

/// Strict-parse the DeferredToolCall input shape (mirrors `DeferredToolCallInputSchema`:
/// `{name: string(min 1), input: object}`, additionalProperties false). `None` = invalid.
pub fn parse_deferred_call_input(input: &Value) -> Option<DeferredCallInput<'_>> {
    let obj = input.as_object()?;
    if !obj.keys().all(|k| k == "name" || k == "input") {
        return None;
    }
    let name = obj.get("name")?.as_str()?;
    if name.is_empty() {
        return None;
    }
    let call_input = obj.get("input")?.clone();
    if !call_input.is_object() {
        return None;
    }
    Some(DeferredCallInput { name, input: call_input })
}

/// Resolution result (TS `{call: resolved}`): dispatch `name` with `input`, recording the
/// wrapper.
#[derive(Debug, Clone)]
pub struct ResolvedDeferredCall {
    pub name: String,
    pub input: Value,
    /// TS `modelCallWrapper` — always `DeferredToolCall` here.
    pub model_call_wrapper: &'static str,
}

/// `resolveDeferredToolCall` for a raw call: exact rejection wordings, recoverable errors.
/// `has_tool` answers whether the registry holds the tool; `provider_native_of` its
/// providerNative flag.
pub fn resolve_deferred_tool_call(
    input: &Value,
    search_enabled: bool,
    search_mode: ResolvedMode,
    catalog: &[ToolSearchCandidate],
    has_tool: impl Fn(&str) -> bool,
    provider_native_of: impl Fn(&str) -> bool,
) -> Result<ResolvedDeferredCall, String> {
    let reject = |message: &str| Err(message.to_string());
    if !search_enabled
        || search_mode != ResolvedMode::Local
        || !catalog.iter().any(|tool| tool.name == DEFERRED_TOOL_CALL_NAME)
    {
        return reject("DeferredToolCall is not available for this request.");
    }
    let Some(parsed) = parse_deferred_call_input(input) else {
        return reject("Invalid DeferredToolCall input.");
    };
    let name = parsed.name;
    let candidate = catalog.iter().find(|tool| tool.name == name);
    if candidate.is_none() || !has_tool(name) {
        return reject(&format!("Tool not available in this request: {name}"));
    }
    let candidate = candidate.unwrap();
    if name == TOOL_SEARCH_NAME || name == DEFERRED_TOOL_CALL_NAME || provider_native_of(name) || !candidate.deferred {
        return reject(&format!(
            "Call {name} directly using its normal tool call; DeferredToolCall only accepts deferred tools."
        ));
    }
    Ok(ResolvedDeferredCall { name: name.to_string(), input: parsed.input, model_call_wrapper: DEFERRED_TOOL_CALL_NAME })
}

// ---------------------------------------------------------------------------
// The DeferredToolCall control entry (handlers/deferred-tool-call.ts). Registry::execute
// resolves and unwraps the call before dispatch, so this handler is only the backstop the
// reference throws when resolution was skipped.
// ---------------------------------------------------------------------------

pub struct DeferredToolCall;

impl crate::Tool for DeferredToolCall {
    fn name(&self) -> &str {
        DEFERRED_TOOL_CALL_NAME
    }
    fn description(&self) -> String {
        crate::contract::get(DEFERRED_TOOL_CALL_NAME).unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        crate::contract::get(DEFERRED_TOOL_CALL_NAME).unwrap().input_schema.clone()
    }
    fn kind(&self) -> crate::ToolKind {
        // Control entry only; after resolution the TARGET's kind/permissions apply.
        crate::ToolKind::Session
    }
    fn max_output_tokens(&self) -> Option<usize> {
        crate::messaging::budget_tokens(crate::contract::get(DEFERRED_TOOL_CALL_NAME).unwrap())
    }
    fn always_ask(&self) -> bool {
        true // contract meta needsApproval
    }
    fn call(&self, _ctx: &crate::ToolCtx, _input: Value) -> crate::ToolResult {
        Err(crate::ToolError::Failed("DeferredToolCall must be resolved before tool execution.".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashSet;

    fn caps() -> ToolSearchCapability {
        ToolSearchCapability { protocol_supported: true, default_enabled: true, supports_tool_call: true }
    }

    fn row(name: &str, should_defer: bool) -> ExposureRow {
        ExposureRow { name: name.into(), should_defer, ..Default::default() }
    }

    #[test]
    fn mode_resolution_matrix_and_errors() {
        assert_eq!(resolve_tool_search_mode(caps(), ToolSearchMode::Off).unwrap(), ResolvedMode::Off);
        assert_eq!(resolve_tool_search_mode(caps(), ToolSearchMode::Native).unwrap(), ResolvedMode::Native);
        assert_eq!(resolve_tool_search_mode(caps(), ToolSearchMode::Auto).unwrap(), ResolvedMode::Native);
        assert_eq!(
            resolve_tool_search_mode(ToolSearchCapability { protocol_supported: false, ..caps() }, ToolSearchMode::Native).unwrap_err(),
            "--toolsearch-mode native requires an Anthropic Messages provider."
        );
        let no_tc = ToolSearchCapability { protocol_supported: false, default_enabled: false, supports_tool_call: false };
        assert_eq!(resolve_tool_search_mode(no_tc, ToolSearchMode::Auto).unwrap(), ResolvedMode::Off);
        assert_eq!(
            resolve_tool_search_mode(no_tc, ToolSearchMode::Local).unwrap_err(),
            "--toolsearch-mode local requires a provider that supports tool calls."
        );
        // auto without protocol support but with tool calls falls to local
        let local_only = ToolSearchCapability { protocol_supported: false, default_enabled: false, supports_tool_call: true };
        assert_eq!(resolve_tool_search_mode(local_only, ToolSearchMode::Auto).unwrap(), ResolvedMode::Local);
    }

    #[test]
    fn is_deferred_tool_matrix() {
        assert!(is_deferred_tool(&row("TodoWrite", true)));
        assert!(!is_deferred_tool(&row("Read", false)));
        assert!(!is_deferred_tool(&row(TOOL_SEARCH_NAME, true)));
        assert!(!is_deferred_tool(&row(DEFERRED_TOOL_CALL_NAME, true)));
        assert!(!is_deferred_tool(&ExposureRow { provider_native: true, ..row("X", true) }));
        assert!(!is_deferred_tool(&ExposureRow { always_load: true, ..row("X", true) }));
        // MCP presentation alone defers even without shouldDefer
        assert!(is_deferred_tool(&ExposureRow { mcp_presentation: Some(("srv".into(), "tool".into())), ..row("mcp__srv__tool", false) }));
    }

    fn catalog_rows() -> Vec<ExposureRow> {
        vec![
            row(TOOL_SEARCH_NAME, false),
            row(DEFERRED_TOOL_CALL_NAME, false),
            row("Read", false),
            row("TodoWrite", true),
            ExposureRow { mcp_presentation: Some(("gh".into(), "search".into())), description: Some("search github".into()), ..row("mcp__gh__search", false) },
        ]
    }

    #[test]
    fn catalog_resolution_local_mode() {
        let res = resolve_tool_search_catalog(caps(), ToolSearchMode::Local, &catalog_rows(), &HashSet::new());
        assert!(res.enabled);
        assert_eq!(res.mode, ResolvedMode::Local);
        assert_eq!(res.deferred, vec!["TodoWrite".to_string(), "mcp__gh__search".to_string()].into_iter().collect::<HashSet<_>>().into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>());
        // pre-compact discovered tools promote to resident in local mode
        let mut discovered = HashSet::new();
        discovered.insert("TodoWrite".to_string());
        let res = resolve_tool_search_catalog(caps(), ToolSearchMode::Local, &catalog_rows(), &discovered);
        assert_eq!(res.deferred, vec!["mcp__gh__search".to_string()]);
    }

    #[test]
    fn catalog_disabled_reasons() {
        let off = resolve_tool_search_catalog(caps(), ToolSearchMode::Off, &catalog_rows(), &HashSet::new());
        assert_eq!(off.reason, Err(DisabledReason::ProviderDisabled));
        let no_deferred = resolve_tool_search_catalog(caps(), ToolSearchMode::Local, &[row(TOOL_SEARCH_NAME, false), row(DEFERRED_TOOL_CALL_NAME, false), row("Read", false)], &HashSet::new());
        assert_eq!(no_deferred.reason, Err(DisabledReason::NoDeferredTools));
        let no_controls = resolve_tool_search_catalog(caps(), ToolSearchMode::Local, &[row("TodoWrite", true)], &HashSet::new());
        assert_eq!(no_controls.reason, Err(DisabledReason::ToolUnavailable));
    }

    #[test]
    fn announcement_added_removed_readded() {
        let rows = catalog_rows();
        let available: HashSet<String> = rows.iter().map(|r| r.name.clone()).collect();
        let a = build_tool_search_announcement(caps(), ToolSearchMode::Native, &rows, &HashSet::new(), &available, &[]).unwrap();
        assert!(a.content.starts_with("The following deferred tools are now available via ToolSearch. Their schemas are NOT loaded"), "{}", a.content);
        assert!(a.content.contains("mcp__gh__search\nTodoWrite") || a.content.contains("TodoWrite\nmcp__gh__search"));
        assert_eq!(a.delta.added_names.len(), 2);
        assert!(a.delta.removed_names.is_empty());
        // second build with the same delta in history: nothing new
        assert!(build_tool_search_announcement(caps(), ToolSearchMode::Native, &rows, &HashSet::new(), &available, &[a.delta.clone()]).is_none());
        // removed: TodoWrite gone from available scope
        let mut avail2 = available.clone();
        avail2.remove("TodoWrite");
        let rows2: Vec<_> = rows.iter().filter(|r| r.name != "TodoWrite").cloned().collect();
        let a2 = build_tool_search_announcement(caps(), ToolSearchMode::Native, &rows2, &HashSet::new(), &avail2, &[a.delta.clone()]).unwrap();
        assert!(a2.content.contains("The following deferred tools are no longer available. Do not search for them — ToolSearch will return no match:\nTodoWrite"), "{}", a2.content);
        assert!(a2.content.contains(AMBIENT_CONTEXT_NOTICE));
        assert_eq!(a2.delta.removed_names, vec!["TodoWrite"]);
        // readded: announced before, removed, now back
        let a3 = build_tool_search_announcement(caps(), ToolSearchMode::Native, &rows, &HashSet::new(), &available, &[a.delta.clone(), a2.delta.clone()]).unwrap();
        assert!(a3.content.contains("1 deferred tool is available again (names announced earlier in this conversation): TodoWrite. Load via ToolSearch as before."), "{}", a3.content);
        assert_eq!(a3.delta.readded_names, vec!["TodoWrite"]);
    }

    #[test]
    fn removed_names_summarize_groups_mcp_servers() {
        let mut prior = AnnouncementDelta::default();
        // 34 removals (> MAX_REMOVED_NAME_LINES) select the summarized paragraph.
        prior.added_names = vec!["mcp__gh__a".into(), "mcp__gh__b".into(), "mcp__gh__c".into(), "X".into()];
        prior.added_names.extend((0..30).map(|i| format!("N{i}")));
        let rows = vec![row(TOOL_SEARCH_NAME, false), row("Keep", true)];
        let available: HashSet<String> = rows.iter().map(|r| r.name.clone()).collect();
        let a = build_tool_search_announcement(caps(), ToolSearchMode::Native, &rows, &HashSet::new(), &available, &[prior]).unwrap();
        assert!(a.content.contains("34 deferred tools are no longer available: mcp__gh__* (3), N0"), "{}", a.content);
    }

    #[test]
    fn resolve_deferred_call_rejections_and_success() {
        let res = resolve_tool_search_catalog(caps(), ToolSearchMode::Local, &catalog_rows(), &HashSet::new());
        let has = |n: &str| catalog_rows().iter().any(|r| r.name == n);
        let native = |_n: &str| false;
        let good = json!({"name": "mcp__gh__search", "input": {"q": "x"}});
        assert_eq!(
            resolve_deferred_tool_call(&good, false, ResolvedMode::Local, &res.catalog, has, native).unwrap_err(),
            "DeferredToolCall is not available for this request."
        );
        assert_eq!(
            resolve_deferred_tool_call(&good, true, ResolvedMode::Native, &res.catalog, has, native).unwrap_err(),
            "DeferredToolCall is not available for this request."
        );
        assert_eq!(
            resolve_deferred_tool_call(&json!({"name": "mcp__gh__search"}), true, ResolvedMode::Local, &res.catalog, has, native).unwrap_err(),
            "Invalid DeferredToolCall input."
        );
        assert_eq!(
            resolve_deferred_tool_call(&json!({"name": "Nope", "input": {}}), true, ResolvedMode::Local, &res.catalog, has, native).unwrap_err(),
            "Tool not available in this request: Nope"
        );
        assert_eq!(
            resolve_deferred_tool_call(&json!({"name": "Read", "input": {}}), true, ResolvedMode::Local, &res.catalog, has, native).unwrap_err(),
            "Call Read directly using its normal tool call; DeferredToolCall only accepts deferred tools."
        );
        let ok = resolve_deferred_tool_call(&good, true, ResolvedMode::Local, &res.catalog, has, native).unwrap();
        assert_eq!(ok.name, "mcp__gh__search");
        assert_eq!(ok.input, json!({"q": "x"}));
        assert_eq!(ok.model_call_wrapper, DEFERRED_TOOL_CALL_NAME);
    }
}
