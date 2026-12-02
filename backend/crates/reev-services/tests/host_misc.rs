use reev_services::host_misc::*;
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn noemit() -> impl Fn(&str, &str, Value) { |_, _, _| {} }

#[test]
fn prompt_attachment_local_zero_copy() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.txt");
    std::fs::write(&f, "hello").unwrap();
    let p = f.to_str().unwrap();
    let base = json!({"operationId":"op","sessionId":"s","workspacePath":"/w","localPath":p,"fileName":"a.txt","mime":"text/plain"});
    let r = PromptAttachmentTransfer.call("stage", std::slice::from_ref(&base)).unwrap();
    assert_eq!(r, json!({"operationId":"op","ref":p,"bytes":5,"staged":false}));
    let mut sized = base.clone(); sized["sizeBytes"] = json!(99);
    assert_eq!(PromptAttachmentTransfer.call("stage", &[sized]).unwrap()["bytes"], 99);
    let mut missing = base; missing["localPath"] = json!("/nope/x");
    assert_eq!(PromptAttachmentTransfer.call("stage", &[missing]).unwrap()["bytes"], 0);
    assert!(PromptAttachmentTransfer.call("adopt", &[json!("op")]).unwrap().is_null());
    assert!(PromptAttachmentTransfer.call("stage", &[json!({})]).is_err());
    // parity: TS stage() reads only operationId/sizeBytes/localPath - the rest of the
    // descriptor is pass-through metadata and must not be required.
    let minimal = PromptAttachmentTransfer
        .call("stage", &[json!({"operationId": "op-1", "localPath": "/does/not/exist.bin"})])
        .unwrap();
    assert_eq!(minimal["ref"], "/does/not/exist.bin");
    assert_eq!(minimal["bytes"], 0);
}

struct Mock(Mutex<Vec<String>>);
impl HttpClient for Mock {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        self.0.lock().unwrap().push(r.url);
        Ok(HttpResponse { status: 200, body: json!({"code":0,"msg":"ok","data":[]}).to_string() })
    }
}
#[test]
fn client_scenes_lists_from_zcode_api() {
    let m = Arc::new(Mock(Default::default()));
    let c = ClientScenes::new(m.clone(), Default::default());
    assert_eq!(c.call("list", &[]).unwrap()["msg"], "ok");
    assert_eq!(m.0.lock().unwrap()[0], "https://zcode.z.ai/api/v1/client/scenes");
}

#[test]
fn broadcast_claims_and_send() {
    let now = Arc::new(Mutex::new(1_000i64));
    let n2 = now.clone();
    let b = Broadcast::default().with_clock(Box::new(move || *n2.lock().unwrap()));
    let e = noemit();
    let r = b.call("acquireClaim", &[json!(" k ")], &e).unwrap();
    assert_eq!(r["status"], "acquired");
    let lease = r["lease"].clone();
    assert_eq!(lease["key"], "k");
    let busy = b.call("acquireClaim", &[json!("k")], &e).unwrap();
    assert_eq!((busy["status"].as_str(), busy["retryAfterMs"].as_i64()), (Some("busy"), Some(250)));
    // stale token does not commit
    b.call("commitClaim", &[json!({"key":"k","token":"x"})], &e).unwrap();
    assert_eq!(b.call("acquireClaim", &[json!("k")], &e).unwrap()["status"], "busy");
    b.call("commitClaim", &[lease], &e).unwrap();
    assert_eq!(b.call("acquireClaim", &[json!("k")], &e).unwrap()["status"], "committed");
    assert_eq!(b.call("tryClaim", &[json!("k")], &e).unwrap(), json!(false));
    assert_eq!(b.call("tryClaim", &[json!("z")], &e).unwrap(), json!(true));
    assert_eq!(b.call("tryClaim", &[json!("z")], &e).unwrap(), json!(false));
    // reservation expires, release frees
    let l = b.call("acquireClaim", &[json!("t")], &e).unwrap()["lease"].clone();
    *now.lock().unwrap() = 7_000;
    assert_eq!(b.call("acquireClaim", &[json!("t")], &e).unwrap()["status"], "acquired");
    b.call("releaseClaim", &[l], &e).unwrap();
    assert_eq!(b.call("acquireClaim", &[json!("")], &e).unwrap()["status"], "unavailable");
    let got = Mutex::new(vec![]);
    let emit = |c: &str, ev: &str, d: Value| got.lock().unwrap().push((c.to_string(), ev.to_string(), d));
    b.call("send", &[json!({"channel":"state:theme","payload":1})], &emit).unwrap();
    assert_eq!(got.lock().unwrap()[0].0, "broadcast");
    assert!(b.call("send", &[json!({"channel":""})], &emit).is_err());
}
