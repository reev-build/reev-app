#![allow(clippy::type_complexity)]
//! Ported behaviors from conversationShareHttpClient.test.ts + the shared
//! conversation-share.ts contracts.

use reev_services::conversation_share::api;
use reev_services::conversation_share::client::*;
use reev_services::conversation_share::integrity::build_confirm_integrity;
use serde_json::{json, Value};
use std::sync::Mutex;

#[test]
fn classify_known_codes_and_http_fallbacks() {
    assert_eq!(api::classify_conversation_share_error(400, Some(3001)), "invalid_contract");
    assert_eq!(api::classify_conversation_share_error(429, Some(3002)), "rate_limited");
    assert_eq!(api::classify_conversation_share_error(403, Some(3200)), "feature_disabled");
    assert_eq!(api::classify_conversation_share_error(401, Some(3213)), "authentication_required");
    assert_eq!(api::classify_conversation_share_error(202, Some(3215)), "safety_check_pending");
    assert_eq!(api::classify_conversation_share_error(200, Some(3216)), "safety_check_rejected");
    // unknown code falls back to HTTP semantics, msg preserved by caller
    assert_eq!(api::classify_conversation_share_error(503, Some(9999)), "service_unavailable");
    assert_eq!(api::classify_conversation_share_error(401, None), "authentication_required");
    assert_eq!(api::classify_conversation_share_error(429, None), "rate_limited");
    assert_eq!(api::classify_conversation_share_error(404, None), "not_found");
    assert_eq!(api::classify_conversation_share_error(410, None), "expired");
    assert_eq!(api::classify_conversation_share_error(413, None), "limit_exceeded");
    assert_eq!(api::classify_conversation_share_error(418, None), "unknown");
    assert_eq!(api::classify_conversation_share_error(200, None), "invalid_contract");
}

#[test]
fn retry_after_delta_seconds_and_http_dates() {
    assert_eq!(api::parse_retry_after_ms(Some("5"), 0), Some(5000));
    assert_eq!(api::parse_retry_after_ms(Some("0"), 0), None);
    assert_eq!(api::parse_retry_after_ms(Some(" -5 "), 0), None);
    assert_eq!(api::parse_retry_after_ms(Some("never"), 0), None);
    // IMF-fixdate: Wed, 21 Oct 2065 07:28:00 GMT is a Wednesday
    let future = api::parse_http_date("Wed, 21 Oct 2065 07:28:00 GMT").unwrap();
    assert!(api::parse_retry_after_ms(Some("Wed, 21 Oct 2065 07:28:00 GMT"), 0).is_some());
    assert_eq!(future, 3023335680000);
    // wrong weekday rejected by canonical round-trip
    assert_eq!(api::parse_http_date("Thu, 21 Oct 2065 07:28:00 GMT"), None);
    // impossible date rejected
    assert_eq!(api::parse_http_date("Mon, 30 Feb 2026 00:00:00 GMT"), None);
    // RFC 850 (2-digit year 94 -> 1994 per JS Date.parse) and asctime
    assert_eq!(
        api::parse_http_date("Sunday, 06-Nov-94 08:49:37 GMT"),
        Some(784111777000)
    );
    assert_eq!(api::parse_http_date("Sun Nov  6 08:49:37 1994"), Some(784111777000));
    assert_eq!(api::parse_http_date("Wed Oct 21 07:28:00 2065"), Some(3023335680000));
    // past date gives no delay
    assert_eq!(api::parse_retry_after_ms(Some("Wed, 21 Oct 2015 07:28:00 GMT"), 3023335680000), None);
}

