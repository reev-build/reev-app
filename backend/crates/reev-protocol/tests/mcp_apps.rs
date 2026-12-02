//! Mirrors mcp-apps/contract.test.ts + the CONTRACT.md invariants.
use reev_protocol::mcp_apps::*;
use serde_json::json;

#[test]
fn mime_allowlist_accepts_known_and_rejects_unknown() {
    for ok in [
        " Application/PDF ; version=1.7 ",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/vnd.ms-excel",
        "application/vnd.oasis.opendocument.presentation",
        "image/svg+xml; charset=utf-8",
        "image/heic",
        "image/gif",
        "audio/mpeg",
        "audio/x-wav",
        "video/mp4",
        "application/zip",
        "application/x-gzip",
        "font/woff2",
        "application/yaml",
        "model/gltf+json",
        "text/csv; charset=utf-8",
        "application/octet-stream",
        "model/gltf-binary",
    ] {
        assert!(is_mcp_apps_ui_read_resource_mime_allowed(ok), "{ok}");
    }
    for bad in [
        "application/x-msdownload",
        "application/x-executable",
        "application/vnd.example.unknown",
        "image/x-example-unknown",
        "application/pdf-malware",
        "application/pdf,application/x-msdownload",
        "",
        " ; charset=utf-8",
    ] {
        assert!(!is_mcp_apps_ui_read_resource_mime_allowed(bad), "{bad}");
    }
}

#[test]
fn extension_constants_match_official_sdk() {
    assert_eq!(MCP_APPS_EXTENSION_ID, "io.modelcontextprotocol/ui");
    assert_eq!(MCP_APPS_RESOURCE_MIME_TYPE, "text/html;profile=mcp-app");
    assert_eq!(MCP_APPS_LEGACY_RESOURCE_URI_META_KEY, "ui/resourceUri");
    assert_eq!(MCP_APPS_HOST_NAME, "zcode");
    assert_eq!(MCP_APPS_HOST_VERSION, "1");
    let caps = build_mcp_apps_client_capabilities();
    assert_eq!(
        caps["extensions"]["io.modelcontextprotocol/ui"]["mimeTypes"][0],
        "text/html;profile=mcp-app"
    );
}

#[test]
fn resource_uri_priority_and_rejection() {
    let d = normalize_mcp_tool_ui_meta(&json!({"ui": {"resourceUri": "ui://a/b"}})).unwrap();
    assert_eq!(d["resourceUri"], "ui://a/b");
    let d = normalize_mcp_tool_ui_meta(&json!({"ui/resourceUri": "ui://a/c"})).unwrap();
    assert_eq!(d["resourceUri"], "ui://a/c");
    let d = normalize_mcp_tool_ui_meta(&json!({"openai/outputTemplate": "ui://a/d"})).unwrap();
    assert_eq!(d["resourceUri"], "ui://a/d");
    // non-ui:// voids the whole descriptor
    assert!(normalize_mcp_tool_ui_meta(&json!({"ui": {"resourceUri": "https://a/b"}})).is_none());
    // default visibility when undeclared
    let d = normalize_mcp_tool_ui_meta(&json!({"ui": {"resourceUri": "ui://a/b"}})).unwrap();
    assert_eq!(d["visibility"], json!(["model", "app"]));
    // visibility readable independent of resourceUri
    assert_eq!(read_mcp_tool_visibility(&json!({"ui": {"visibility": ["app"]}})), vec!["app"]);
    assert_eq!(read_mcp_tool_visibility(&json!({})), vec!["model", "app"]);
}

#[test]
fn csp_relaxations_only_known_true_keys() {
    assert_eq!(
        normalize_mcp_app_csp_relaxations(&json!({"zcode/csp": {"unsafeEval": true}})).unwrap(),
        json!({"unsafeEval": true})
    );
    assert!(normalize_mcp_app_csp_relaxations(&json!({"zcode/csp": {"unsafeEval": false, "other": true}})).is_none());
    assert_eq!(
        build_mcp_apps_csp_experimental_capability()["zcode/csp"]["flags"],
        json!(["unsafeEval", "wasmUnsafeEval"])
    );
}

