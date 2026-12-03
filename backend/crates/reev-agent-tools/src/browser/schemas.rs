//! JSON Schemas mirroring the zod schemas of `packages/shared/src/browser-use/*`, validated
//! with the crate's zod-semantics validator (`crate::contract::validate`): strict objects
//! reject unknown keys and string lengths count UTF-16 code units, exactly like zod.
//!
//! Two zod features JSON Schema cannot express are enforced by Rust post-passes in
//! `validate.rs`: `.trim().min(1)` (whitespace-only strings) and the recording `outputPath`
//! refines (workspace-relative, no dot segments, `.webm` suffix).

use serde_json::{json, Value};
use std::sync::OnceLock;

fn strict(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}
fn opt_int(min: Option<i64>, max: Option<i64>) -> Value {
    let mut v = json!({"type": "integer"});
    if let Some(m) = min { v["minimum"] = json!(m); }
    if let Some(m) = max { v["maximum"] = json!(m); }
    v
}
fn int_pos() -> Value { json!({"type": "integer", "exclusiveMinimum": 0}) }
fn num() -> Value { json!({"type": "number"}) }
fn string() -> Value { json!({"type": "string"}) }
fn string_min1() -> Value { json!({"type": "string", "minLength": 1}) }
fn boolean() -> Value { json!({"type": "boolean"}) }
/// z.string().trim().min(1): at least one non-whitespace char (structural half; the
/// whitespace-only rejection is completed by the validator since raw length alone passes).
fn trimmed_min1() -> Value { json!({"type": "string", "minLength": 1, "pattern": "\\S"}) }
fn tab_id() -> Value { string() }

macro_rules! schema_cache {
    ($($name:ident => $build:expr;)*) => {$(
        pub fn $name() -> &'static Value {
            static S: OnceLock<Value> = OnceLock::new();
            S.get_or_init(|| $build)
        }
    )*};
}

schema_cache! {
    viewport_size => strict(json!({"width": int_pos(), "height": int_pos()}), &["width", "height"]);
    viewport_input => strict(
        json!({"width": opt_int(Some(320), Some(3840)), "height": opt_int(Some(320), Some(2160))}),
        &["width", "height"]);
    mouse_button => json!({"enum": ["left", "right", "middle"]});
    key_modifier => json!({"enum": ["Alt", "Control", "ControlOrMeta", "Meta", "Shift"]});
    point => strict(json!({"x": num(), "y": num()}), &["x", "y"]);
    client_mode => json!({"enum": ["desktop-continuous", "web-remote-replayable"]});
    error_code => json!({"enum": ["backend_unavailable", "capability_unsupported", "duplicate_request_id",
        "ref_not_found", "navigation_blocked", "timeout", "renderer_unreachable", "cancelled", "execution_error"]});
    backend_type => json!({"enum": ["iab", "extension", "cdp"]});
    session_context_kind => json!({"enum": ["live", "cached"]});
    page_state => strict(json!({
        "url": string(), "title": string(), "canGoBack": boolean(), "canGoForward": boolean(),
        "scrollX": num(), "scrollY": num(), "viewportWidth": num(), "viewportHeight": num(),
        // delta 28: request blocking counter + active emulation/throttle labels
        "blockedCount": opt_int(Some(0), None), "userAgent": string(), "networkThrottle": string(),
    }), &["url", "title", "canGoBack", "canGoForward"]);
}

fn recording_duration() -> Value { opt_int(Some(0), Some(90_000)) }
fn recording_selector() -> Value { json!({"type": "string", "minLength": 1, "maxLength": 2_000, "pattern": "\\S"}) }