#[test]
fn decode_rows_degrades_unknown_kinds() {
    let rows = vec![
        json!({"rowId":1,"turnId":"t","createdAt":1.0,"createdAtSeq":1,"kind":"assistantText","text":"a","state":"complete"}),
        json!({"rowId":2,"turnId":"t","createdAt":1.0,"createdAtSeq":2,"kind":"futureKind","x":1}),
        json!({"rowId":3,"turnId":"t","createdAt":1.0,"createdAtSeq":3,"kind":"futureKind","x":2}),
        json!({"rowId":4,"turnId":"t","createdAt":1.0,"createdAtSeq":4}),
    ];
    let d = api::decode_conversation_share_rows(&rows);
    assert_eq!(d.rows.len(), 1);
    assert_eq!(d.unsupported_count, 3);
    assert_eq!(d.unsupported_kinds, vec!["futureKind", "unknown"]);
}

#[test]
fn error_envelope_keeps_unknown_codes_and_drops_bad_fields() {
    let e = api::parse_error_envelope(&json!({
        "code": 9999, "msg": "server says no", "logid": "not a valid id!!",
        "data": {"rule": "share_limit", "path": "rows[3]", "row_kind": "bad kind!"}
    })).unwrap();
    assert_eq!(e.code, 9999);
    assert_eq!(e.msg, "server says no");
    assert_eq!(e.logid, None);
    let r = e.rejection.unwrap();
    assert_eq!(r.rule, "share_limit");
    assert_eq!(r.path.as_deref(), Some("rows[3]"));
    assert_eq!(r.row_kind, None); // spaces not allowed -> dropped by catch
}

#[test]
fn share_url_helpers() {
    assert_eq!(api::parse_conversation_share_pathname("/share/AbC_123").as_deref(), Some("AbC_123"));
    assert_eq!(api::parse_conversation_share_pathname("/share/AbC_123/").as_deref(), Some("AbC_123"));
    assert_eq!(api::parse_conversation_share_pathname("/share/a/b"), None);
    assert_eq!(api::parse_conversation_share_pathname("/other"), None);
    assert_eq!(
        api::localize_conversation_share_url("https://zcode.example/share/AbC_123?x=1"),
        "https://zcode.example/share/AbC_123?x=1"
    );
    assert_eq!(api::localize_conversation_share_url("not a url"), "not a url");
    assert_eq!(api::localize_conversation_share_url("https://zcode.example/x/share/a"), "https://zcode.example/x/share/a");
}

struct FakeTransport {
    responses: Mutex<Vec<ShareHttpResponse>>,
    requests: Mutex<Vec<(String, String, Option<u64>, bool)>>,
}

impl FakeTransport {
    fn with(responses: Vec<ShareHttpResponse>) -> Self {
        Self { responses: Mutex::new(responses), requests: Mutex::new(vec![]) }
    }
}

impl ShareHttpTransport for FakeTransport {
    fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
        let has_auth = req.headers.iter().any(|(k, _)| k == "Authorization");
        self.requests.lock().unwrap().push((
            req.method.clone(),
            req.url.clone(),
            Some(req.timeout_ms),
            has_auth,
        ));
        let mut r = self.responses.lock().unwrap();
        if r.len() > 1 { Ok(r.remove(0)) } else { Ok(clone_response(&r[0])) }
    }
}

fn clone_response(r: &ShareHttpResponse) -> ShareHttpResponse {
    ShareHttpResponse { status: r.status, headers: r.headers.clone(), body: r.body.clone(), redirected: r.redirected }
}

fn ok_envelope(data: Value) -> ShareHttpResponse {
    ShareHttpResponse {
        status: 200,
        headers: vec![("x-request-id".into(), "srv-req-1".into())],
        body: serde_json::to_string(&json!({"code": 0, "msg": "", "data": data})).unwrap(),
        redirected: false,
    }
}

fn client(t: FakeTransport, token: Option<&str>) -> ConversationShareHttpClient<FakeTransport> {
    let token = token.map(|s| s.to_string());
    ConversationShareHttpClient::new(t, "https://api.example/", Box::new(move || Ok(token.clone())))
}

#[test]
fn auth_required_without_token_makes_no_request() {
    let t = FakeTransport::with(vec![ok_envelope(json!({}))]);
    let c = client(t, None);
    let err = c.get_capabilities().unwrap_err();
    assert_eq!(err.kind, "authentication_required");
    assert_eq!(err.status, Some(401));
    assert!(c.transport.requests.lock().unwrap().is_empty());
}

