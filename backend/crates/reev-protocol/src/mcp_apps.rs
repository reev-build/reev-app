//! MCP Apps protocol contract (shared/src/mcp-apps/): constants, tool `_meta` UI
//! normalization, sandbox handle payloads, CSP/permission helpers, resource MIME
//! allowlist, projection schemas. Pure domain, zero IO; the `ui/*` wire protocol is
//! the official ext-apps SDK's, this module keeps only ZCode's extension keys and
//! limits. appTools.ts (app-provided tools over the UI bridge) is intentionally
//! dropped: desktop renderer surface, out of the backend track.
use serde_json::{json, Map, Value};

pub const MCP_APPS_EXTENSION_ID: &str = "io.modelcontextprotocol/ui";
pub const MCP_APPS_RESOURCE_MIME_TYPE: &str = "text/html;profile=mcp-app";
/// Deprecated flat `_meta["ui/resourceUri"]`; hosts MUST still accept it.
pub const MCP_APPS_LEGACY_RESOURCE_URI_META_KEY: &str = "ui/resourceUri";
pub const MCP_APPS_HOST_NAME: &str = "zcode";
pub const MCP_APPS_HOST_VERSION: &str = "1";
pub const MCP_APPS_HANDSHAKE_TIMEOUT_MS: u64 = 15_000;
pub const MCP_APPS_TEARDOWN_TIMEOUT_MS: u64 = 500;
pub const MCP_APPS_DEFAULT_TOOL_VISIBILITY: [&str; 2] = ["model", "app"];
/// Resource-level `_meta["zcode/csp"]`: only these boolean keys relax the default CSP.
pub const MCP_APPS_CSP_RELAXATION_META_KEY: &str = "zcode/csp";
pub const MCP_APPS_CSP_RELAXATION_FLAGS: [&str; 2] = ["unsafeEval", "wasmUnsafeEval"];
/// Declarable browser permissions (spec draft UIResourceMeta.permissions), in
/// normalized order; undeclared permissions are always denied.
pub const MCP_APPS_RESOURCE_PERMISSIONS: [&str; 4] =
    ["camera", "microphone", "geolocation", "clipboardWrite"];
