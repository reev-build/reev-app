//! `ListModels` over the host's live provider directory.
//!
//! The tool (`reev_agent_tools::catalog::ListModels`) was reachable only through
//! `AgentTools::with_model_catalog`, and nothing called it: the tool existed, the contract knew
//! it, and two workflow errors told the model to "call ListModels" for a tool the session did not
//! have. This module is the missing port, and `inproc.rs` attaches it where the tools are built.
//!
//! The port reads the directory on every call, never a frozen copy: a sign-in or a pasted API key
//! adds models to the directory while a session is open, and `ListModels` is exactly the call a
//! model makes to find out what it can use right now.

use std::sync::Arc;

use reev_agent_tools::ports::{ModelCatalogEntry, ModelCatalogPort};
use serde_json::Value;

/// The directory row shape is the hub's own catalog (`ProviderDirectory::catalog`): `ref` carries
/// the ids, `reasoning.levels` the levels the model offers, `reasoning.defaultLevel` the one a
/// fresh selection takes. Rows for disabled models never appear (the directory filters them), so
/// `disabledReason` is always absent here.
fn entry_from_row(row: &Value) -> Option<ModelCatalogEntry> {
    let provider_id = row["ref"]["providerId"].as_str()?.to_string();
    let model_id = row["ref"]["modelId"].as_str()?.to_string();
    let reasoning_levels: Vec<String> = row["reasoning"]["levels"]
        .as_array()
        .map(|levels| levels.iter().filter_map(|l| l["value"].as_str().map(String::from)).collect())
        .unwrap_or_default();
    Some(ModelCatalogEntry {
        provider_id,
        model_id,
        provider_label: row["providerLabel"].as_str().map(String::from),
        reasoning_levels,
        default_reasoning_level: row["reasoning"]["defaultLevel"].as_str().map(String::from),
        context_window: row["contextWindow"].as_u64(),
        disabled_reason: None,
        // No row is marked current. The agent is built once for the host, before any session picks
        // a model, so the only id this port could call "current" would be a default rather than the
        // session's choice. The tool omits `current` when nothing is marked, which is the honest
        // answer; a wrong one would have the model tell the user they are on a model they are not.
        current: false,
    })
}

/// A `ModelCatalogPort` over a function that returns the host's catalog rows.
pub struct DirectoryModelCatalog {
    rows: Arc<dyn Fn() -> Vec<Value> + Send + Sync>,
}

impl DirectoryModelCatalog {
    pub fn new(rows: Arc<dyn Fn() -> Vec<Value> + Send + Sync>) -> Self {
        Self { rows }
    }
}

/// The one live catalog the app wires. `ListModels` serves it, and `AmendWorkflow` resolves a
/// requested subagent model against it - both re-read the directory per call, so a sign-in or a
/// pasted key mid-session shows up in both. One named construction instead of one per call site:
/// two of these is how one surface ends up reading a copy that never updates.
pub fn live_catalog(dir: &Arc<reev_agent_models::directory::ProviderDirectory>) -> Arc<dyn ModelCatalogPort> {
    let rows = dir.clone();
    Arc::new(DirectoryModelCatalog::new(Arc::new(move || rows.catalog(&rows.rules()))))
}

impl ModelCatalogPort for DirectoryModelCatalog {
    fn list_models(&self) -> Vec<ModelCatalogEntry> {
        (self.rows)().iter().filter_map(entry_from_row).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::traits::{ToolContext, ToolOutput, ToolRuntime};
    use reev_agent_core::types::{Cancel, Mode, SessionKind, ToolCall};
    use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
    use reev_agent_tools::Registry;
    use serde_json::json;
    use std::sync::atomic::AtomicBool;

    fn row() -> Value {
        json!({
            "ref": {"providerId": "zai", "modelId": "glm-5"},
            "label": "GLM-5",
            "providerLabel": "Z.ai",
            "contextWindow": 200000u64,
            "reasoning": {"levels": [{"value": "low", "label": "low"}, {"value": "high", "label": "high"}], "defaultLevel": "high"}
        })
    }

    fn ctx() -> ToolContext {
        ToolContext {
            subagents: None,
            input: None,
            turn_id: "t1".into(),
            session_id: "s1".into(),
            cwd: "/tmp".into(),
            mode: Mode::Yolo,
            todos: Arc::new(std::sync::Mutex::new(vec![])),
            session_kind: SessionKind::Main,
        }
    }

    fn call(rt: &AgentTools) -> ToolOutput {
        let cancel = Cancel::new(AtomicBool::new(false));
        rt.execute(&ToolCall { id: "c1".into(), name: "ListModels".into(), input: json!({}) }, &ctx(), &cancel)
    }

    /// The defect this module fixes, stated as a test: a session can CALL ListModels and gets the
    /// catalog back, not merely a registry that contains it.
    ///
    /// Negative control, performed: drop `.with_model_catalog(...)` from `wired` (the `bare` value
    /// below is that same registry without it) and the call comes back "Unknown tool: ListModels"
    /// instead of a catalog, so the assertion fails on the call and not on a registry lookup.
    #[test]
    fn a_session_can_call_list_models_and_get_the_catalog() {
        let wired = AgentTools::new(Registry::with_builtin(), ToolsConfig::default())
            .with_model_catalog(Arc::new(DirectoryModelCatalog::new(Arc::new(|| vec![row()]))));
        let out = call(&wired);
        assert!(!out.is_error, "ListModels has to answer on a session that can reach it: {}", out.content);
        assert!(out.content.contains("zai/glm-5"), "the catalog answer names the model: {}", out.content);
        assert!(out.content.contains("high"), "the levels a model offers travel with it: {}", out.content);

        let bare = AgentTools::new(Registry::with_builtin(), ToolsConfig::default());
        let out = call(&bare);
        assert!(out.is_error, "unwired, the same call is unknown: {}", out.content);
        assert!(out.content.contains("Unknown tool"), "{}", out.content);
    }

    /// The row mapping: ids, labels, levels and the default level survive the hop from the
    /// directory's JSON to the port's struct, and a row without ids is skipped rather than
    /// reported as an empty model.
    #[test]
    fn directory_rows_map_to_catalog_entries() {
        let port = DirectoryModelCatalog::new(Arc::new(|| vec![row(), json!({"label": "no ref"})]));
        let entries = port.list_models();
        assert_eq!(entries.len(), 1, "a row with no ref is not a model: {entries:?}");
        let e = &entries[0];
        assert_eq!((e.provider_id.as_str(), e.model_id.as_str()), ("zai", "glm-5"));
        assert_eq!(e.provider_label.as_deref(), Some("Z.ai"));
        assert_eq!(e.reasoning_levels, vec!["low".to_string(), "high".to_string()]);
        assert_eq!(e.default_reasoning_level.as_deref(), Some("high"));
        assert_eq!(e.context_window, Some(200000));
        assert!(!e.current, "nothing is marked current: the agent does not know the session's pick");
    }
}