#[test]
fn business_error_envelope_maps_kind_and_retry_after() {
    let t = FakeTransport::with(vec![ShareHttpResponse {
        status: 429,
        headers: vec![("retry-after-ms".into(), "42000".into()), ("x-request-id".into(), "srv-9".into())],
        body: serde_json::to_string(&json!({"code": 3215, "msg": "safety scan pending"})).unwrap(),
        redirected: false,
    }]);
    let c = client(t, Some("tok"));
    let err = c.get_capabilities().unwrap_err();
    assert_eq!(err.kind, "safety_check_pending");
    assert_eq!(err.code, Some(3215));
    assert_eq!(err.message, "safety scan pending");
    assert_eq!(err.retry_after_ms, Some(42000));
    assert_eq!(err.request_id.as_deref(), Some("srv-9"));
}

#[test]
fn unknown_business_code_falls_back_to_http_kind_but_keeps_msg() {
    let t = FakeTransport::with(vec![ShareHttpResponse {
        status: 500,
        headers: vec![],
        body: serde_json::to_string(&json!({"code": 9999, "msg": "backend exploded"})).unwrap(),
        redirected: false,
    }]);
    let c = client(t, Some("tok"));
    let err = c.get_capabilities().unwrap_err();
    assert_eq!(err.kind, "service_unavailable");
    assert_eq!(err.message, "backend exploded");
    assert_eq!(err.code, Some(9999));
}

#[test]
fn gateway_html_is_not_a_contract_error() {
    let t = FakeTransport::with(vec![ShareHttpResponse {
        status: 503,
        headers: vec![("content-type".into(), "text/html".into())],
        body: "<html>bad gateway</html>".into(),
        redirected: false,
    }]);
    let c = client(t, Some("tok"));
    let err = c.get_capabilities().unwrap_err();
    assert_eq!(err.kind, "service_unavailable");
    assert!(err.message.contains("HTTP 503"));
}

#[test]
fn capabilities_narrow_drops_unknown_values() {
    let t = FakeTransport::with(vec![ok_envelope(json!({
        "schema_version": 1, "ttl_ms": 1000, "max_rows": 100, "max_payload_bytes": 1000,
        "max_artifact_count": 5, "max_artifact_bytes": 1000, "max_total_artifact_bytes": 5000,
        "access_modes": ["private", "future_mode"],
        "allowed_artifacts": [{"type": "pdf", "extensions": [".pdf"], "mime_types": ["application/pdf"]},
                              {"type": "hologram", "extensions": [".holo"], "mime_types": ["x/holo"]}]
    }))]);
    let c = client(t, Some("tok"));
    let (caps, dropped_types, dropped_modes) = c.get_capabilities().unwrap();
    assert_eq!(caps.allowed_artifacts.len(), 1);
    assert_eq!(caps.access_modes, vec!["private"]);
    assert_eq!(dropped_types, vec!["hologram"]);
    assert_eq!(dropped_modes, vec!["future_mode"]);
    // bearer token sent
    assert!(c.transport.requests.lock().unwrap()[0].3);
}

#[test]
fn preview_with_newer_schema_version_gets_upgrade_error() {
    let t = FakeTransport::with(vec![ok_envelope(json!({
        "schema_version": 2,
        "share": {"title": "t", "access_mode": "public_readonly", "created_at": 1, "expires_at": 2},
        "rows": [], "artifacts": [],
        "integrity": {"projection_sha256": "a".repeat(64), "artifact_set_sha256": "b".repeat(64)}
    }))]);
    let c = client(t, None);
    let err = c.get_preview("abc").unwrap_err();
    assert_eq!(err.kind, "unsupported_schema_version");
}

