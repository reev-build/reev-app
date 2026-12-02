//! Port of the tool display schemas:
//! - `zcode-protocol-v4/toolDisplay.ts` `toolCallDisplaySchema` (row display,
//!   11 strict members) and `toolResultDisplaySchema` (terminal output display);
//! - `conversation-share-tool-presentation.ts` `projectShareToolDisplay` +
//!   `shareToolDisplaySchema` (public whitelist of the result display);
//! - `conversationSharePublicProjection.ts` `projectToolDisplay` (strict row
//!   validation, then strip mcp_tool.ui).
//! String bounds mirror the zod numbers as char counts (JS UTF-16 lengths).

use serde_json::{Map, Value};

type VRes = Result<(), String>;

fn fail(what: &str) -> String {
    format!("tool display invalid: {what}")
}

fn obj<'a>(v: &'a Value, what: &str) -> Result<&'a Map<String, Value>, String> {
    v.as_object().ok_or_else(|| fail(what))
}

fn strict(o: &Map<String, Value>, allowed: &[&str]) -> VRes {
    for k in o.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(fail("unknown key"));
        }
    }
    Ok(())
}

fn is_int(v: &Value) -> bool {
    match v {
        Value::Number(n) => {
            n.is_i64() || n.is_u64() || n.as_f64().is_some_and(|f| f.is_finite() && f.fract() == 0.0)
        }
        _ => false,
    }
}

