use reev_services::account_auth::*;
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use reev_services::project_token::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<(String, String, Vec<(String, String)>, Option<String>)>>>;
struct Mock { log: Log, token_status: Mutex<u16>, expires_at: i64, list: Value }
impl HttpClient for Mock {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        self.log.lock().unwrap().push((r.method.into(), r.url.clone(), r.headers.clone(), r.body.clone()));
        let ok = |v: Value| Ok(HttpResponse { status: 200, body: v.to_string() });
        if r.url.contains("getCustomerInfo") {
            return ok(json!({"code":200,"data":{"organizations":[
                {"organizationId":"o-team","organizationName":"X","projects":[{"projectId":"p-team","projectType":2}]},
                {"organizationId":"o1","organizationName":"默认机构","projects":[{"projectId":"p-other","projectName":"a","projectType":1},{"projectId":"p1","projectName":"默认项目","projectType":"1"}]}]}}));
        }
        if r.url.ends_with("/access_tokens") {
            let st = *self.token_status.lock().unwrap();
            if st != 200 { return Ok(HttpResponse { status: st, body: "{}".into() }); }
            return ok(json!({"code":200,"data":{"accessToken":" pat1 ","tokenType":"Bearer","expiresIn":3600,"expiresAt":self.expires_at}}));
        }
        if r.url.ends_with("/api_keys") && r.method == "GET" { return ok(json!({"code":0,"data":self.list})); }
        if r.url.ends_with("/api_keys") { return ok(json!({"code":200,"data":{"apiKey":"newkey","name":"zcode-api-key"}})); }
        Err("no route".into())
    }
}
fn client(list: Value, status: u16) -> (ProjectTokenClient, Log, Arc<Mock>) {
    let log: Log = Default::default();
    let m = Arc::new(Mock { log: log.clone(), token_status: Mutex::new(status), expires_at: 10_000_000, list });
    let c = ProjectTokenClient::new(m.clone(), None).with_clock(Box::new(|| 1_000_000), Box::new(|| 0.0));
    (c, log, m)
}
fn input() -> ProjectTokenInput { ProjectTokenInput { origin: "https://bigmodel.cn/x".into(), family: "bigmodel".into(), login_token: "Bearer login".into(), account_id: "acct".into(), ..Default::default() } }

#[test]
fn personal_flow_creates_key_and_caches_token() {
    let (c, log, _) = client(json!([]), 200);
    let m = c.resolve(&input()).unwrap();
    assert_eq!((m.token.as_str(), m.api_key_id.as_str(), m.organization_id.as_str(), m.project_id.as_str()), ("pat1", "newkey", "o1", "p1"));
    let l = log.lock().unwrap();
    assert_eq!(l[0].2[0], ("Authorization".to_string(), "login".to_string())); // bare token for customerInfo
    assert!(l.iter().any(|x| x.0 == "POST" && x.1 == "https://bigmodel.cn/api/biz/v1/organization/o1/projects/p1/api_keys" && x.3.as_deref().unwrap().contains("\"usageScene\":1")));
    let n = l.len(); drop(l);
    c.resolve(&input()).unwrap();
    assert_eq!(log.lock().unwrap().len(), n, "cached token and location, no new requests");
}
#[test]
fn reuses_existing_key_and_team_scope() {
    let (c, log, _) = client(json!([{"name":"zcode-api-key","apiKey":"existing"}]), 200);
    assert_eq!(c.resolve(&input()).unwrap().api_key_id, "existing");
    assert!(!log.lock().unwrap().iter().any(|x| x.0 == "POST" && x.1.ends_with("/api_keys")));
    let (c, _, _) = client(json!([{"name":"zcode-team-api-key","apiKey":"tk","keyType":2}]), 200);
    let mut t = input(); t.team = Some(("o-team".into(), "p-team".into()));
    assert_eq!(c.resolve(&t).unwrap().api_key_id, "tk");
    t.team = Some(("o-team".into(), "nope".into()));
    assert_eq!(c.resolve(&t).unwrap_err().to_string(), ERR_UNAVAILABLE);
}
#[test]
fn errors_use_fixed_codes() {
    let (c, _, _) = client(json!([]), 401);
    assert_eq!(c.resolve(&input()).unwrap_err().to_string(), ERR_FAILED);
    let mut bad = input(); bad.login_token = "  ".into();
    assert_eq!(c.resolve(&bad).unwrap_err().to_string(), ERR_LOGIN);
}
#[test]
fn clear_invalidates_and_fingerprint_rejects() {
    let (c, log, _) = client(json!([]), 200);
    let m = c.resolve(&input()).unwrap();
    let n = log.lock().unwrap().len();
    let mut rej = input(); rej.rejected_fingerprint = Some(sha256_hex("pat1"));
    c.resolve(&rej).unwrap();
    assert_eq!(log.lock().unwrap().len(), n + 1, "rejected PAT refetched");
    c.clear();
    c.resolve(&input()).unwrap();
    assert!(log.lock().unwrap().len() > n + 1);
    let _ = m;
}
#[test]
fn transient_keeps_valid_pat() {
    // refresh window: expiresAt 10_000s*1000; now moves past refresh_at but before expiry
    let log: Log = Default::default();
    let m = Arc::new(Mock { log: log.clone(), token_status: Mutex::new(200), expires_at: 10_000_000, list: json!([]) });
    let now = Arc::new(Mutex::new(1_000_000i64));
    let n2 = now.clone();
    let c = ProjectTokenClient::new(m.clone(), None).with_clock(Box::new(move || *n2.lock().unwrap()), Box::new(|| 0.0));
    c.resolve(&input()).unwrap();
    *now.lock().unwrap() = 4_500_000;
    *m.token_status.lock().unwrap() = 503;
    assert_eq!(c.resolve(&input()).unwrap().token, "pat1");
    *now.lock().unwrap() = 4_600_001;
    assert_eq!(c.resolve(&input()).unwrap_err().to_string(), ERR_FAILED);
}
#[test]
fn encode_and_access_projection() {
    assert_eq!(encode_uri_component("a b/é!"), "a%20b%2F%C3%A9!");
    let settings = json!({"providerFamilyDomain":"zai","providerFamilyConnectionSelections":{"zai":{"kind":"team-coding-plan","productId":"pr","organizationId":"o","projectId":"p"}}});
    let id = |_: &Family| Ok(Some("u1".to_string()));
    let pa = |mode: &str| ProviderAccountAccess { account_type: Family::Zai, mode: mode.into(), entitled: true };
    assert!(matches!(resolve_current_account_access(&pa("team-coding-plan"), &settings, &id).unwrap(), Some(AccountAccess::TeamCodingPlan { .. })));
    assert!(matches!(resolve_current_account_access(&pa("off-peak"), &settings, &id).unwrap(), Some(AccountAccess::TeamCodingPlan { .. })));
    assert!(resolve_current_account_access(&pa("individual-coding-plan"), &settings, &id).unwrap().is_none());
    assert!(matches!(resolve_current_account_access(&pa("start-plan"), &settings, &id).unwrap(), Some(AccountAccess::StartPlan { .. })));
    assert!(resolve_current_account_access(&pa("start-plan"), &json!({"providerFamilyDomain":"bigmodel"}), &id).unwrap().is_none());
    assert!(resolve_current_account_access(&pa("start-plan"), &settings, &|_| Ok(None)).unwrap().is_none());
    let _: HashMap<String, String> = HashMap::new();
}