schema_cache! {
    recording_action => json!({"oneOf": [
        strict(json!({"type": {"const": "wait"}, "durationMs": recording_duration()}), &["type", "durationMs"]),
        strict(json!({"type": {"const": "click"}, "selector": recording_selector(), "x": num(), "y": num(),
            "button": mouse_button(), "doubleClick": boolean(), "delayAfterMs": recording_duration()}), &["type"]),
        strict(json!({"type": {"const": "type"}, "selector": recording_selector(),
            "text": {"type": "string", "maxLength": 100_000}, "delayAfterMs": recording_duration()}), &["type", "selector", "text"]),
        strict(json!({"type": {"const": "hover"}, "selector": recording_selector(), "x": num(), "y": num(),
            "durationMs": recording_duration(), "delayAfterMs": recording_duration()}), &["type"]),
        strict(json!({"type": {"const": "move"}, "x": num(), "y": num(),
            "durationMs": recording_duration(), "delayAfterMs": recording_duration()}), &["type", "x", "y"]),
        strict(json!({"type": {"const": "scroll"}, "deltaX": num(), "deltaY": num(),
            "durationMs": recording_duration(), "delayAfterMs": recording_duration()}), &["type", "deltaY"]),
        strict(json!({"type": {"const": "scrollTo"}, "selector": recording_selector(), "x": num(), "y": num(),
            "durationMs": recording_duration(), "delayAfterMs": recording_duration()}), &["type"]),
        strict(json!({"type": {"const": "wheel"}, "deltaX": num(), "deltaY": num(),
            "times": opt_int(Some(1), Some(100)), "intervalMs": recording_duration(),
            "delayAfterMs": recording_duration()}), &["type", "deltaY"]),
        strict(json!({"type": {"const": "drag"},
            "path": {"type": "array", "items": point(), "minItems": 2, "maxItems": 200},
            "durationMs": recording_duration(), "delayAfterMs": recording_duration()}), &["type", "path"]),
        strict(json!({"type": {"const": "waitFor"}, "selector": recording_selector(),
            "state": {"enum": ["attached", "detached", "visible", "hidden"]},
            "timeoutMs": opt_int(Some(1), Some(30_000)), "delayAfterMs": recording_duration()}), &["type", "selector"]),
    ]});
    recording_options => {
        
        strict(json!({
            "viewport": viewport_input(),
            "fps": opt_int(Some(1), Some(60)),
            "jpegQuality": opt_int(Some(1), Some(100)),
            "maxDurationMs": opt_int(Some(1_000), Some(90_000)),
            "settleMs": recording_duration(),
            "showCursor": boolean(),
            "actions": {"type": "array", "items": recording_action(), "maxItems": 500},
        }), &[])
    };
    // Structural half; the three refines live in validate.rs::check_output_path.
    recording_output_path => json!({"type": "string", "minLength": 1, "maxLength": 2_000, "pattern": "\\S"});
}

fn locator_operation() -> Value {
    json!({"enum": ["allTextContents", "click", "count", "dblclick", "downloadMedia", "evaluate",
        "fill", "getAttribute", "innerText", "isEnabled", "isVisible", "press", "selectOption",
        "setChecked", "textContent", "waitFor"]})
}
fn pw_timeout() -> Value { int_pos() }
fn select_option() -> Value {
    let mut s = strict(json!({"value": string(), "label": string(), "index": opt_int(Some(0), None)}), &[]);
    // refine: at least one of value/label/index
    s["anyOf"] = json!([{"required": ["value"]}, {"required": ["label"]}, {"required": ["index"]}]);
    s
}

schema_cache! {
    playwright_action => json!({"oneOf": [
        strict(json!({"name": {"const": "domSnapshot"}}), &["name"]),
        strict(json!({"name": {"const": "elementInfo"}, "x": num(), "y": num(),
            "includeNonInteractable": boolean()}), &["name", "x", "y"]),
        strict(json!({"name": {"const": "elementScreenshot"}, "x": num(), "y": num(),
            "includeNonInteractable": boolean()}), &["name", "x", "y"]),
        strict(json!({"name": {"const": "evaluate"}, "expression": string_min1(),
            "expressionKind": {"enum": ["string", "function"]}, "arg": true, "timeoutMs": pw_timeout()}),
            &["name", "expression", "expressionKind"]),
        strict(json!({"name": {"const": "waitForLoadState"},
            "state": {"enum": ["load", "domcontentloaded", "networkidle"]}, "timeoutMs": pw_timeout()}), &["name"]),
        strict(json!({"name": {"const": "waitForURL"}, "url": string_min1(),
            "waitUntil": {"enum": ["load", "domcontentloaded", "networkidle", "commit"]},
            "timeoutMs": pw_timeout()}), &["name", "url"]),
        strict(json!({"name": {"const": "waitForEvent"},
            "event": {"enum": ["download", "filechooser"]}, "timeoutMs": pw_timeout()}), &["name", "event"]),
        strict(json!({"name": {"const": "downloadPath"}, "downloadId": string_min1(),
            "timeoutMs": pw_timeout()}), &["name", "downloadId"]),
        strict(json!({"name": {"const": "fileChooserSetFiles"}, "fileChooserId": string_min1(),
            "files": {"type": "array", "items": string(), "minItems": 1}, "timeoutMs": pw_timeout()}),
            &["name", "fileChooserId", "files"]),
        strict(json!({"name": {"const": "locator"}, "selector": string_min1(),
            "operation": locator_operation(), "value": true, "arg": true,
            "expression": string_min1(), "expressionKind": {"enum": ["string", "function"]},
            "attribute": string_min1(), "checked": boolean(), "replace": boolean(), "force": boolean(),
            "button": mouse_button(), "modifiers": {"type": "array", "items": key_modifier()},
            "state": {"enum": ["attached", "detached", "visible", "hidden"]},
            "selections": {"type": "array", "items": select_option(), "minItems": 1},
            "timeoutMs": pw_timeout()}), &["name", "selector", "operation"]),
    ]});
}

