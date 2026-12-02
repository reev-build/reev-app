use reev_protocol::services::ServiceRegistry;
use reev_services::cipher::Cipher;
use serde_json::json;

#[test]
fn settings_channels_over_registry() {
    let d = tempfile::tempdir().unwrap();
    let r = ServiceRegistry::with_settings(d.path(), Cipher::from_secret("k"), vec![]);
    let m = r.dispatch("host/_methods", json!({})).unwrap().unwrap();
    let methods: Vec<String> = m["methods"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect();
    for want in ["host/setting/get", "host/credential/save", "host/provider-settings/addPersonalModel", "host/model-selection/getView", "host/oauth/startOAuth"] {
        assert!(methods.iter().any(|x| x == want), "{want}");
    }
    r.dispatch("host/setting/update", json!([{"locale": "en-US"}])).unwrap().unwrap();
    assert_eq!(r.dispatch("host/setting/get", json!(null)).unwrap().unwrap()["localePreference"], "en-US");
    r.dispatch("host/credential/save", json!(["k", "v"])).unwrap().unwrap();
    assert_eq!(r.dispatch("host/credential/load", json!({"args": ["k"]})).unwrap().unwrap(), "v");
    assert_eq!(r.dispatch("host/setting/update", json!([{"nope": 1}])).unwrap().unwrap_err().0, "proto.invalidPayload");
    assert_eq!(r.dispatch("host/setting/bogus", json!([])).unwrap().unwrap_err().0, "fault.service.unknownCommand");
    assert_eq!(r.dispatch("host/setting/get", json!("x")).unwrap().unwrap_err().0, "proto.invalidPayload");
}

/// The composer model picker flow (Q1/Q2): a custom provider created over the WS channel shows
/// up in host/model-selection/getView with its models; mutations return the full updated view
/// and publish change events.
#[test]
fn model_selection_view_includes_custom_provider_and_mutations_return_views() {
    let d = tempfile::tempdir().unwrap();
    let r = ServiceRegistry::with_settings(d.path(), Cipher::from_secret("k"), vec![]);
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(String, String, serde_json::Value)>::new()));
    let l2 = log.clone();
    r.set_event_sink(std::sync::Arc::new(move |c: &str, e: &str, v: serde_json::Value| {
        l2.lock().unwrap().push((c.to_string(), e.to_string(), v));
    }));

    // Create the custom provider (Dart sends the args wrapper).
    let created = r
        .dispatch(
            "host/provider-settings/createPersonalProvider",
            json!({"args": [{"providerName": "NVIDIA Test", "initialConfig": {"access": {"type": "api-key", "apiKey": "sk-x", "baseUrl": "https://nvidia.example/v1"}}}]}),
        )
        .unwrap()
        .unwrap();
    let pid = created["providerId"].as_str().unwrap().to_string();
    assert!(
        created["view"]["providers"].as_array().unwrap().iter().any(|p| p["providerName"] == json!("NVIDIA Test")),
        "create returns the full updated view: {created}"
    );

    // Add a model -> full updated provider-settings view.
    let view = r
        .dispatch("host/provider-settings/addPersonalModel", json!({"args": [pid, "nvidia-ultra", {"enabled": true}]}))
        .unwrap()
        .unwrap();
    assert!(view["providers"][0]["models"].as_array().unwrap().iter().any(|m| m["modelId"] == json!("nvidia-ultra")), "{view}");

    // The picker call itself: getView with an empty args wrapper.
    let sel = r.dispatch("host/model-selection/getView", json!({"args": []})).unwrap().unwrap();
    let p = sel["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["providerId"] == json!(pid))
        .expect("custom provider in the model-selection view");
    assert_eq!(p["providerName"], json!("NVIDIA Test"));
    assert!(p["models"].as_array().unwrap().iter().any(|m| m["modelId"] == json!("nvidia-ultra")));
    assert!(!sel.to_string().contains("sk-x"), "secrets never leave the host");

    // Delete -> full updated view, and the selection view drops the provider.
    let view = r.dispatch("host/provider-settings/deletePersonalProvider", json!({"args": [pid]})).unwrap().unwrap();
    assert!(!view["providers"].as_array().unwrap().iter().any(|p| p["providerId"] == json!(pid)));
    let sel = r.dispatch("host/model-selection/getView", json!({"args": []})).unwrap().unwrap();
    assert!(!sel["providers"].as_array().unwrap().iter().any(|p| p["providerId"] == json!(pid)));

    // Change events fired with full-view payloads.
    let got = log.lock().unwrap();
    let ps = got.iter().find(|(c, e, _)| c == "provider-settings" && e == "onDidChange").expect("provider-settings onDidChange");
    assert!(ps.2["providers"].is_array(), "onDidChange carries the full view");
    assert!(got.iter().any(|(c, e, _)| c == "model-selection" && e == "onDidChange"), "model-selection onDidChange fired");
}
