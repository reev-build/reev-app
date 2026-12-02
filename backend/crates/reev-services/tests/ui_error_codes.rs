//! Pins the stable `reev.error.*` l10n codes on user-facing errors: the wire code is
//! stable for UI keying while `to_string()` stays the TS-verbatim fallback text.
use reev_services::cipher::Cipher;
use reev_services::device_auth::{DeviceAuthStore, Requester};
use reev_services::oauth::*;
use reev_services::rpc::Services;
use reev_services::{ServiceError, ServiceResult};
use serde_json::json;

struct Mock;
impl OAuthProviderAdapter for Mock {
    fn id(&self) -> &str { "zai" }
    fn label(&self) -> &str { "Z.AI" }
    fn authorize_url(&self, state: &str) -> String { format!("https://auth.example/?state={state}") }
    fn exchange_code(&self, _code: &str) -> ServiceResult<(TokenSet, serde_json::Value)> { unreachable!() }
    fn refresh(&self, _rt: &str) -> ServiceResult<TokenSet> { unreachable!() }
}
fn svc(d: &tempfile::TempDir) -> Services {
    Services::open(d.path(), Cipher::from_secret("s3cret"), vec![Box::new(Mock)])
}
fn ui_code(e: ServiceError) -> (String, String) {
    match e { ServiceError::Ui { code, message } => (code.to_string(), message), other => panic!("expected Ui, got {other:?}") }
}

#[test]
fn ui_variant_carries_code_and_fallback() {
    let e = ServiceError::ui("reev.error.X", "fallback text");
    assert_eq!(e.code(), "reev.error.X");
    assert_eq!(e.to_string(), "fallback text");
}

#[test]
fn oauth_refresh_without_session_is_coded() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let (code, msg) = ui_code(s.call("oauth", "refreshToken", &[]).unwrap_err());
    assert_eq!(code, "reev.error.OAUTH_NO_ACTIVE_PROVIDER");
    assert_eq!(msg, "当前没有可用的登录 provider");
}

#[test]
fn gen_ui_store_not_configured_is_coded() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let (code, msg) = ui_code(s.call("gen-ui", "listState", &[json!({"scope":"x"})]).unwrap_err());
    assert_eq!(code, "reev.error.GEN_UI_STORE_NOT_CONFIGURED");
    assert_eq!(msg, "gen-ui state store not configured");
}

#[test]
fn device_name_length_is_coded() {
    let d = tempfile::tempdir().unwrap();
    let st = DeviceAuthStore::open(d.path().join("devices.json"));
    let c = st.create_code(&Requester::Local, "full").unwrap();
    let (code, msg) = ui_code(st.redeem(c["code"].as_str().unwrap(), "").unwrap_err());
    assert_eq!(code, "reev.error.DEVICE_NAME_LENGTH");
    assert_eq!(msg, "device name must be 1-80 characters");
}

#[test]
fn widget_state_invalid_is_coded() {
    let e = ServiceError::ui("reev.error.WIDGET_STATE_INVALID", "Widget state must contain JSON values only");
    assert_eq!(e.to_string(), "Widget state must contain JSON values only");
}