fn modifiers() -> Value { json!({"type": "array", "items": key_modifier()}) }

// ---- delta 28 bridge extension commands (network watch/blocking/console/cookies/storage/emulation/throttle) ----
fn seq() -> Value { opt_int(Some(0), None) }
fn glob_pattern() -> Value { json!({"type": "string", "minLength": 1, "maxLength": 200, "pattern": "\\S"}) }
fn storage_area() -> Value { json!({"enum": ["local", "session"]}) }
fn same_site() -> Value { json!({"enum": ["Strict", "Lax", "None"]}) }
fn throttle_preset() -> Value { json!({"enum": ["offline", "slow-3g", "fast-3g", "4g", "none"]}) }
fn extension_command_variants() -> Vec<Value> {
    vec![
        strict(json!({"method": {"const": "networkEnable"}, "bodyMaxBytes": opt_int(Some(1), Some(1_048_576)),
            "textTypesOnly": boolean(), "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "networkDisable"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "getNetworkEvents"}, "sinceSeq": seq(), "limit": opt_int(Some(1), Some(500)),
            "urlGlob": glob_pattern(), "httpMethod": string_min1(), "resourceType": string_min1(),
            "tabId": tab_id()}), &["method"]),
        // Domain-pattern semantics live ONLY in the Kotlin WebView matcher
        // (shouldInterceptRequest): a "*.tracker.net" rule deliberately blocks the apex
        // tracker.net too. Rust validates pattern shape here and forwards patterns verbatim.
        // If urlGlob/domain filtering is ever implemented Rust-side (e.g. getNetworkEvents),
        // it MUST mirror the Kotlin apex rule so the two sides cannot drift.
        strict(json!({"method": {"const": "setBlockList"},
            "patterns": {"type": "array", "items": glob_pattern(), "maxItems": 500}, "tabId": tab_id()}),
            &["method", "patterns"]),
        strict(json!({"method": {"const": "getBlockList"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "clearBlockList"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "getConsoleLogs"}, "sinceSeq": seq(), "limit": opt_int(Some(1), Some(1_000)),
            "levels": {"type": "array", "items": {"enum": ["log", "info", "warn", "error", "debug"]}, "minItems": 1},
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "getPageErrors"}, "sinceSeq": seq(), "limit": opt_int(Some(1), Some(1_000)),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "clearConsoleLogs"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "getCookies"}, "url": string_min1(), "domain": string_min1(),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "setCookie"}, "name": string_min1(), "value": string(),
            "url": string_min1(), "domain": string_min1(), "path": string_min1(),
            "expires": {"type": "number"}, "httpOnly": boolean(), "secure": boolean(),
            "sameSite": same_site(), "tabId": tab_id()}), &["method", "name", "value"]),
        strict(json!({"method": {"const": "clearCookies"}, "url": string_min1(), "domain": string_min1(),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "getStorage"}, "area": storage_area(), "origin": string_min1(),
            "tabId": tab_id()}), &["method", "area"]),
        strict(json!({"method": {"const": "setStorageItem"}, "area": storage_area(), "key": string_min1(),
            "value": string(), "tabId": tab_id()}), &["method", "area", "key", "value"]),
        strict(json!({"method": {"const": "removeStorageItem"}, "area": storage_area(), "key": string_min1(),
            "tabId": tab_id()}), &["method", "area", "key"]),
        strict(json!({"method": {"const": "clearStorage"}, "area": storage_area(), "tabId": tab_id()}),
            &["method", "area"]),
        strict(json!({"method": {"const": "exportSession"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "importSession"}, "session": {"type": "object"}, "tabId": tab_id()}),
            &["method", "session"]),
        strict(json!({"method": {"const": "setUserAgent"}, "userAgent": string_min1(), "reset": boolean(),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "setDeviceMetrics"},
            "width": opt_int(Some(320), Some(3840)), "height": opt_int(Some(320), Some(2160)),
            "deviceScaleFactor": {"type": "number", "minimum": 0.5, "maximum": 5},
            "mobile": boolean(), "touch": boolean(), "reset": boolean(), "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "setTouchEmulation"}, "enabled": boolean(), "tabId": tab_id()}),
            &["method", "enabled"]),
        strict(json!({"method": {"const": "setNetworkThrottle"}, "preset": throttle_preset(),
            "offline": boolean(), "latencyMs": opt_int(Some(0), Some(60_000)),
            "downKbps": opt_int(Some(0), None), "upKbps": opt_int(Some(0), None),
            "tabId": tab_id()}), &["method", "preset"]),
        strict(json!({"method": {"const": "getNetworkThrottle"}, "tabId": tab_id()}), &["method"]),
    ]
}