fn num(o: &Map<String, Value>, k: &str, req: bool) -> VRes {
    match o.get(k) {
        Some(Value::Number(_)) => Ok(()),
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn int_b(o: &Map<String, Value>, k: &str, req: bool, nonneg: bool, positive: bool) -> VRes {
    match o.get(k) {
        Some(v) => {
            if !is_int(v) {
                return Err(fail(k));
            }
            let f = v.as_f64().unwrap_or(0.0);
            if (positive && f <= 0.0) || (nonneg && f < 0.0) {
                return Err(fail(k));
            }
            Ok(())
        }
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn strb(o: &Map<String, Value>, k: &str, req: bool, min: usize, max: Option<usize>, trim: bool) -> VRes {
    match o.get(k) {
        Some(Value::String(s)) => {
            let t = if trim { s.trim() } else { s.as_str() };
            let n = t.chars().count();
            if n < min || max.is_some_and(|m| n > m) {
                return Err(fail(k));
            }
            Ok(())
        }
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn boolean(o: &Map<String, Value>, k: &str, req: bool) -> VRes {
    match o.get(k) {
        Some(Value::Bool(_)) => Ok(()),
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn lit_str(o: &Map<String, Value>, k: &str, lit: &str, req: bool) -> VRes {
    match o.get(k) {
        Some(Value::String(s)) if s == lit => Ok(()),
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn lit_true(o: &Map<String, Value>, k: &str) -> VRes {
    match o.get(k) {
        Some(Value::Bool(true)) => Ok(()),
        Some(_) => Err(fail(k)),
        None => Ok(()),
    }
}

fn lit_num(o: &Map<String, Value>, k: &str, lit: f64, req: bool) -> VRes {
    match o.get(k) {
        Some(v) if v.as_f64() == Some(lit) => Ok(()),
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn enm(o: &Map<String, Value>, k: &str, opts: &[&str], req: bool) -> VRes {
    match o.get(k) {
        Some(Value::String(s)) if opts.contains(&s.as_str()) => Ok(()),
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn arr<F: Fn(&Value) -> VRes>(
    o: &Map<String, Value>,
    k: &str,
    req: bool,
    min: Option<usize>,
    max: Option<usize>,
    item: F,
) -> VRes {
    match o.get(k) {
        Some(Value::Array(a)) => {
            if min.is_some_and(|m| a.len() < m) || max.is_some_and(|m| a.len() > m) {
                return Err(fail(k));
            }
            for v in a {
                item(v)?;
            }
            Ok(())
        }
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(()),
    }
}

fn sub<'a>(o: &'a Map<String, Value>, k: &str, req: bool) -> Result<Option<&'a Map<String, Value>>, String> {
    match o.get(k) {
        Some(v @ Value::Object(_)) => Ok(Some(v.as_object().unwrap())),
        Some(_) => Err(fail(k)),
        None if req => Err(fail(k)),
        None => Ok(None),
    }
}

// ── shared fragments ──

const STATUS_EF: [&str; 2] = ["success", "failed"];

fn validate_name_pattern(v: &Value) -> VRes {
    let o = obj(v, "namePattern")?;
    strict(o, &["head", "tail"])?;
    strb(o, "head", false, 1, Some(128), false)?;
    strb(o, "tail", false, 1, Some(128), false)
}

fn validate_diagnostic(v: &Value) -> VRes {
    let o = obj(v, "diagnostic")?;
    strict(o, &["line", "column", "code", "message"])?;
    int_b(o, "line", true, true, false)?;
    int_b(o, "column", true, true, false)?;
    int_b(o, "code", true, true, false)?;
    strb(o, "message", true, 1, Some(2048), false)
}

fn validate_edge(v: &Value, with_types: bool) -> VRes {
    let o = obj(v, "edge")?;
    let mut keys = vec!["from", "to", "back"];
    if with_types {
        keys.push("types");
    }
    strict(o, &keys)?;
    strb(o, "from", true, 1, Some(64), false)?;
    strb(o, "to", true, 1, Some(64), false)?;
    lit_true(o, "back")?;
    if with_types {
        arr(o, "types", false, Some(1), Some(8), |v| match v {
            Value::String(s) if (1..=128).contains(&s.chars().count()) => Ok(()),
            _ => Err(fail("types[]")),
        })?;
    }
    Ok(())
}

// ── row display members (toolCallDisplaySchema) ──

fn validate_node_repl_images(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "images", "app", "truncated", "source"])?;
    arr(o, "images", false, Some(1), Some(2), |v| {
        let io = obj(v, "images[]")?;
        strict(io, &["base64", "mimeType"])?;
        strb(io, "base64", true, 1, Some(200 * 1024), false)?;
        match io.get("mimeType") {
            Some(Value::String(s)) if image_mime_ok(s) => Ok(()),
            _ => Err(fail("mimeType")),
        }
    })?;
    if let Some(app) = sub(o, "app", false)? {
        strict(app, &["appKey", "displayName"])?;
        strb(app, "appKey", true, 1, Some(2048), true)?;
        strb(app, "displayName", false, 1, Some(512), true)?;
    }
    boolean(o, "truncated", false)?;
    lit_str(o, "source", "browser_turn_end", false)
}

pub(crate) fn image_mime_ok(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.len() > 6
        && lower.starts_with("image/")
        && lower[6..]
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'+' || b == b'-')
}

fn validate_task_output(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "retrievalStatus", "taskStatus", "output", "truncated"])?;
    enm(o, "retrievalStatus", &["success", "not_ready", "timeout"], true)?;
    strb(o, "taskStatus", false, 1, Some(64), false)?;
    strb(o, "output", false, 1, Some(2000), false)?;
    lit_true(o, "truncated")
}

fn validate_respond_to_coordinator(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "status"])?;
    enm(o, "status", &STATUS_EF, true)
}

fn validate_mcp_unavailable(v: &Value) -> VRes {
    let o = obj(v, "unavailable")?;
    strict(o, &["code"])?;
    enm(o, "code", &["quota_exceeded", "coding_plan_required"], true)
}

/// mcp-apps/schemas.ts mcpToolDisplayUiSchema (strict).
fn validate_mcp_ui(v: &Value) -> VRes {
    let o = obj(v, "ui")?;
    strict(
        o,
        &[
            "pluginId", "resourceUri", "preferredDisplayMode", "prefersBorder", "csp",
            "structuredContent", "widgetMeta", "content", "truncated", "truncatedBytes",
            "isError", "showInline", "surface",
        ],
    )?;
    strb(o, "pluginId", true, 1, Some(256), false)?;
    strb(o, "resourceUri", true, 1, Some(2048), false)?;
    enm(o, "preferredDisplayMode", &["inline", "fullscreen", "pip"], false)?;
    boolean(o, "prefersBorder", false)?;
    if let Some(csp) = sub(o, "csp", false)? {
        strict(csp, &["connectDomains", "resourceDomains", "frameDomains", "baseUriDomains"])?;
        for k in ["connectDomains", "resourceDomains", "frameDomains", "baseUriDomains"] {
            arr(csp, k, false, None, None, |v| match v {
                Value::String(s) if (1..=512).contains(&s.chars().count()) => Ok(()),
                _ => Err(fail("csp domain")),
            })?;
        }
    }
    // char counts are the documented fallback bound (chars <= UTF-8 bytes).
    strb(o, "structuredContent", false, 0, Some(64 * 1024), false)?;
    strb(o, "widgetMeta", false, 0, Some(16 * 1024), false)?;
    strb(o, "content", false, 0, Some(32 * 1024), false)?;
    boolean(o, "truncated", false)?;
    int_b(o, "truncatedBytes", false, true, false)?;
    lit_true(o, "isError")?;
    lit_true(o, "showInline")?;
    strb(o, "surface", false, 1, Some(128), false)
}

fn validate_mcp_tool_row(o: &Map<String, Value>, with_ui: bool) -> VRes {
    let mut keys = vec!["kind", "serverName", "toolName", "description", "unavailable"];
    if with_ui {
        keys.push("ui");
    }
    strict(o, &keys)?;
    strb(o, "serverName", true, 1, Some(256), false)?;
    strb(o, "toolName", true, 1, Some(256), false)?;
    strb(o, "description", false, 1, Some(4 * 1024), false)?;
    if let Some(u) = o.get("unavailable") {
        validate_mcp_unavailable(u)?;
    }
    if with_ui {
        if let Some(u) = o.get("ui") {
            validate_mcp_ui(u)?;
        }
    }
    Ok(())
}

fn validate_causality_graph(v: &Value) -> VRes {
    let o = obj(v, "causalityGraph")?;
    strict(
        o,
        &[
            "steps", "lanes", "participants", "handoffs", "phases", "phaseEdges",
            "phaseStreams", "holes", "exits", "sink", "truncated",
        ],
    )?;
    let s64 = |v: &Value| match v {
        Value::String(s) if (1..=64).contains(&s.chars().count()) => Ok(()),
        _ => Err(fail("id64")),
    };
    arr(o, "steps", true, None, Some(64), |v| {
        let so = obj(v, "steps[]")?;
        strict(
            so,
            &[
                "id", "kind", "label", "labelPattern", "line", "column", "lane", "lanes",
                "source", "phase", "repeat", "fill",
            ],
        )?;
        strb(so, "id", true, 1, Some(64), false)?;
        enm(so, "kind", &["ask", "world-read", "hole"], true)?;
        strb(so, "label", true, 1, Some(128), false)?;
        if let Some(p) = so.get("labelPattern") {
            validate_name_pattern(p)?;
        }
        int_b(so, "line", false, false, true)?;
        int_b(so, "column", false, false, true)?;
        strb(so, "lane", true, 1, Some(64), false)?;
        arr(so, "lanes", false, None, Some(32), &s64)?;
        strb(so, "source", false, 1, Some(64), false)?;
        strb(so, "phase", false, 1, Some(64), false)?;
        enm(so, "repeat", &["stack", "serial"], false)?;
        strb(so, "fill", false, 1, Some(64), false)
    })?;
    arr(o, "lanes", true, None, Some(32), |v| {
        let lo = obj(v, "lanes[]")?;
        strict(lo, &["id", "name", "namePattern", "line", "column"])?;
        strb(lo, "id", true, 1, Some(64), false)?;
        strb(lo, "name", false, 1, Some(128), false)?;
        if let Some(p) = lo.get("namePattern") {
            validate_name_pattern(p)?;
        }
        int_b(lo, "line", false, false, true)?;
        int_b(lo, "column", false, false, true)
    })?;
    arr(o, "participants", true, None, Some(64), |v| {
        let po = obj(v, "participants[]")?;
        strict(po, &["id", "phase", "lane", "steps", "member", "many"])?;
        strb(po, "id", true, 1, Some(64), false)?;
        strb(po, "phase", true, 1, Some(64), false)?;
        strb(po, "lane", true, 1, Some(64), false)?;
        arr(po, "steps", true, Some(1), Some(64), &s64)?;
        if let Some(m) = sub(po, "member", false)? {
            strict(m, &["index", "of"])?;
            int_b(m, "index", true, true, false)?;
            int_b(m, "of", true, false, true)?;
        }
        lit_true(po, "many")
    })?;
    arr(o, "handoffs", true, None, Some(256), |v| validate_edge(v, true))?;
    arr(o, "phases", false, None, Some(32), |v| {
        let po = obj(v, "phases[]")?;
        strict(po, &["id", "name", "line", "column", "alongside", "fill"])?;
        strb(po, "id", true, 1, Some(64), false)?;
        strb(po, "name", false, 1, Some(128), false)?;
        int_b(po, "line", false, false, true)?;
        int_b(po, "column", false, false, true)?;
        arr(po, "alongside", false, Some(1), Some(32), &s64)?;
        strb(po, "fill", false, 1, Some(64), false)
    })?;
    arr(o, "phaseEdges", false, None, Some(128), |v| validate_edge(v, false))?;
    arr(o, "phaseStreams", false, None, Some(128), |v| {
        let po = obj(v, "phaseStreams[]")?;
        strict(po, &["from", "to"])?;
        strb(po, "from", true, 1, Some(64), false)?;
        strb(po, "to", true, 1, Some(64), false)
    })?;
    arr(o, "holes", false, None, Some(32), |v| {
        let ho = obj(v, "holes[]")?;
        strict(ho, &["siteId", "name", "type", "phase", "tail"])?;
        strb(ho, "siteId", true, 1, Some(64), false)?;
        strb(ho, "name", true, 1, Some(128), false)?;
        strb(ho, "type", true, 1, Some(128), false)?;
        strb(ho, "phase", false, 1, Some(64), false)?;
        boolean(ho, "tail", false)
    })?;
    arr(o, "exits", false, None, Some(32), &s64)?;
    arr(o, "sink", false, None, Some(64), &s64)?;
    boolean(o, "truncated", false)
}

fn validate_create_workflow(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "ok", "errorCount", "diagnostics", "causalityGraph", "truncated", "fill"])?;
    boolean(o, "ok", true)?;
    int_b(o, "errorCount", true, true, false)?;
    arr(o, "diagnostics", true, None, Some(100), validate_diagnostic)?;
    if let Some(g) = o.get("causalityGraph") {
        validate_causality_graph(g)?;
    }
    boolean(o, "truncated", false)?;
    if let Some(f) = sub(o, "fill", false)? {
        strict(f, &["siteId", "name", "draftPath", "line"])?;
        strb(f, "siteId", true, 1, Some(64), false)?;
        strb(f, "name", true, 1, Some(128), false)?;
        strb(f, "draftPath", false, 1, Some(1024), false)?;
        int_b(f, "line", false, false, true)?;
    }
    Ok(())
}

const RUN_STATUSES: [&str; 5] = ["pending", "running", "completed", "errored", "stopped"];
const STOP_REASONS: [&str; 5] = ["user", "model", "provider", "interrupted", "superseded"];

fn validate_usage(v: &Value) -> VRes {
    let o = obj(v, "usage")?;
    strict(o, &["spentTokens", "nodesObserved", "nodesRunning", "nodesCompleted", "nodesFailed"])?;
    for k in ["spentTokens", "nodesObserved", "nodesRunning", "nodesCompleted", "nodesFailed"] {
        num(o, k, true)?;
    }
    Ok(())
}

fn validate_actor(v: &Value) -> VRes {
    let o = obj(v, "actors[]")?;
    strict(o, &["siteId", "ordinal", "name"])?;
    strb(o, "siteId", true, 0, None, false)?;
    num(o, "ordinal", true)?;
    strb(o, "name", false, 0, None, false)
}

fn validate_phase_view(v: &Value) -> VRes {
    let o = obj(v, "phases[]")?;
    strict(o, &["name", "state", "rounds", "nodesSettled", "nodesRunning", "enteredAt", "exitedAt"])?;
    strb(o, "name", true, 1, Some(128), false)?;
    enm(o, "state", &["done", "current", "ahead", "unfinished"], true)?;
    int_b(o, "rounds", true, true, false)?;
    int_b(o, "nodesSettled", true, true, false)?;
    int_b(o, "nodesRunning", true, true, false)?;
    num(o, "enteredAt", false)?;
    num(o, "exitedAt", false)
}

fn validate_last_tool(v: &Value) -> VRes {
    let o = obj(v, "lastTool")?;
    strict(o, &["name", "target", "at"])?;
    strb(o, "name", true, 1, Some(64), false)?;
    strb(o, "target", false, 0, Some(120), false)?;
    num(o, "at", false)
}

fn validate_subagent_view(v: &Value) -> VRes {
    let o = obj(v, "subagents[]")?;
    strict(
        o,
        &[
            "siteId", "ordinal", "name", "state", "phaseName", "instructionsHead",
            "startedAt", "turn", "toolCalls", "lastTool", "waitCause", "retryAfterMs",
            "waitSince", "parkedOn", "stepsSettled", "stepsFailed", "tokens", "lastProgressAt",
        ],
    )?;
    strb(o, "siteId", true, 1, None, false)?;
    int_b(o, "ordinal", true, true, false)?;
    strb(o, "name", false, 0, Some(128), false)?;
    enm(o, "state", &["idle", "executing", "waiting", "parked", "done", "failed", "unfinished"], true)?;
    strb(o, "phaseName", false, 0, Some(128), false)?;
    strb(o, "instructionsHead", false, 0, Some(240), false)?;
    num(o, "startedAt", false)?;
    int_b(o, "turn", false, true, false)?;
    int_b(o, "toolCalls", false, true, false)?;
    if let Some(lt) = o.get("lastTool") {
        validate_last_tool(lt)?;
    }
    enm(o, "waitCause", &["slot", "backoff"], false)?;
    match o.get("retryAfterMs") {
        Some(Value::Number(n)) if n.as_f64().is_some_and(|f| f >= 0.0) => {}
        Some(_) => return Err(fail("retryAfterMs")),
        None => {}
    }
    num(o, "waitSince", false)?;
    strb(o, "parkedOn", false, 0, None, false)?;
    int_b(o, "stepsSettled", true, true, false)?;
    int_b(o, "stepsFailed", true, true, false)?;
    int_b(o, "tokens", true, true, false)?;
    num(o, "lastProgressAt", false)
}

fn validate_health(v: &Value) -> VRes {
    let o = obj(v, "health")?;
    strict(
        o,
        &[
            "lastProgressAt", "stalledSince", "concurrency", "consecutiveFailures",
            "cachedSteps", "leftoverRunning", "pendingQuestionsKnown",
        ],
    )?;
    num(o, "lastProgressAt", false)?;
    num(o, "stalledSince", false)?;
    if let Some(c) = sub(o, "concurrency", false)? {
        strict(c, &["effective", "cap", "reason", "since"])?;
        int_b(c, "effective", true, true, false)?;
        int_b(c, "cap", true, false, true)?;
        strb(c, "reason", false, 0, Some(240), false)?;
        num(c, "since", false)?;
    }
    int_b(o, "consecutiveFailures", true, true, false)?;
    int_b(o, "cachedSteps", true, true, false)?;
    int_b(o, "leftoverRunning", false, false, true)?;
    boolean(o, "pendingQuestionsKnown", true)
}

fn validate_summary_row(v: &Value) -> VRes {
    let o = obj(v, "runs[]")?;
    strict(
        o,
        &[
            "runId", "label", "labelSource", "status", "stopReason", "ownedByThisSession",
            "possiblyInterrupted", "createdAt", "updatedAt", "spentTokens",
        ],
    )?;
    strb(o, "runId", true, 1, None, false)?;
    strb(o, "label", true, 0, None, false)?;
    enm(o, "labelSource", &["name", "script"], true)?;
    enm(o, "status", &RUN_STATUSES, true)?;
    enm(o, "stopReason", &STOP_REASONS, false)?;
    boolean(o, "ownedByThisSession", true)?;
    boolean(o, "possiblyInterrupted", false)?;
    num(o, "createdAt", true)?;
    num(o, "updatedAt", true)?;
    num(o, "spentTokens", true)
}

fn validate_get_workflow_run(o: &Map<String, Value>) -> VRes {
    strict(
        o,
        &[
            "kind", "runId", "label", "status", "stopReason", "possiblyInterrupted",
            "summary", "generatedAt", "usage", "phases", "subagents", "health", "actors",
            "logTail", "result", "error", "truncated",
        ],
    )?;
    strb(o, "runId", true, 1, None, false)?;
    strb(o, "label", true, 0, None, false)?;
    enm(o, "status", &RUN_STATUSES, true)?;
    enm(o, "stopReason", &STOP_REASONS, false)?;
    boolean(o, "possiblyInterrupted", false)?;
    strb(o, "summary", false, 0, Some(400), false)?;
    num(o, "generatedAt", false)?;
    num(o, "generatedAt", false)?;
    match o.get("usage") {
        Some(u) => validate_usage(u)?,
        None => return Err(fail("usage")),
    }
    arr(o, "phases", false, None, Some(32), validate_phase_view)?;
    arr(o, "subagents", false, None, Some(64), validate_subagent_view)?;
    if let Some(h) = o.get("health") {
        validate_health(h)?;
    }
    arr(o, "actors", true, None, Some(32), validate_actor)?;
    arr(o, "logTail", true, None, Some(40), |v| {
        let lo = obj(v, "logTail[]")?;
        strict(lo, &["sequence", "message", "at"])?;
        num(lo, "sequence", true)?;
        strb(lo, "message", true, 0, Some(1024), false)?;
        num(lo, "at", false)
    })?;
    strb(o, "result", false, 0, Some(4000), false)?;
    if let Some(e) = sub(o, "error", false)? {
        strict(e, &["code", "message"])?;
        strb(e, "code", true, 0, None, false)?;
        strb(e, "message", true, 0, None, false)?;
    }
    boolean(o, "truncated", false)
}

fn validate_list_workflow_runs(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "runs", "truncated"])?;
    arr(o, "runs", true, None, Some(50), validate_summary_row)?;
    boolean(o, "truncated", false)
}

fn validate_eval_workflow_snippet(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "ok", "diagnostics", "logs", "response", "durationMs", "truncated"])?;
    boolean(o, "ok", true)?;
    arr(o, "diagnostics", true, None, Some(100), validate_diagnostic)?;
    arr(o, "logs", true, None, Some(40), |v| match v {
        Value::String(s) if s.chars().count() <= 1024 => Ok(()),
        _ => Err(fail("logs[]")),
    })?;
    strb(o, "response", true, 0, Some(4000), false)?;
    int_b(o, "durationMs", true, true, false)?;
    boolean(o, "truncated", false)
}

