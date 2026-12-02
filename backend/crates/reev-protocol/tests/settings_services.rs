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