/// Every variant of the BrowserCommand discriminated union (49 methods), strict objects.
fn command_variants() -> Value {
    let mut variants = command_variants_core();
    variants.extend(extension_command_variants());
    Value::Array(variants)
}

fn command_variants_core() -> Vec<Value> {
    vec![
        strict(json!({"method": {"const": "navigate"}, "url": string_min1(), "tabId": tab_id()}), &["method", "url"]),
        strict(json!({"method": {"const": "back"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "forward"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "reload"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "snapshot"}, "maxElements": int_pos(),
            "includeHidden": boolean(), "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "click"}, "ref": string_min1(), "x": num(), "y": num(),
            "button": mouse_button(), "doubleClick": boolean(), "modifiers": modifiers(),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "fill"}, "ref": string_min1(), "value": string(),
            "tabId": tab_id()}), &["method", "ref", "value"]),
        strict(json!({"method": {"const": "type"}, "ref": string_min1(), "text": string(),
            "tabId": tab_id()}), &["method", "text"]),
        strict(json!({"method": {"const": "press"}, "key": string_min1(), "ref": string_min1(),
            "modifiers": modifiers(), "tabId": tab_id()}), &["method", "key"]),
        strict(json!({"method": {"const": "cuaKeypress"},
            "keys": {"type": "array", "items": string_min1(), "minItems": 1},
            "tabId": tab_id()}), &["method", "keys"]),
        strict(json!({"method": {"const": "scroll"}, "ref": string_min1(), "x": num(), "y": num(),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "cuaScroll"}, "x": num(), "y": num(), "scrollX": num(),
            "scrollY": num(), "modifiers": modifiers(), "tabId": tab_id()}),
            &["method", "x", "y", "scrollX", "scrollY"]),
        strict(json!({"method": {"const": "domCuaScroll"}, "nodeId": string_min1(), "scrollX": num(),
            "scrollY": num(), "tabId": tab_id()}), &["method", "scrollX", "scrollY"]),
        strict(json!({"method": {"const": "screenshot"}, "ref": string_min1(), "fullPage": boolean(),
            "clip": strict(json!({"x": num(), "y": num(),
                "width": {"type": "number", "exclusiveMinimum": 0},
                "height": {"type": "number", "exclusiveMinimum": 0}}), &["x", "y", "width", "height"]),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "getState"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "hover"}, "ref": string_min1(), "x": num(), "y": num(),
            "modifiers": modifiers(), "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "select"}, "ref": string_min1(),
            "values": {"type": "array", "items": string(), "minItems": 1}, "tabId": tab_id()}),
            &["method", "ref", "values"]),
        strict(json!({"method": {"const": "check"}, "ref": string_min1(), "checked": boolean(),
            "tabId": tab_id()}), &["method", "ref"]),
        strict(json!({"method": {"const": "drag"}, "fromRef": string_min1(), "toRef": string_min1(),
            "from": point(), "to": point(), "modifiers": modifiers(), "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "cuaDrag"},
            "path": {"type": "array", "items": point(), "minItems": 1}, "modifiers": modifiers(),
            "tabId": tab_id()}), &["method", "path"]),
        strict(json!({"method": {"const": "elementInfo"}, "x": num(), "y": num(), "tabId": tab_id()}),
            &["method", "x", "y"]),
        strict(json!({"method": {"const": "evaluate"}, "expression": string_min1(), "tabId": tab_id()}),
            &["method", "expression"]),
        strict(json!({"method": {"const": "getDialog"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "handleDialog"}, "accept": boolean(),
            "promptText": string(), "tabId": tab_id()}), &["method", "accept"]),
        strict(json!({"method": {"const": "waitFor"}, "selector": string_min1(), "text": string_min1(),
            "textGone": string_min1(), "timeoutMs": int_pos(), "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "playwrightWaitForTimeout"},
            "timeoutMs": opt_int(Some(0), None), "tabId": tab_id()}), &["method", "timeoutMs"]),
        strict(json!({"method": {"const": "playwright"}, "action": playwright_action(),
            "tabId": tab_id()}), &["method", "action"]),
        strict(json!({"method": {"const": "capabilities"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "browserVisibilityGet"}}), &["method"]),
        strict(json!({"method": {"const": "browserVisibilitySet"}, "visible": boolean()}),
            &["method", "visible"]),
        strict(json!({"method": {"const": "browserViewportSet"},
            "width": opt_int(Some(320), Some(3840)), "height": opt_int(Some(320), Some(2160)),
            "tabId": tab_id()}), &["method", "width", "height"]),
        strict(json!({"method": {"const": "browserViewportReset"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "recordingStart"}, "options": recording_options(),
            "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "recordingStatus"}, "recordingId": trimmed_min1(),
            "outputPath": recording_output_path(), "tabId": tab_id()}), &["method", "recordingId"]),
        strict(json!({"method": {"const": "recordingCancel"}, "recordingId": trimmed_min1(),
            "tabId": tab_id()}), &["method", "recordingId"]),
        strict(json!({"method": {"const": "activateTab"}, "tabId": string_min1()}), &["method", "tabId"]),
        strict(json!({"method": {"const": "newTab"}}), &["method"]),
        strict(json!({"method": {"const": "listUserTabs"}}), &["method"]),
        strict(json!({"method": {"const": "claimTab"}, "tabId": string_min1()}), &["method", "tabId"]),
        strict(json!({"method": {"const": "finalizeTabs"},
            "keep": {"type": "array", "items": strict(json!({"tabId": string_min1(),
                "status": {"enum": ["handoff", "deliverable"]}}), &["tabId", "status"])}}),
            &["method", "keep"]),
        strict(json!({"method": {"const": "markDeliverable"}, "tabId": string_min1()}), &["method", "tabId"]),
        strict(json!({"method": {"const": "markHandoff"}, "tabId": string_min1()}), &["method", "tabId"]),
        strict(json!({"method": {"const": "nameSession"}, "name": trimmed_min1()}), &["method", "name"]),
        strict(json!({"method": {"const": "finalize"}, "tabId": tab_id(), "deliverable": boolean()}),
            &["method"]),
        strict(json!({"method": {"const": "turnEnded"}, "turnId": string_min1()}), &["method"]),
        strict(json!({"method": {"const": "closeSession"}, "closeTabs": boolean()}), &["method"]),
        strict(json!({"method": {"const": "cancelRequest"}, "requestId": string_min1()}),
            &["method", "requestId"]),
        strict(json!({"method": {"const": "close"}, "tabId": tab_id()}), &["method"]),
        strict(json!({"method": {"const": "list"}}), &["method"]),
    ]
}