fn validate_saved_workflow_list(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "workflows", "invalid", "truncated"])?;
    arr(o, "workflows", true, None, Some(50), |v| {
        let wo = obj(v, "workflows[]")?;
        strict(wo, &["name", "description", "whenToUse", "scope", "path", "argNames"])?;
        strb(wo, "name", true, 1, None, false)?;
        strb(wo, "description", false, 0, Some(2048), false)?;
        strb(wo, "whenToUse", false, 0, Some(2048), false)?;
        strb(wo, "scope", true, 0, None, false)?;
        strb(wo, "path", true, 1, None, false)?;
        arr(wo, "argNames", true, None, Some(32), |v| match v {
            Value::String(_) => Ok(()),
            _ => Err(fail("argNames[]")),
        })
    })?;
    arr(o, "invalid", false, None, None, |v| {
        let io = obj(v, "invalid[]")?;
        strict(io, &["path", "reason"])?;
        strb(io, "path", true, 1, None, false)?;
        strb(io, "reason", false, 0, Some(1024), false)
    })?;
    boolean(o, "truncated", false)
}

fn validate_list_models(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "current", "models", "truncated"])?;
    strb(o, "current", false, 0, None, false)?;
    arr(o, "models", true, None, Some(100), |v| {
        let mo = obj(v, "models[]")?;
        strict(
            mo,
            &[
                "id", "providerId", "modelId", "providerLabel", "reasoningLevels",
                "defaultReasoningLevel", "contextWindow", "disabledReason",
            ],
        )?;
        strb(mo, "id", true, 1, None, false)?;
        strb(mo, "providerId", true, 1, None, false)?;
        strb(mo, "modelId", true, 1, None, false)?;
        strb(mo, "providerLabel", false, 0, Some(2048), false)?;
        arr(mo, "reasoningLevels", true, None, None, |v| match v {
            Value::String(_) => Ok(()),
            _ => Err(fail("reasoningLevels[]")),
        })?;
        strb(mo, "defaultReasoningLevel", false, 0, None, false)?;
        num(mo, "contextWindow", false)?;
        strb(mo, "disabledReason", false, 0, Some(2048), false)
    })?;
    boolean(o, "truncated", false)
}

