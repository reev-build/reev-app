//! `Recall`: restore a cleared tool result by its tombstone id.
//!
//! The context gate (reev-context CostAware) replaces old tool output with a
//! deterministic tombstone that carries the recall id; the original lives in
//! the session's content-addressed store. Recall is the model's way back:
//! it takes the id and returns the original content.
//!
//! Not in `Registry::with_builtin`: the store is session state owned by the
//! engine, so the host constructs Recall with a lookup closure wired to
//! `ContextLog::recall` (or the session store directly) and registers it.
//! The closure indirection keeps reev-agent-tools free of engine types.
use crate::{str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

/// Maximum bytes a recalled result returns in one call; larger originals are
/// returned as a head slice plus the total size, so the model can recall in
/// slices instead of blowing the context back up with the content the gate
/// just removed.
const MAX_BYTES: usize = 40_000;

pub struct Recall {
    #[allow(clippy::type_complexity)] // recall-store lookup callback
    lookup: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
}

impl Recall {
    #[allow(clippy::type_complexity)]
    pub fn new(lookup: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>) -> Self {
        Self { lookup }
    }
}

impl Tool for Recall {
    fn name(&self) -> &str {
        "Recall"
    }
    fn description(&self) -> String {
        "Restore the full content of a tool result that was cleared from the conversation to save context. Cleared results show a tombstone like [cleared id=<id>]; pass that id. Use only when the cleared content is needed again and cannot be re-obtained cheaply by re-running the tool.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "id":{"type":"string","description":"The recall id from the tombstone."},
            "offset":{"type":"integer","description":"Byte offset to start from, for sliced recall of large results. Default 0."}
        },"required":["id"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let id = str_arg(&input, "id")?;
        let offset = input.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let full = (self.lookup)(id).ok_or_else(|| ToolError::NotFound(format!("no cleared result with id `{id}` (unknown or already restored)")))?;
        let total = full.len();
        if offset > total {
            return Err(ToolError::InvalidInput(format!("offset {offset} beyond end ({total} bytes)")));
        }
        // Floor to a char boundary: ids may recall UTF-8 (incl. Arabic) content.
        let mut start = offset;
        while start > 0 && !full.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = (start + MAX_BYTES).min(total);
        while end < total && !full.is_char_boundary(end) {
            end -= 1;
        }
        let slice = &full[start..end];
        if end < total || start > 0 {
            Ok(ToolOutput::ok(format!("{slice}\n[recall slice {start}..{end} of {total} bytes; pass offset={end} for more]")))
        } else {
            Ok(ToolOutput::ok(slice))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn recall_with(map: HashMap<String, String>) -> Recall {
        Recall::new(Arc::new(move |id: &str| map.get(id).cloned()))
    }

    #[test]
    fn recall_returns_original_and_slices() {
        let big = "x".repeat(50_000);
        let r = recall_with(HashMap::from([("a1".into(), big)]));
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        let out = r.call(&ctx, json!({"id": "a1"})).unwrap();
        let text = out.text;
        assert!(text.contains("recall slice 0..40000 of 50000 bytes"));
        let out2 = r.call(&ctx, json!({"id": "a1", "offset": 40000})).unwrap();
        assert!(out2.text.contains("recall slice 40000..50000 of 50000 bytes"), "tail slice notes its position");
        assert!(out2.text.starts_with(&"x".repeat(100)));
    }

    #[test]
    fn recall_unknown_id_is_not_found() {
        let r = recall_with(HashMap::new());
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        match r.call(&ctx, json!({"id": "nope"})) {
            Err(ToolError::NotFound(_)) => {}
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[test]
    fn recall_slice_respects_char_boundaries() {
        // 3-byte Arabic letters across the slice edge must not panic or split a codepoint.
        let s: String = std::iter::repeat_n('م', 30_000).collect(); // 90_000 bytes
        let r = recall_with(HashMap::from([("ar".into(), s)]));
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        let out = r.call(&ctx, json!({"id": "ar"})).unwrap();
        assert!(out.text.is_char_boundary(out.text.find('[').unwrap_or(0)));
        let out2 = r.call(&ctx, json!({"id": "ar", "offset": 39999})).unwrap(); // mid-codepoint offset floored
        assert!(!out2.text.is_empty());
    }
}