schema_cache! {
    command => json!({"oneOf": command_variants()});
    command_context => strict(json!({
        "workspaceKey": string_min1(), "sessionId": string_min1(), "tabId": string_min1(),
        "requestId": string_min1(), "clientMode": client_mode(),
    }), &["workspaceKey", "sessionId", "requestId", "clientMode"]);
    element_rect => strict(json!({"x": num(), "y": num(), "width": num(), "height": num()}),
        &["x", "y", "width", "height"]);
    snapshot_element => strict(json!({
        "ref": string_min1(), "tag": string(), "role": string(), "name": string(), "text": string(),
        "value": string(), "disabled": boolean(), "checked": boolean(), "selector": string(),
        "xpath": string(), "rect": element_rect(), "inViewport": boolean(),
        "parentRef": string(), "framePath": string(),
        "attributes": {"type": "object", "additionalProperties": {"type": "string"}},
    }), &["ref", "tag", "selector", "xpath", "rect", "inViewport"]);
    snapshot_dom_node => strict(json!({
        "tag": string(), "depth": opt_int(Some(0), None), "inViewport": boolean(),
        "ref": string_min1(), "role": string(), "name": string(), "text": string(),
        "attributes": {"type": "object", "additionalProperties": {"type": "string"}},
    }), &["tag", "depth", "inViewport"]);
    snapshot => strict(json!({
        "url": string(), "title": string(),
        "dom": {"type": "array", "items": snapshot_dom_node()},
        "domTruncated": boolean(),
        "elements": {"type": "array", "items": snapshot_element()},
        "truncated": boolean(),
    }), &["url", "title", "elements", "truncated"]);
    capability_descriptor => strict(json!({"id": trimmed_min1(), "description": trimmed_min1()}),
        &["id", "description"]);
    backend_descriptor => strict(json!({
        "id": trimmed_min1(), "generation": opt_int(Some(0), None), "type": backend_type(),
        "name": trimmed_min1(),
        "capabilities": strict(json!({
            "browser": {"type": "array", "items": capability_descriptor()},
            "tab": {"type": "array", "items": capability_descriptor()},
        }), &[]),
        "apiSupportOverrides": {"type": "object", "additionalProperties": {"type": "boolean"}},
        "metadata": {"type": "object", "additionalProperties": {"type": "string"}},
    }), &["id", "type", "name", "capabilities"]);
    discovery_context => strict(json!({
        "requestId": trimmed_min1(), "workspaceKey": trimmed_min1(), "workspacePath": trimmed_min1(),
        "workspaceIdentity": trimmed_min1(), "remoteSessionId": trimmed_min1(),
        "sessionId": trimmed_min1(), "turnId": trimmed_min1(), "clientMode": client_mode(),
        "sessionContext": session_context_kind(),
    }), &["requestId", "workspaceKey", "workspacePath", "sessionId", "clientMode", "sessionContext"]);
    session_context => strict(json!({
        "requestId": trimmed_min1(), "workspaceKey": trimmed_min1(), "workspacePath": trimmed_min1(),
        "workspaceIdentity": trimmed_min1(), "remoteSessionId": trimmed_min1(),
        "sessionId": trimmed_min1(), "turnId": trimmed_min1(), "clientMode": client_mode(),
        "sessionContext": session_context_kind(),
        "browserId": trimmed_min1(), "browserGeneration": opt_int(Some(0), None),
    }), &["requestId", "workspaceKey", "workspacePath", "sessionId", "clientMode", "sessionContext",
        "browserId", "browserGeneration"]);
    backend_list_result => strict(
        json!({"browsers": {"type": "array", "items": backend_descriptor()}}), &["browsers"]);
    tab_summary => strict(json!({
        "tabId": string(), "url": string(), "title": string(), "viewport": viewport_size(),
        "active": boolean(), "lifecycle": {"enum": ["active", "deliverable", "handoff"]},
    }), &["tabId", "url", "title", "viewport"]);
    user_tab_info => strict(json!({
        "id": string_min1(), "lastOpened": string(), "tabGroup": string(), "title": string(),
        "url": string(),
    }), &["id"]);
    dialog => strict(json!({
        "type": {"enum": ["alert", "confirm", "prompt", "beforeunload"]}, "message": string(),
        "defaultPrompt": string(),
    }), &["type", "message"]);
    response_meta => strict(json!({
        "browserUse": {"const": true}, "backendType": backend_type(), "browserId": string_min1(),
        "browserGeneration": opt_int(Some(0), None),
        "openTabIds": {"type": "array", "items": string()}, "tabId": string(),
        "currentUrl": string(), "lifecycle": {"enum": ["active", "deliverable", "handoff", "closed"]},
    }), &["browserUse", "backendType", "browserId", "browserGeneration", "openTabIds"]);
    recording_artifact => strict(json!({
        "path": string_min1(), "mimeType": {"const": "video/webm"}, "width": int_pos(),
        "height": int_pos(), "fps": {"type": "number", "exclusiveMinimum": 0},
        "durationMs": {"type": "number", "minimum": 0},
        "frameCount": opt_int(Some(0), None),
    }), &["path", "mimeType", "width", "height", "fps", "durationMs", "frameCount"]);
    recording_job => strict(json!({
        "id": string_min1(),
        "status": {"enum": ["running", "completed", "failed", "cancelled"]},
        "phase": {"enum": ["preparing", "capturing", "finalizing", "completed", "failed", "cancelled"]},
        "progress": {"type": "number", "minimum": 0, "maximum": 1},
        "startedAt": {"type": "number", "minimum": 0}, "updatedAt": {"type": "number", "minimum": 0},
        "artifact": recording_artifact(), "error": string(),
    }), &["id", "status", "phase", "progress", "startedAt", "updatedAt"]);
    command_result => strict(json!({
        "ok": boolean(),
        "state": page_state(),
        "snapshot": snapshot(),
        "image": strict(json!({"base64": string(), "mimeType": {"const": "image/png"}}),
            &["base64", "mimeType"]),
        "tabs": {"type": "array", "items": tab_summary()},
        "userTabs": {"type": "array", "items": user_tab_info()},
        "tab": tab_summary(),
        "value": true,
        "element": snapshot_element(),
        "dialog": {"anyOf": [dialog(), {"type": "null"}]},
        "recording": recording_job(),
        // delta 28 payloads (free-form; the shell/Kotlin side owns the exact element shapes)
        "events": {"type": "array"}, "entries": {"type": "array"}, "cookies": {"type": "array"},
        "patterns": {"type": "array", "items": string()}, "storage": {"type": "object"},
        "session": {"type": "object"}, "throttle": {"type": "object"}, "emulation": {"type": "object"},
        "timing": {"type": "array"}, "bodiesCaptured": boolean(), "storageApplied": boolean(), "note": string(),
        "nextSeq": opt_int(Some(0), None), "dropped": opt_int(Some(0), None),
        "blockedCount": opt_int(Some(0), None),
        "error": strict(json!({"code": error_code(), "message": string(),
            "sideEffect": {"enum": ["none", "uncertain"]}}), &["code", "message"]),
        "meta": response_meta(),
        "elapsedMs": {"type": "number", "minimum": 0},
    }), &["ok", "elapsedMs"]);
}