fn validate_resume_workflow_run(o: &Map<String, Value>) -> VRes {
    strict(o, &["kind", "runId"])?;
    strb(o, "runId", true, 1, None, false)
}

/// toolCallDisplaySchema: strict per-kind validation of a row display.
pub fn validate_tool_call_display(v: &Value) -> VRes {
    let o = obj(v, "display")?;
    let kind = o.get("kind").and_then(Value::as_str).ok_or_else(|| fail("kind"))?;
    match kind {
        "node_repl_images" => validate_node_repl_images(o),
        "task_output" => validate_task_output(o),
        "respond_to_coordinator" => validate_respond_to_coordinator(o),
        "mcp_tool" => validate_mcp_tool_row(o, true),
        "create_workflow" => validate_create_workflow(o),
        "get_workflow_run" => validate_get_workflow_run(o),
        "list_workflow_runs" => validate_list_workflow_runs(o),
        "eval_workflow_snippet" => validate_eval_workflow_snippet(o),
        "saved_workflow_list" => validate_saved_workflow_list(o),
        "list_models" => validate_list_models(o),
        "resume_workflow_run" => validate_resume_workflow_run(o),
        _ => Err(fail("kind")),
    }
}

/// conversationSharePublicProjection.ts projectToolDisplay: strict validation
/// (throws = Err), then strip mcp_tool.ui. node_repl app fields come back
/// trimmed like the zod .trim() transforms.
pub fn project_tool_call_display(v: &Value) -> Result<Value, String> {
    validate_tool_call_display(v)?;
    let mut out = obj(v, "display")?.clone();
    let kind = out.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
    if kind == "mcp_tool" {
        out.remove("ui");
    }
    if kind == "node_repl_images" {
        if let Some(Value::Object(app)) = out.get_mut("app") {
            for k in ["appKey", "displayName"] {
                if let Some(Value::String(s)) = app.get(k) {
                    let t = s.trim().to_string();
                    app.insert(k.to_string(), Value::String(t));
                }
            }
        }
    }
    Ok(Value::Object(out))
}