#[test]
fn csp_origin_validation() {
    assert_eq!(normalize_csp_origin(&json!("https://a.com")).unwrap(), "https://a.com");
    assert_eq!(normalize_csp_origin(&json!("wss://a.com:8443")).unwrap(), "wss://a.com:8443");
    assert_eq!(normalize_csp_origin(&json!("http://127.0.0.1:8080")).unwrap(), "http://127.0.0.1:8080");
    assert!(normalize_csp_origin(&json!("http://localhost:8080")).is_none());
    assert!(normalize_csp_origin(&json!("http://[::1]:8080")).is_none());
    assert!(normalize_csp_origin(&json!("https://u:p@a.com")).is_none());
    assert!(normalize_csp_origin(&json!("https://a.com/path")).is_none());
    assert!(normalize_csp_origin(&json!("https://a.com?q=1")).is_none());
    assert!(normalize_csp_origin(&json!("ftp://a.com")).is_none());
    // legacy openai/widgetCSP snake_case fallback
    let d = normalize_mcp_tool_ui_meta(&json!({
        "ui": {"resourceUri": "ui://a/b"},
        "openai/widgetCSP": {"connect_domains": ["https://a.com", "not-a-url", "https://a.com"]}})).unwrap();
    assert_eq!(d["csp"]["connectDomains"], json!(["https://a.com"]));
}

#[test]
fn surface_id_and_permissions_and_iframe_allow() {
    assert_eq!(read_surface_id(&json!("panel-1_x.y")).unwrap(), "panel-1_x.y");
    assert!(read_surface_id(&json!(".bad")).is_none());
    assert!(read_surface_id(&json!("a".repeat(129))).is_none());
    let perms = normalize_mcp_app_resource_permissions(&json!({"camera": {}, "unknown": {}, "clipboardWrite": {}}));
    assert_eq!(perms, vec!["camera", "clipboardWrite"]);
    assert_eq!(build_mcp_apps_iframe_allow(&perms), "camera; clipboard-write");
    assert_eq!(build_mcp_apps_iframe_allow(&[]), "");
    assert_eq!(build_plugin_sandbox_scope_id_tool("t1"), "tool:t1");
    assert_eq!(build_plugin_sandbox_scope_id_surface("s1"), "surface:s1");
}

#[test]
fn schema_validation_mirrors() {
    assert!(valid_mcp_app_instance(&json!({
        "runtimeId": "r1", "generation": 1,
        "appIdentity": "a".repeat(64), "token": "t"})));
    assert!(!valid_mcp_app_instance(&json!({
        "runtimeId": "r1", "generation": 0,
        "appIdentity": "a".repeat(64), "token": "t"})));
    assert!(!valid_mcp_app_instance(&json!({
        "runtimeId": "r1", "generation": 1,
        "appIdentity": "G".repeat(64), "token": "t", "extra": 1})));
    let ui = json!({"pluginId": "p", "resourceUri": "ui://a/b"});
    assert!(valid_mcp_tool_display_ui(&ui));
    assert!(!valid_mcp_tool_display_ui(&json!({"pluginId": "p", "resourceUri": "ui://a/b", "isError": false})));
    assert!(valid_plugin_ui_tool_result_notification(&json!({
        "sessionId": "s", "toolCallId": "t", "serverName": "srv", "ui": ui})));
    assert!(!valid_plugin_ui_tool_result_notification(&json!({
        "sessionId": "s", "toolCallId": "t", "serverName": "srv",
        "ui": {"pluginId": "p", "resourceUri": "ui://a/b", "isError": true}})));
    assert_eq!(
        concat_mcp_apps_text_content(&[json!({"type": "text", "text": "a"}), json!({"type": "image"}), json!({"type": "text", "text": "b"})]),
        "a\nb"
    );
}