pub const MCP_APPS_SURFACE_ID_MAX_CHARS: usize = 128;
pub const MCP_APPS_UI_RESOURCE_SCHEME: &str = "ui://";
pub const MCP_APPS_RESOURCE_URI_MAX_CHARS: usize = 2048;
pub const MCP_APPS_STRUCTURED_CONTENT_MAX_BYTES: usize = 64 * 1024;
pub const MCP_APPS_WIDGET_META_MAX_BYTES: usize = 16 * 1024;
pub const MCP_APPS_CONTENT_MAX_BYTES: usize = 32 * 1024;
pub const MCP_APPS_TRUNCATED_META_KEY: &str = "zcode/truncated";
pub const MCP_APPS_HTML_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const MCP_APPS_HTML_MIME_TYPES: [&str; 2] = [MCP_APPS_RESOURCE_MIME_TYPE, "text/html"];
pub const MCP_APPS_IMAGE_MIME_TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];
pub const MCP_APPS_IMAGE_MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MCP_APPS_UI_READ_RESOURCE_MAX_BYTES: usize = 8 * 1024 * 1024;
/// Entries ending in `/` are prefix matches; others exact (params and case ignored).
pub const MCP_APPS_UI_READ_RESOURCE_MIME_ALLOWLIST: [&str; 54] = [
    "text/",
    "application/json",
    "application/xml",
    "application/yaml",
    "application/x-yaml",
    "application/pdf",
    "application/rtf",
    "application/msword",
    "application/vnd.ms-excel",
    "application/vnd.ms-powerpoint",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.oasis.opendocument.text",
    "application/vnd.oasis.opendocument.spreadsheet",
    "application/vnd.oasis.opendocument.presentation",
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/svg+xml",
    "image/gif",
    "image/avif",
    "image/bmp",
    "image/tiff",
    "image/x-icon",
    "image/vnd.microsoft.icon",
    "image/heic",
    "image/heif",
    "audio/mpeg",
    "audio/mp4",
    "audio/ogg",
    "audio/wav",
    "audio/x-wav",
    "audio/webm",
    "audio/aac",
    "audio/flac",
    "video/mp4",
    "video/webm",
    "video/ogg",
    "video/quicktime",
    "video/mpeg",
    "application/zip",
    "application/gzip",
    "application/x-gzip",
    "application/x-tar",
    "application/x-7z-compressed",
    "application/vnd.rar",
    "font/woff",
    "font/woff2",
    "font/ttf",
    "font/otf",
    "model/gltf+json",
    "model/gltf-binary",
    "application/octet-stream",
];
/// `hostCapabilities.experimental` keys for ZCode extensions (official SDK zod strips
/// unknown capability keys outside the standard set; extensions live in experimental).
pub const MCP_APPS_WIDGET_STATE_EXPERIMENTAL_KEY: &str = "zcode/widgetState";
pub const MCP_APPS_RESOURCE_SUBSCRIBE_EXPERIMENTAL_KEY: &str = "zcode/resourceSubscribe";
pub const MCP_APPS_SURFACE_EXPERIMENTAL_KEY: &str = "zcode/surface";
pub const MCP_APPS_SET_WIDGET_STATE_METHOD: &str = "ui/set-widget-state";
/// DOM CustomEvent name for host -> guest in-page delivery of ui/* messages when the shell
/// injects its own bridge into the guest WebView. Stock @mcp-ui guests use postMessage; an
/// injected bridge MUST re-dispatch those messages as `CustomEvent(MCP_APPS_UI_DOM_EVENT,
/// {detail})` on the guest window, and forward guest postMessage calls back to the host.
pub const MCP_APPS_UI_DOM_EVENT: &str = "reev:ui-message";
pub const MCP_APPS_WIDGET_STATE_CONTEXT_KEY: &str = "zcode/widgetState";
pub const PLUGIN_SANDBOX_PORT_NAME: &str = "plugin-sandbox-rpc";
pub const MCP_APPS_DOWNLOAD_FILE_MAX_ITEMS: usize = 16;
pub const MCP_APPS_DOWNLOAD_FILE_MAX_BYTES: usize = 50 * 1024 * 1024;

fn iframe_allow_token(permission: &str) -> Option<&'static str> {
    Some(match permission {
        "camera" => "camera",
        "microphone" => "microphone",
        "geolocation" => "geolocation",
        "clipboardWrite" => "clipboard-write",
        _ => return None,
    })
}

/// Agent-side `initialize` capability fragment declaring the ui extension
/// (buildMcpAppsClientCapabilities). Without it, spec-following servers only
/// register plain-text tools.
pub fn build_mcp_apps_client_capabilities() -> Value {
    json!({"extensions": {MCP_APPS_EXTENSION_ID: {"mimeTypes": [MCP_APPS_RESOURCE_MIME_TYPE]}}})
}

/// Host `experimental` fragment declaring supported `zcode/csp` relaxation flags.
pub fn build_mcp_apps_csp_experimental_capability() -> Value {
    json!({MCP_APPS_CSP_RELAXATION_META_KEY: {"flags": MCP_APPS_CSP_RELAXATION_FLAGS}})
}