// ── result display (toolResultDisplaySchema) public share subset ──

/// conversation-share-tool-presentation.ts PUBLIC_KINDS.
pub const SHARE_PUBLIC_KINDS: [&str; 8] = [
    "bash_output",
    "file_diff",
    "local_agent_message",
    "task_stop",
    "task_output",
    "respond_to_coordinator",
    "mcp_tool",
    "cua",
];

/// Fields stripped from the public cards (conversation-share-tool-presentation.ts OMIT).
const SHARE_OMIT: [&str; 6] = ["outputPath", "input", "targetApp", "media", "ui", "permissionStatus"];

/// Known keys per public kind, INCLUDING the omitted ones (the projection
/// filter knows the full member shape, then drops OMIT).
fn member_keys(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "bash_output" => &["kind", "output", "truncated", "outputPath"],
        "file_diff" => &[
            "kind", "filePath", "additions", "deletions", "structuredPatch", "truncated",
        ],
        "local_agent_message" => &["kind", "status", "error", "message"],
        "task_stop" => &["kind", "taskId", "taskType", "command", "message", "truncated"],
        "task_output" => &["kind", "retrievalStatus", "taskStatus", "output", "truncated"],
        "respond_to_coordinator" => &["kind", "status"],
        "mcp_tool" => &["kind", "serverName", "toolName", "description", "unavailable", "ui"],
        "cua" => &[
            "kind", "schemaVersion", "toolName", "status", "input", "structuredContent",
            "text", "errorCode", "suggestedAction", "permissionStatus", "targetApp", "media",
            "truncated",
        ],
        _ => return None,
    })
}