const UUID_PATTERN: &str = "(?i)^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$";

fn broker_request_base() -> Value {
    json!({
        "id": {"type": "string", "pattern": UUID_PATTERN},
        "runtimeScope": {"enum": ["main", "subagent"]},
        "token": {"type": "string", "minLength": 32},
        "sessionId": trimmed_min1(),
        "turnId": trimmed_min1(),
        "trace": strict(json!({"traceId": trimmed_min1(), "spanId": trimmed_min1(),
            "parentSpanId": trimmed_min1()}), &["traceId"]),
    })
}

schema_cache! {
    broker_request => {
        let base = broker_request_base();
        let mut list_props = base.clone();
        list_props["op"] = json!({"const": "list"});
        let mut exec_props = base;
        exec_props["op"] = json!({"const": "execute"});
        exec_props["browserId"] = trimmed_min1();
        exec_props["browserGeneration"] = opt_int(Some(0), None);
        exec_props["command"] = command().clone();
        json!({"oneOf": [
            strict(list_props, &["id", "runtimeScope", "token", "sessionId", "op"]),
            strict(exec_props, &["id", "runtimeScope", "token", "sessionId", "op",
                "browserId", "browserGeneration", "command"]),
        ]})
    };
    broker_response => json!({"oneOf": [
        strict(json!({"id": {"type": "string", "pattern": UUID_PATTERN}, "ok": {"const": true},
            "browsers": {"type": "array", "items": backend_descriptor()},
            "result": command_result()}), &["id", "ok"]),
        strict(json!({"id": {"type": "string", "pattern": UUID_PATTERN}, "ok": {"const": false},
            "error": string_min1()}), &["id", "ok", "error"]),
    ]});
}