/// Spec-shaped iframe `allow` attribute (`"camera; clipboard-write"`); empty when no
/// permissions are declared (buildMcpAppsIframeAllow, same order as the allowlist).
pub fn build_mcp_apps_iframe_allow(permissions: &[String]) -> String {
    MCP_APPS_RESOURCE_PERMISSIONS
        .iter()
        .filter(|p| permissions.iter().any(|x| x.as_str() == **p))
        .filter_map(|p| iframe_allow_token(p))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Sandbox scope: tool cards by toolCallId, panels by surfaceId
/// (buildPluginSandboxScopeId).
pub fn build_plugin_sandbox_scope_id_tool(tool_call_id: &str) -> String {
    format!("tool:{tool_call_id}")
}
pub fn build_plugin_sandbox_scope_id_surface(surface_id: &str) -> String {
    format!("surface:{surface_id}")
}

pub fn is_mcp_apps_ui_read_resource_mime_allowed(mime_type: &str) -> bool {
    let essence = mime_type.split(';').next().unwrap_or("").trim().to_lowercase();
    if essence.is_empty() {
        return false;
    }
    MCP_APPS_UI_READ_RESOURCE_MIME_ALLOWLIST
        .iter()
        .any(|entry| entry.ends_with('/') && essence.starts_with(entry) || essence == *entry)
}

/// Join text content blocks with `\n`; non-text blocks skipped (concatMcpAppsTextContent).
pub fn concat_mcp_apps_text_content(content: &[Value]) -> String {
    content
        .iter()
        .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
        .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// tool `_meta` normalization (toolMeta.ts)

fn as_obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}

/// `_meta.ui.visibility`, default `["model","app"]`; independent of resourceUri so
/// data-only tools stay visible to the model (readMcpToolVisibility).
pub fn read_mcp_tool_visibility(meta: &Value) -> Vec<String> {
    read_visibility(as_obj(meta).and_then(|m| m.get("ui")).and_then(as_obj).and_then(|u| u.get("visibility")))
}

fn read_visibility(value: Option<&Value>) -> Vec<String> {
    let filtered: Vec<String> = value
        .and_then(|v| v.as_array())
        .map(|a| {
            let mut out: Vec<String> = vec![];
            for item in a {
                if let Some(s) = item.as_str() {
                    if (s == "model" || s == "app") && !out.iter().any(|x| x == s) {
                        out.push(s.to_string());
                    }
                }
            }
            out
        })
        .unwrap_or_default();
    if filtered.is_empty() {
        MCP_APPS_DEFAULT_TOOL_VISIBILITY.iter().map(|s| s.to_string()).collect()
    } else {
        filtered
    }
}

fn read_resource_uri(value: Option<&Value>) -> Option<String> {
    let s = value?.as_str()?.trim();
    if !s.starts_with(MCP_APPS_UI_RESOURCE_SCHEME) || s.chars().count() > MCP_APPS_RESOURCE_URI_MAX_CHARS {
        return None;
    }
    Some(s.to_string())
}

fn read_display_mode(value: Option<&Value>) -> Option<&str> {
    match value?.as_str()? {
        "inline" | "fullscreen" | "pip" => value?.as_str(),
        _ => None,
    }
}

fn read_bool(value: Option<&Value>) -> Option<bool> {
    value?.as_bool()
}

fn read_positive_int(value: Option<&Value>) -> Option<u64> {
    let n = value?.as_f64()?;
    (n.is_finite() && n > 0.0).then(|| n.round() as u64)
}

/// Panel id: length and charset limited (`^[A-Za-z0-9][A-Za-z0-9_.-]*$`); invalid is
/// dropped, not an error (readSurfaceId).
pub fn read_surface_id(value: &Value) -> Option<String> {
    let t = value.as_str()?.trim();
    let mut chars = t.chars();
    let valid = !t.is_empty()
        && t.chars().count() <= MCP_APPS_SURFACE_ID_MAX_CHARS
        && chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    valid.then(|| t.to_string())
}

/// Validate one CSP allowlist origin, returning the normalized origin (port kept).
/// https:/wss: any host; http:/ws: only hostname exactly `127.0.0.1` (no `localhost`,
/// no `[::1]`); credentials, query, hash and non-root paths rejected (normalizeCspOrigin).
pub fn normalize_csp_origin(value: &Value) -> Option<String> {
    let raw = value.as_str()?.trim();
    let (scheme, rest) = raw.split_once("://")?;
    let secure = scheme == "https" || scheme == "wss";
    let authority_end = rest.find(|c: char| c == '/' || c == '?' || c == '#').unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = authority.split(':').next()?;
    let loopback = (scheme == "http" || scheme == "ws") && host == "127.0.0.1";
    if !secure && !loopback {
        return None;
    }
    if !tail.is_empty() && tail != "/" {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

fn read_origin_list(value: Option<&Value>) -> Option<Vec<String>> {
    let a = value?.as_array()?;
    let mut out: Vec<String> = vec![];
    for v in a {
        if let Some(o) = normalize_csp_origin(v) {
            if !out.contains(&o) {
                out.push(o);
            }
        }
    }
    Some(out)
}

/// Four domain lists read independently; `openai/widgetCSP` accepts camelCase and
/// snake_case (readCsp).
fn read_csp(modern: Option<&Map<String, Value>>, legacy: Option<&Map<String, Value>>) -> Option<Value> {
    let pick = |camel: &str, snake: &str| {
        read_origin_list(modern.and_then(|m| m.get(camel)))
            .or_else(|| read_origin_list(legacy.and_then(|m| m.get(camel))))
            .or_else(|| read_origin_list(legacy.and_then(|m| m.get(snake))))
    };
    let connect = pick("connectDomains", "connect_domains");
    let resource = pick("resourceDomains", "resource_domains");
    let frame = pick("frameDomains", "frame_domains");
    let base_uri = pick("baseUriDomains", "base_uri_domains");
    if connect.is_none() && resource.is_none() && frame.is_none() && base_uri.is_none() {
        return None;
    }
    let mut csp = Map::new();
    if let Some(v) = connect {
        csp.insert("connectDomains".into(), json!(v));
    }
    if let Some(v) = resource {
        csp.insert("resourceDomains".into(), json!(v));
    }
    if let Some(v) = frame {
        csp.insert("frameDomains".into(), json!(v));
    }
    if let Some(v) = base_uri {
        csp.insert("baseUriDomains".into(), json!(v));
    }
    Some(Value::Object(csp))
}

/// Tool `_meta` → UI descriptor (normalizeMcpToolUiMeta). resourceUri priority:
/// `_meta.ui.resourceUri` → deprecated flat `ui/resourceUri` → `openai/outputTemplate`;
/// any invalid field is dropped individually, but an invalid resourceUri voids the
/// whole descriptor (visibility is still readable via read_mcp_tool_visibility).
pub fn normalize_mcp_tool_ui_meta(meta: &Value) -> Option<Value> {
    let root = as_obj(meta)?;
    let ui = root.get("ui").and_then(as_obj);
    let resource_uri = read_resource_uri(ui.and_then(|u| u.get("resourceUri")))
        .or_else(|| read_resource_uri(root.get(MCP_APPS_LEGACY_RESOURCE_URI_META_KEY)))
        .or_else(|| read_resource_uri(root.get("openai/outputTemplate")))?;
    let mut d = Map::new();
    d.insert("resourceUri".into(), json!(resource_uri));
    d.insert("visibility".into(), json!(read_visibility(ui.and_then(|u| u.get("visibility")))));
    if let Some(m) = read_display_mode(
        root.get("openai/ui").and_then(as_obj).and_then(|o| o.get("preferredModelDisplayMode")),
    ) {
        d.insert("preferredDisplayMode".into(), json!(m));
    }
    if let Some(csp) = read_csp(
        ui.and_then(|u| u.get("csp")).and_then(as_obj),
        root.get("openai/widgetCSP").and_then(as_obj),
    ) {
        d.insert("csp".into(), csp);
    }
    if let Some(b) = read_bool(ui.and_then(|u| u.get("prefersBorder")))
        .or_else(|| read_bool(root.get("openai/widgetPrefersBorder")))
    {
        d.insert("prefersBorder".into(), json!(b));
    }
    if let Some(s) = ui.and_then(|u| u.get("surface")).and_then(read_surface_id) {
        d.insert("surface".into(), json!(s));
    }
    if let Some(b) = read_bool(ui.and_then(|u| u.get("showInline")))
        .or_else(|| read_bool(root.get("openai/widgetShowCodexWidgetInline")))
    {
        d.insert("showInline".into(), json!(b));
    }
    Some(Value::Object(d))
}

/// `_meta.ui.permissions`: only the four spec keys with object values; unknown keys
/// dropped; fixed allowlist order (normalizeMcpAppResourcePermissions).
pub fn normalize_mcp_app_resource_permissions(value: &Value) -> Vec<String> {
    let Some(root) = as_obj(value) else { return vec![] };
    MCP_APPS_RESOURCE_PERMISSIONS
        .iter()
        .filter(|k| root.get(**k).is_some_and(|v| v.is_object()))
        .map(|k| k.to_string())
        .collect()
}

/// Resource-level `_meta["zcode/csp"]`: only known boolean keys with value `true`
/// survive; null when nothing is declared (normalizeMcpAppCspRelaxations).
pub fn normalize_mcp_app_csp_relaxations(meta: &Value) -> Option<Value> {
    let root = as_obj(meta)?.get(MCP_APPS_CSP_RELAXATION_META_KEY).and_then(as_obj)?;
    let mut out = Map::new();
    for flag in MCP_APPS_CSP_RELAXATION_FLAGS {
        if root.get(flag).and_then(|v| v.as_bool()) == Some(true) {
            out.insert(flag.to_string(), json!(true));
        }
    }
    (!out.is_empty()).then(|| Value::Object(out))
}

/// A `ui://` HTML resource's own `_meta` (normalizeMcpAppResourceMeta); null when
/// nothing is declared.
pub fn normalize_mcp_app_resource_meta(meta: &Value) -> Option<Value> {
    let root = as_obj(meta)?;
    let ui = root.get("ui").and_then(as_obj);
    let mut out = Map::new();
    if let Some(csp) = read_csp(
        ui.and_then(|u| u.get("csp")).and_then(as_obj),
        root.get("openai/widgetCSP").and_then(as_obj),
    ) {
        out.insert("csp".into(), csp);
    }
    if let Some(b) = read_bool(ui.and_then(|u| u.get("prefersBorder")))
        .or_else(|| read_bool(root.get("openai/widgetPrefersBorder")))
    {
        out.insert("prefersBorder".into(), json!(b));
    }
    if let Some(n) = read_positive_int(root.get("openai/widgetHeightHint")) {
        out.insert("heightHint".into(), json!(n));
    }
    if let Some(n) = read_positive_int(root.get("openai/widgetMinFrameHeight")) {
        out.insert("minFrameHeight".into(), json!(n));
    }
    if let Some(b) = read_bool(ui.and_then(|u| u.get("showInline")))
        .or_else(|| read_bool(root.get("openai/widgetShowCodexWidgetInline")))
    {
        out.insert("showInline".into(), json!(b));
    }
    if let Some(r) = normalize_mcp_app_csp_relaxations(meta) {
        out.insert("cspRelaxations".into(), r);
    }
    let permissions = ui
        .and_then(|u| u.get("permissions"))
        .map(normalize_mcp_app_resource_permissions)
        .unwrap_or_default();
    if !permissions.is_empty() {
        out.insert("permissions".into(), json!(permissions));
    }
    (!out.is_empty()).then(|| Value::Object(out))
}

// ---------------------------------------------------------------------------
// Runtime validation mirrors of the zod schemas (schemas.ts / instance.ts).

fn strict_keys<'a>(o: &'a Map<String, Value>, allowed: &[&str]) -> bool {
    o.keys().all(|k| allowed.contains(&k.as_str()))
}

fn valid_csp(v: &Value) -> bool {
    let Some(o) = as_obj(v) else { return false };
    strict_keys(o, &["connectDomains", "resourceDomains", "frameDomains", "baseUriDomains"])
        && ["connectDomains", "resourceDomains", "frameDomains", "baseUriDomains"]
            .iter()
            .all(|k| {
                o.get(*k).is_none_or(|a| {
                    a.as_array().is_some_and(|a| {
                        a.iter().all(|s| {
                            s.as_str().is_some_and(|s| !s.is_empty() && s.chars().count() <= 512)
                        })
                    })
                })
            })
}

/// mcpAppInstanceSchema: strict {runtimeId, generation int>0, appIdentity 64-hex, token}.
pub fn valid_mcp_app_instance(v: &Value) -> bool {
    let Some(o) = as_obj(v) else { return false };
    strict_keys(o, &["runtimeId", "generation", "appIdentity", "token"])
        && o.get("runtimeId").and_then(|s| s.as_str()).is_some_and(|s| !s.is_empty())
        && o.get("token").and_then(|s| s.as_str()).is_some_and(|s| !s.is_empty())
        && o.get("generation").and_then(|n| n.as_i64()).is_some_and(|n| n > 0)
        && o.get("appIdentity").and_then(|s| s.as_str()).is_some_and(|s| {
            s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        })
}

/// mcpToolUiDescriptorSchema (strict).
pub fn valid_mcp_tool_ui_descriptor(v: &Value) -> bool {
    let Some(o) = as_obj(v) else { return false };
    strict_keys(
        o,
        &["resourceUri", "visibility", "preferredDisplayMode", "csp", "prefersBorder", "surface", "showInline"],
    ) && o
        .get("resourceUri")
        .and_then(|s| s.as_str())
        .is_some_and(|s| !s.is_empty() && s.chars().count() <= MCP_APPS_RESOURCE_URI_MAX_CHARS)
        && o.get("visibility").is_none_or(|a| {
            a.as_array().is_some_and(|a| {
                a.iter().all(|x| x.as_str().is_some_and(|s| s == "model" || s == "app"))
            })
        })
        && o.get("preferredDisplayMode").is_none_or(|m| {
            m.as_str().is_some_and(|s| s == "inline" || s == "fullscreen" || s == "pip")
        })
        && o.get("csp").is_none_or(valid_csp)
        && o.get("prefersBorder").is_none_or(|b| b.is_boolean())
        && o.get("surface").is_none_or(|s| read_surface_id(s).is_some())
        && o.get("showInline").is_none_or(|b| b.is_boolean())
}

/// mcpToolDisplayUiSchema (strict; size caps are UTF-8 byte bounds enforced by the
/// agent, char count here is the backstop since chars ≤ bytes).
pub fn valid_mcp_tool_display_ui(v: &Value) -> bool {
    let Some(o) = as_obj(v) else { return false };
    strict_keys(
        o,
        &[
            "pluginId", "resourceUri", "preferredDisplayMode", "prefersBorder", "csp",
            "structuredContent", "widgetMeta", "content", "truncated", "truncatedBytes",
            "isError", "showInline", "surface",
        ],
    ) && o
        .get("pluginId")
        .and_then(|s| s.as_str())
        .is_some_and(|s| !s.is_empty() && s.chars().count() <= 256)
        && o
            .get("resourceUri")
            .and_then(|s| s.as_str())
            .is_some_and(|s| !s.is_empty() && s.chars().count() <= MCP_APPS_RESOURCE_URI_MAX_CHARS)
        && o.get("preferredDisplayMode").is_none_or(|m| {
            m.as_str().is_some_and(|s| s == "inline" || s == "fullscreen" || s == "pip")
        })
        && o.get("prefersBorder").is_none_or(|b| b.is_boolean())
        && o.get("csp").is_none_or(valid_csp)
        && o.get("structuredContent").is_none_or(|s| {
            s.as_str().is_some_and(|s| s.chars().count() <= MCP_APPS_STRUCTURED_CONTENT_MAX_BYTES)
        })
        && o.get("widgetMeta").is_none_or(|s| {
            s.as_str().is_some_and(|s| s.chars().count() <= MCP_APPS_WIDGET_META_MAX_BYTES)
        })
        && o.get("content").is_none_or(|s| {
            s.as_str().is_some_and(|s| s.chars().count() <= MCP_APPS_CONTENT_MAX_BYTES)
        })
        && o.get("truncated").is_none_or(|b| b.is_boolean())
        && o.get("truncatedBytes").is_none_or(|n| n.as_i64().is_some_and(|n| n >= 0))
        && o.get("isError").is_none_or(|b| b.as_bool() == Some(true))
        && o.get("showInline").is_none_or(|b| b.as_bool() == Some(true))
        && o.get("surface").is_none_or(|s| read_surface_id(s).is_some())
}

/// pluginUiToolResultNotificationSchema (strict; ui must not be an error snapshot).
pub fn valid_plugin_ui_tool_result_notification(v: &Value) -> bool {
    let Some(o) = as_obj(v) else { return false };
    strict_keys(o, &["sessionId", "toolCallId", "serverName", "ui", "input"])
        && o.get("sessionId").and_then(|s| s.as_str()).is_some_and(|s| !s.is_empty())
        && o.get("toolCallId").and_then(|s| s.as_str()).is_some_and(|s| !s.is_empty())
        && o.get("serverName").and_then(|s| s.as_str()).is_some_and(|s| !s.is_empty())
        && o.get("ui").is_some_and(|u| valid_mcp_tool_display_ui(u) && u.get("isError").is_none())
        && o.get("input").is_none_or(|i| i.is_object())
}