/// shareToolDisplaySchema: strict validation of an already-public display
/// (the wire shape; unknown or host-only keys fail).
pub fn validate_share_tool_display(v: &Value) -> VRes {
    let o = obj(v, "display")?;
    let kind = o.get("kind").and_then(Value::as_str).ok_or_else(|| fail("kind"))?;
    let known = member_keys(kind).ok_or_else(|| fail("kind"))?;
    let public: Vec<&str> = known
        .iter()
        .copied()
        .filter(|k| !SHARE_OMIT.contains(k))
        .collect();
    strict(o, &public)?;
    match kind {
        "bash_output" => {
            strb(o, "output", true, 0, Some(150_000), false)?;
            boolean(o, "truncated", true)
        }
        "file_diff" => {
            strb(o, "filePath", true, 1, None, false)?;
            int_b(o, "additions", true, true, false)?;
            int_b(o, "deletions", true, true, false)?;
            // inner hunk objects are NOT strict in the zod member.
            arr(o, "structuredPatch", true, None, None, |v| {
                let ho = obj(v, "structuredPatch[]")?;
                int_b(ho, "oldStart", true, false, false)?;
                int_b(ho, "oldLines", true, false, false)?;
                int_b(ho, "newStart", true, false, false)?;
                int_b(ho, "newLines", true, false, false)?;
                arr(ho, "lines", true, None, None, |v| match v {
                    Value::String(_) => Ok(()),
                    _ => Err(fail("lines[]")),
                })
            })?;
            boolean(o, "truncated", false)
        }
        "local_agent_message" => {
            enm(o, "status", &STATUS_EF, true)?;
            strb(o, "error", false, 0, None, false)?;
            strb(o, "message", false, 0, None, false)
        }
        "task_stop" => {
            strb(o, "taskId", true, 1, None, false)?;
            strb(o, "taskType", true, 1, None, false)?;
            strb(o, "command", false, 1, None, false)?;
            strb(o, "message", true, 1, None, false)?;
            boolean(o, "truncated", false)
        }
        "task_output" => validate_task_output(o),
        "respond_to_coordinator" => validate_respond_to_coordinator(o),
        "mcp_tool" => validate_mcp_tool_row(o, false),
        "cua" => {
            lit_num(o, "schemaVersion", 1.0, true)?;
            strb(o, "toolName", true, 1, None, false)?;
            enm(o, "status", &STATUS_EF, true)?;
            strb(o, "structuredContent", false, 0, None, false)?;
            strb(o, "text", false, 0, None, false)?;
            strb(o, "errorCode", false, 0, None, false)?;
            strb(o, "suggestedAction", false, 0, None, false)?;
            boolean(o, "truncated", false)
        }
        _ => Err(fail("kind")),
    }
}