fn continuation_fixture() -> Value {
    let rows = json!([
        {"rowId":1,"turnId":"t","productTurnId":"p1","createdAt":1.0,"createdAtSeq":1,"kind":"assistantText","text":"hello","state":"complete"}
    ]);
    let descriptor = json!({
        "artifact_id": "share-artifact-1", "logical_artifact_key": "k",
        "producer_product_turn_id": "p1", "artifact_version": 1, "state": "current",
        "ref": "zcode-artifact://share/x", "artifact_type": "md", "display_name": "r.md",
        "extension": "md", "mime_type": "text/markdown", "size_bytes": 8,
        "sha256": "c".repeat(64)
    });
    let integrity = build_confirm_integrity(&rows, None, std::slice::from_ref(&descriptor)).unwrap();
    let mut artifact = descriptor.clone();
    artifact["download_url"] = json!("https://cdn.example/r.md");
    artifact["download_url_expires_at"] = json!(99);
    json!({
        "schema_version": 1, "import_grant_id": "g1", "import_grant_expires_at": 99,
        "share": {"title": "t", "access_mode": "public_importable", "created_at": 1, "expires_at": 2, "share_id": "s1"},
        "rows": rows, "artifacts": [artifact], "integrity": integrity
    })
}

#[test]
fn continuation_verifies_integrity_before_decoding() {
    let t = FakeTransport::with(vec![ok_envelope(continuation_fixture())]);
    let c = client(t, None); // public_importable: no local login required
    let out = c.get_continuation("abc", &json!({"schema_version": 1, "client_request_id": "r1"})).unwrap();
    assert_eq!(out.rows.len(), 1);
    assert_eq!(out.unsupported_row_count, 0);
    assert_eq!(out.wire.artifacts[0].download_url, "https://cdn.example/r.md");
    // tampered rows -> integrity failure
    let mut bad = continuation_fixture();
    bad["rows"][0]["text"] = json!("tampered");
    let t = FakeTransport::with(vec![ok_envelope(bad)]);
    let c = client(t, None);
    let err = c.get_continuation("abc", &json!({"schema_version": 1, "client_request_id": "r1"})).unwrap_err();
    assert_eq!(err.kind, "invalid_contract");
    assert!(err.message.contains("integrity"));
}

#[test]
fn upload_uses_dynamic_timeout_and_multipart() {
    assert_eq!(compute_upload_timeout_ms(0, 30_000), 30_000);
    assert_eq!(compute_upload_timeout_ms(1024, 30_000), 31_000);
    assert_eq!(compute_upload_timeout_ms(128 * 1024 * 90, 30_000), 120_000);
    let t = FakeTransport::with(vec![ok_envelope(json!({
        "artifact_id": "share-artifact-1", "size_bytes": 3, "sha256": "d".repeat(64),
        "status": "uploaded", "safety_status": "passed"
    }))]);
    let c = client(t, Some("tok"));
    let descriptor = json!({
        "artifact_id": "share-artifact-1", "logical_artifact_key": "k",
        "producer_product_turn_id": "p1", "artifact_version": 1, "state": "current",
        "ref": "zcode-artifact://share/x", "artifact_type": "md", "display_name": "r.md",
        "extension": "md", "mime_type": "text/markdown", "size_bytes": 3,
        "sha256": "c".repeat(64)
    });
    let up = c.upload_artifact("prep 1", &descriptor, b"abc").unwrap();
    assert_eq!(up.artifact_id, "share-artifact-1");
    assert_eq!(up.safety_status, "passed");
    let reqs = c.transport.requests.lock().unwrap();
    assert_eq!(reqs[0].1, "https://api.example/shares/preparations/prep%201/artifacts");
    assert_eq!(reqs[0].2, Some(31_000));
}

#[test]
fn outbound_validation_rejects_extra_keys() {
    let t = FakeTransport::with(vec![ok_envelope(json!({}))]);
    let c = client(t, Some("tok"));
    let err = c.create_preparation(&json!({
        "client_request_id": "r", "title": "t", "schema_version": 1, "access_mode": "private",
        "payload_sha256": "a".repeat(64), "artifact_count": 0, "extra": true
    })).unwrap_err();
    assert_eq!(err.kind, "invalid_contract");
    assert!(c.transport.requests.lock().unwrap().is_empty());
}
