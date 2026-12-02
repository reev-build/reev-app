//! mcp-apps channel: registration, payload validation, unknown server.
#[test]
fn mcp_apps_channel_registered() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let cipher = reev_services::cipher::Cipher::from_secret("k");
    let r = reev_hub::build_registry(reev_hub::Bootstrap {
        home: home.path().to_path_buf(),
        data_dir: data,
        cipher,
        oauth_adapters: vec![],
        runtime: None,
        agent: None,
        search: None,
    });
    // invalid payload
    let err = r.dispatch("host/mcp-apps/readResource", serde_json::json!({})).unwrap().unwrap_err();
    assert!(err.1.contains("serverName"), "{}", err.1);
    // unknown server -> notFound
    let err = r.dispatch("host/mcp-apps/readResource", serde_json::json!({"serverName": "nope", "uri": "ui://x/app.html"})).unwrap().unwrap_err();
    assert!(err.1.contains("mcp server"), "{}", err.1);
}