/// conversation-share-tool-presentation.ts projectShareToolDisplay: copy the
/// member's public keys, strict-validate, drop (None) on any failure.
pub fn project_share_tool_display(value: &Value) -> Option<Value> {
    let record = value.as_object()?;
    let kind = record.get("kind")?.as_str()?;
    if !SHARE_PUBLIC_KINDS.contains(&kind) {
        return None;
    }
    let known = member_keys(kind)?;
    let mut filtered = Map::new();
    for k in known {
        if SHARE_OMIT.contains(k) {
            continue;
        }
        if let Some(v) = record.get(*k) {
            filtered.insert((*k).to_string(), v.clone());
        }
    }
    let out = Value::Object(filtered);
    validate_share_tool_display(&out).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn row_display_valid_members_pass() {
        assert!(validate_tool_call_display(&json!({
            "kind": "node_repl_images",
            "images": [{"base64": "AAAA", "mimeType": "image/png"}],
            "app": {"appKey": " k ", "displayName": " App "},
            "source": "browser_turn_end"
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "task_output", "retrievalStatus": "timeout", "truncated": true
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "respond_to_coordinator", "status": "failed"
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "mcp_tool", "serverName": "s", "toolName": "t",
            "unavailable": {"code": "quota_exceeded"},
            "ui": {"pluginId": "p", "resourceUri": "ui://r", "csp": {"connectDomains": ["https://x"]}, "isError": true}
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "create_workflow", "ok": true, "errorCount": 0,
            "diagnostics": [{"line": 1, "column": 2, "code": 3, "message": "m"}],
            "causalityGraph": {
                "steps": [{"id": "s1", "kind": "ask", "label": "L", "lane": "main"}],
                "lanes": [{"id": "main"}],
                "participants": [{"id": "p1", "phase": "ph", "lane": "main", "steps": ["s1"]}],
                "handoffs": [{"from": "a", "to": "b", "types": ["md"]}],
                "phases": [{"id": "ph", "alongside": ["x"]}],
                "phaseEdges": [{"from": "a", "to": "b", "back": true}],
                "phaseStreams": [{"from": "a", "to": "b"}],
                "holes": [{"siteId": "h", "name": "n", "type": "t"}],
                "exits": ["ph"], "sink": ["s1"], "truncated": true
            },
            "fill": {"siteId": "h", "name": "n"}
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "get_workflow_run", "runId": "r", "label": "", "status": "running",
            "usage": {"spentTokens": 1, "nodesObserved": 2, "nodesRunning": 3, "nodesCompleted": 4, "nodesFailed": 5},
            "phases": [{"name": "p", "state": "current", "rounds": 1, "nodesSettled": 2, "nodesRunning": 0}],
            "subagents": [{"siteId": "s", "ordinal": 0, "state": "executing", "stepsSettled": 1, "stepsFailed": 0, "tokens": 10, "lastTool": {"name": "n"}}],
            "health": {"consecutiveFailures": 0, "cachedSteps": 1, "pendingQuestionsKnown": true, "concurrency": {"effective": 1, "cap": 2}},
            "actors": [{"siteId": "s", "ordinal": 1.5}],
            "logTail": [{"sequence": 1, "message": "m"}]
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "list_workflow_runs",
            "runs": [{"runId": "r", "label": "l", "labelSource": "name", "status": "completed", "ownedByThisSession": true, "createdAt": 1, "updatedAt": 2, "spentTokens": 3}]
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "eval_workflow_snippet", "ok": false,
            "diagnostics": [], "logs": ["x"], "response": "r", "durationMs": 12
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "saved_workflow_list",
            "workflows": [{"name": "n", "scope": "s", "path": "p", "argNames": []}],
            "invalid": [{"path": "p"}]
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "list_models",
            "models": [{"id": "i", "providerId": "p", "modelId": "m", "reasoningLevels": []}]
        }))
        .is_ok());
        assert!(validate_tool_call_display(&json!({
            "kind": "resume_workflow_run", "runId": "r"
        }))
        .is_ok());
    }

    #[test]
    fn row_display_strict_rejections() {
        // unknown key
        assert!(validate_tool_call_display(&json!({
            "kind": "respond_to_coordinator", "status": "success", "extra": 1
        }))
        .is_err());
        // bad enum
        assert!(validate_tool_call_display(&json!({
            "kind": "respond_to_coordinator", "status": "ok"
        }))
        .is_err());
        // missing required
        assert!(validate_tool_call_display(&json!({
            "kind": "mcp_tool", "serverName": "s"
        }))
        .is_err());
        // bounds
        assert!(validate_tool_call_display(&json!({
            "kind": "mcp_tool", "serverName": "x".repeat(257), "toolName": "t"
        }))
        .is_err());
        // unknown kind
        assert!(validate_tool_call_display(&json!({"kind": "plan"})).is_err());
        // nested strictness
        assert!(validate_tool_call_display(&json!({
            "kind": "mcp_tool", "serverName": "s", "toolName": "t",
            "unavailable": {"code": "quota_exceeded", "extra": 1}
        }))
        .is_err());
    }

    #[test]
    fn project_row_display_strips_ui_and_trims_app() {
        let out = project_tool_call_display(&json!({
            "kind": "mcp_tool", "serverName": "s", "toolName": "t",
            "ui": {"pluginId": "p", "resourceUri": "u"}
        }))
        .unwrap();
        assert!(out.get("ui").is_none());
        assert_eq!(out["serverName"], "s");
        let out = project_tool_call_display(&json!({
            "kind": "node_repl_images",
            "app": {"appKey": "  key  ", "displayName": "  Name "}
        }))
        .unwrap();
        assert_eq!(out["app"]["appKey"], "key");
        assert_eq!(out["app"]["displayName"], "Name");
        assert!(project_tool_call_display(&json!({"kind": "nope"})).is_err());
    }

    #[test]
    fn share_display_projection_filters_and_validates() {
        let out = project_share_tool_display(&json!({
            "kind": "cua", "schemaVersion": 1, "toolName": "computer", "status": "success",
            "text": "done", "input": "raw", "targetApp": {"schemaVersion": 1, "iconLocators": []},
            "media": [{"mimeType": "image/png"}], "permissionStatus": {"x": 1}, "unknown": 2
        }))
        .unwrap();
        assert_eq!(out["toolName"], "computer");
        for k in ["input", "targetApp", "media", "permissionStatus", "unknown"] {
            assert!(out.get(k).is_none(), "{k}");
        }
        // null field values fail validation like zod (null is not undefined).
        assert!(project_share_tool_display(&json!({
            "kind": "cua", "schemaVersion": 1, "toolName": "t", "status": "success", "text": null
        }))
        .is_none());
        // file_diff inner hunks are not strict.
        assert!(project_share_tool_display(&json!({
            "kind": "file_diff", "filePath": "f", "additions": 1, "deletions": 0,
            "structuredPatch": [{"oldStart": 1, "oldLines": 2, "newStart": 1, "newLines": 3, "lines": ["a"], "extra": true}]
        }))
        .is_some());
        // non-public kinds drop.
        assert!(project_share_tool_display(&json!({"kind": "create_workflow"})).is_none());
    }

    #[test]
    fn share_display_wire_validation_is_strict() {
        assert!(validate_share_tool_display(&json!({
            "kind": "bash_output", "output": "o", "truncated": false
        }))
        .is_ok());
        // host-only key on the wire fails closed.
        assert!(validate_share_tool_display(&json!({
            "kind": "bash_output", "output": "o", "truncated": false, "outputPath": "/x"
        }))
        .is_err());
        assert!(validate_share_tool_display(&json!({
            "kind": "task_stop", "taskId": "a", "taskType": "b", "message": "m"
        }))
        .is_ok());
        assert!(validate_share_tool_display(&json!({
            "kind": "task_output", "retrievalStatus": "success", "truncated": false
        }))
        .is_err());
    }
}
