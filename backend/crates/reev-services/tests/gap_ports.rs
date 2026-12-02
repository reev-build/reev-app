#![allow(clippy::type_complexity)]
//! Tests for the d33 gap-fill ports: usageStatsConfig, project-storage/remote-policy,
//! model-provider/accountProviderApiClient, usage-stats/providers/bigmodelSubscriptionProvider,
//! remote-projects/connection-membership, remote-projects/workspace-settings,
//! usage-stats/providers/zcodeMcpQuotaProvider.
use reev_services::coding_plan_availability::Entitlement;
use reev_services::mcp_quota::*;
use reev_services::model_provider::{fetch_remote_data, is_successful_remote_code};
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use reev_services::project::{assert_remote_project_roots, assert_remote_task_directories};
use reev_services::remote_projects::*;
use reev_services::usage_quota::{usage_stats_range_days, USAGE_STATS_UNKNOWN_MODEL_KEY};
use reev_services::usage_stats::{fetch_bigmodel_subscription_summary, TeamContext};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

// ---------- usageStatsConfig ----------
#[test]
fn usage_stats_config() {
    assert_eq!(USAGE_STATS_UNKNOWN_MODEL_KEY, "__unknown__");
    assert_eq!(usage_stats_range_days("7d"), Some(7));
    assert_eq!(usage_stats_range_days("30d"), Some(30));
    assert_eq!(usage_stats_range_days("1d"), None);
}

// ---------- remote-policy ----------
#[test]
fn remote_policy_owner_bypass() {
    let three = vec!["/a".to_string(), "/b".to_string(), "/c".to_string()];
    for owner in [None, Some(""), Some("local")] {
        assert!(assert_remote_project_roots(owner, &three, None).is_ok());
        assert!(assert_remote_task_directories(owner, None, "/anywhere", &["/x".into()]).is_ok());
    }
    // only undefined/""/"local" bypass: whitespace and other hosts do not
    let err = assert_remote_project_roots(Some("  "), &three, None).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-single-root-required");
}
#[test]
fn remote_policy_roots() {
    let one = vec!["/a".to_string()];
    let two = vec!["/a".to_string(), "/b".to_string()];
    let zero: Vec<String> = vec![];
    let err = assert_remote_project_roots(Some("hub"), &two, None).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-single-root-required");
    let err = assert_remote_project_roots(Some("hub"), &zero, None).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-single-root-required");
    // previous with a different root, or with != 1 roots, is immutable
    let prev_other = json!({"roots": [{"rootPath": "/b"}]});
    let err = assert_remote_project_roots(Some("hub"), &one, Some(&prev_other)).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-root-immutable");
    let prev_two = json!({"roots": [{"rootPath": "/a"}, {"rootPath": "/c"}]});
    let err = assert_remote_project_roots(Some("hub"), &one, Some(&prev_two)).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-root-immutable");
    // exact comparison: no normalization ("/a/" != "/a")
    let prev_slash = json!({"roots": [{"rootPath": "/a/"}]});
    let err = assert_remote_project_roots(Some("hub"), &one, Some(&prev_slash)).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-root-immutable");
    let prev_same = json!({"roots": [{"rootPath": "/a"}]});
    assert!(assert_remote_project_roots(Some("hub"), &one, Some(&prev_same)).is_ok());
    assert!(assert_remote_project_roots(Some("hub"), &one, None).is_ok());
}
#[test]
fn remote_policy_task_directories() {
    let project = json!({"roots": [{"rootPath": "/repo"}]});
    let err = assert_remote_task_directories(Some("hub"), None, "/repo", &[]).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-project-required");
    let multi = json!({"roots": [{"rootPath": "/a"}, {"rootPath": "/b"}]});
    let err = assert_remote_task_directories(Some("hub"), Some(&multi), "/a", &[]).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-single-root-required");
    // any additional directory is a second root
    let err = assert_remote_task_directories(Some("hub"), Some(&project), "/repo", &["/repo/sub".into()]).unwrap_err();
    assert_eq!(err.to_string(), "project.remote-single-root-required");
    // workspacePath must equal the root exactly (subdirectories are not allowed)
    let err = assert_remote_task_directories(Some("hub"), Some(&project), "/repo/sub", &[]).unwrap_err();
    assert_eq!(err.to_string(), "project.cwd-not-in-roots");
    assert!(assert_remote_task_directories(Some("hub"), Some(&project), "/repo", &[]).is_ok());
}

// ---------- accountProviderApiClient ----------
#[test]
fn remote_code_semantics() {
    assert!(is_successful_remote_code(&json!({})));
    assert!(is_successful_remote_code(&json!({"code": null})));
    assert!(is_successful_remote_code(&json!({"code": 0})));
    assert!(is_successful_remote_code(&json!({"code": 200})));
    assert!(is_successful_remote_code(&json!({"code": "0"})));
    assert!(is_successful_remote_code(&json!({"code": "200"})));
    assert!(!is_successful_remote_code(&json!({"code": 500})));
    assert!(!is_successful_remote_code(&json!({"code": "500"})));
    assert!(!is_successful_remote_code(&json!({"code": true})));
    assert!(!is_successful_remote_code(&json!({"code": {}})));
}

struct StubHttp {
    status: u16,
    body: String,
    fail: bool,
}
impl HttpClient for StubHttp {
    fn send(&self, _: HttpRequest) -> Result<HttpResponse, String> {
        if self.fail {
            return Err("connection refused".into());
        }
        Ok(HttpResponse { status: self.status, body: self.body.clone() })
    }
}

#[test]
fn fetch_remote_data_paths() {
    let ok = StubHttp { status: 200, body: json!({"code": 0, "data": {"a": 1}}).to_string(), fail: false };
    assert_eq!(fetch_remote_data(&ok, "https://x", 1000).unwrap(), Some(json!({"a": 1})));
    let null_data = StubHttp { status: 200, body: json!({"code": 200, "data": null}).to_string(), fail: false };
    assert_eq!(fetch_remote_data(&null_data, "https://x", 1000).unwrap(), None);
    let biz = StubHttp { status: 200, body: json!({"code": 500, "message": "broken"}).to_string(), fail: false };
    assert_eq!(fetch_remote_data(&biz, "https://x", 1000).unwrap_err(), "remote request failed: broken");
    let biz_no_msg = StubHttp { status: 200, body: json!({"code": 500}).to_string(), fail: false };
    assert_eq!(fetch_remote_data(&biz_no_msg, "https://x", 1000).unwrap_err(), "remote request failed");
    let net = StubHttp { status: 200, body: String::new(), fail: true };
    assert!(fetch_remote_data(&net, "https://x", 1000).unwrap_err().starts_with("remote request error: connection refused"));
}

// ---------- bigmodelSubscriptionProvider ----------
struct SummaryHttp {
    body: Value,
}
impl HttpClient for SummaryHttp {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        let _ = r;
        Ok(HttpResponse { status: 200, body: self.body.to_string() })
    }
}

#[test]
fn bigmodel_summary_personal() {
    let sub = json!({"productId":"p1","productName":"Coding Plan","status":"VALID","inCurrentPeriod":true,"billingCycle":" monthly ","valid":"2026-12-01 00:00:00 ~ 2027-01-01 00:00:00"});
    let http = SummaryHttp { body: json!({"code":200,"data":[sub]}) };
    let r = fetch_bigmodel_subscription_summary(&http, "tok", "https://bigmodel.cn/api/monitor/usage/quota/limit", None, None, 1000, 0);
    match r {
        Entitlement::Available { subscription } => {
            assert_eq!(subscription["productId"], "p1");
            assert_eq!(subscription["billingCycle"], "monthly");
            assert_eq!(subscription["expireTime"], "2027-01-01T00:00:00.000Z");
        }
        _ => panic!("expected available"),
    }
    // no active coding plan -> unavailable
    let http = SummaryHttp { body: json!({"code":200,"data":[]}) };
    assert!(matches!(fetch_bigmodel_subscription_summary(&http, "tok", "https://bigmodel.cn/x", None, None, 1000, 0), Entitlement::Unavailable { .. }));
    // transport/body failure -> unknown
    let http = SummaryHttp { body: json!({"code":500}) };
    assert!(matches!(fetch_bigmodel_subscription_summary(&http, "tok", "https://bigmodel.cn/x", None, None, 1000, 0), Entitlement::Unknown));
    // invalid quota URL -> unknown (caught)
    assert!(matches!(fetch_bigmodel_subscription_summary(&http, "tok", "not a url", None, None, 1000, 0), Entitlement::Unknown));
}

#[test]
fn bigmodel_summary_team() {
    let team = TeamContext { organization_id: "o".into(), project_id: "p".into(), family: "bigmodel".into() };
    let detail = json!({"hasSubscription":true,"status":"EFFECTIVE","memberGrantStatus":"VALID","productId":"tp","productName":"Team Plan","subscribePeriod":"YEARLY","subscribeEndTime":"2027-06-01"});
    let http = SummaryHttp { body: json!({"code":200,"data":detail}) };
    let r = fetch_bigmodel_subscription_summary(&http, "unused", "https://open.bigmodel.cn/api/x", Some(&team), Some(" biz-token "), 1000, 0);
    match r {
        Entitlement::Available { subscription } => {
            assert_eq!(subscription, json!({"productId":"tp","productName":"Team Plan","billingCycle":"yearly","expireTime":"2027-06-01","renewTime":null}));
        }
        _ => panic!("expected available"),
    }
    // missing business token -> unknown without a request
    assert!(matches!(fetch_bigmodel_subscription_summary(&http, "unused", "https://open.bigmodel.cn", Some(&team), Some("  "), 1000, 0), Entitlement::Unknown));
    // expired -> unavailable(expired) passthrough
    let http = SummaryHttp { body: json!({"code":200,"data":{"hasSubscription":true,"status":"EXPIRED"}}) };
    assert!(matches!(fetch_bigmodel_subscription_summary(&http, "u", "https://open.bigmodel.cn", Some(&team), Some("t"), 1000, 0), Entitlement::Unavailable { reason: Some("expired") }));
}

// ---------- connection-membership ----------
#[derive(Default)]
struct Store {
    directory: Mutex<Value>,
    saved: Mutex<Vec<(String, Value)>>,
    binds: Mutex<Vec<(String, Value, String, Option<bool>)>>,
    bind_result: bool,
}
impl RemoteProjectMembershipStore for Store {
    fn read_directory(&self) -> reev_services::ServiceResult<Value> {
        Ok(self.directory.lock().unwrap().clone())
    }
    fn save_host(&self, id: &str, target: &Value) -> reev_services::ServiceResult<Value> {
        self.saved.lock().unwrap().push((id.to_string(), target.clone()));
        Ok(json!({"id": id, "target": target, "membershipId": "m1"}))
    }
    fn bind_host(&self, id: &str, membership_id: &Value, resolved_id: &str, create_distinct_host: Option<bool>) -> reev_services::ServiceResult<bool> {
        self.binds.lock().unwrap().push((id.to_string(), membership_id.clone(), resolved_id.to_string(), create_distinct_host));
        Ok(self.bind_result)
    }
}
#[derive(Default)]
struct Creds {
    map: Mutex<HashMap<String, String>>,
}
impl RemoteCredentialStore for Creds {
    fn load(&self, key: &str) -> reev_services::ServiceResult<Option<String>> {
        Ok(self.map.lock().unwrap().get(key).cloned())
    }
    fn save(&self, key: &str, value: &str) -> reev_services::ServiceResult<()> {
        self.map.lock().unwrap().insert(key.to_string(), value.to_string());
        Ok(())
    }
}
fn server_target() -> Value {
    json!({"kind":"server","url":"https://server.example.com","token":"secret"})
}

#[test]
fn membership_add_saves_token_and_strips_secrets() {
    let store = Store { bind_result: true, ..Default::default() };
    *store.directory.lock().unwrap() = json!({"hosts": [], "entries": []});
    let creds = Creds::default();
    let prepared = prepare_remote_server_connection(&store, &creds, &server_target(), "add").unwrap();
    // token stored under the derived host id, target returned with the token attached
    let (saved_id, saved_target) = store.saved.lock().unwrap()[0].clone();
    assert_eq!(saved_id, "remote:server:server.example.com");
    assert_eq!(saved_target["tokenCredentialKey"], json!(format!("remote-server:{saved_id}:token")));
    assert!(saved_target.get("token").is_none(), "secrets never reach the directory");
    assert_eq!(creds.map.lock().unwrap()[&format!("remote-server:{saved_id}:token")], "secret");
    assert_eq!(prepared.target["token"], "secret");
    assert!(prepared.target.get("tokenCredentialKey").is_none());
    prepared.commit("srv-1").unwrap();
    let binds = store.binds.lock().unwrap();
    assert_eq!(binds[0].2, "remote:server:srv-1");
    assert_eq!(binds[0].3, None);
}

#[test]
fn membership_retain_flows() {
    let store = Store { bind_result: true, ..Default::default() };
    *store.directory.lock().unwrap() = json!({"hosts": [], "entries": []});
    let creds = Creds::default();
    // retain with no existing host
    let err = match prepare_remote_server_connection(&store, &creds, &server_target(), "retain") {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected host-removed"),
    };
    assert_eq!(err, "remote-project.host-removed");
    // existing host found by URL alias; saved serverId + credential key preserved; missing credential rejected
    let host_id = remote_project_host_id_for_target(&server_target(), None).unwrap();
    *store.directory.lock().unwrap() = json!({"hosts": [{"id": host_id, "target": {"kind":"server","url":"https://server.example.com","serverId":"srv-9","tokenCredentialKey":"k1"}, "membershipId": "m2"}], "entries": []});
    let err = match prepare_remote_server_connection(&store, &creds, &server_target(), "retain") {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected credential-unavailable"),
    };
    assert_eq!(err, "remote-project.credential-unavailable");
    creds.save("k1", "tok9").unwrap();
    let prepared = prepare_remote_server_connection(&store, &creds, &server_target(), "retain").unwrap();
    assert_eq!(prepared.target["token"], "tok9");
    assert_eq!(prepared.target["serverId"], "srv-9");
    assert!(store.saved.lock().unwrap().is_empty(), "retain never saves");
    prepared.commit("srv-2").unwrap();
    let binds = store.binds.lock().unwrap();
    assert_eq!(binds[0].1, json!("m2"));
    assert_eq!(binds[0].2, "remote:server:srv-2");
}

#[test]
fn membership_admission() {
    let store = Store { bind_result: true, ..Default::default() };
    *store.directory.lock().unwrap() = json!({"hosts": [], "entries": []});
    let profile = json!({"target": {"kind":"server","url":"https://server.example.com"}});
    // retain with no host -> host-removed
    assert!(match create_remote_project_connection_admission(&store, &profile, "retain", false) {
        Err(e) => e.to_string() == "remote-project.host-removed",
        Ok(_) => false,
    });
    let admission = create_remote_project_connection_admission(&store, &profile, "add", true).unwrap();
    assert_eq!(store.saved.lock().unwrap().len(), 1);
    admission.commit("srv-3").unwrap();
    let binds = store.binds.lock().unwrap();
    assert_eq!(binds[0].2, "remote:server:srv-3");
    assert_eq!(binds[0].3, Some(true));
    // bind failure surfaces host-removed
    let store2 = Store { bind_result: false, ..Default::default() };
    *store2.directory.lock().unwrap() = json!({"hosts": [], "entries": []});
    let admission = create_remote_project_connection_admission(&store2, &profile, "add", false).unwrap();
    assert_eq!(admission.commit("srv-3").map_err(|e| e.to_string()), Err("remote-project.host-removed".to_string()));
}

#[test]
fn membership_host_id_and_strip() {
    // ssh identity includes normalized host/port/user
    let ssh = json!({"kind":"ssh","host":"Example.COM","port":2222,"username":"me","password":"pw","privateKeyPassphrase":"pp"});
    let id = remote_project_host_id_for_target(&ssh, None).unwrap();
    assert_eq!(id, "remote:ssh:example.com:2222:me");
    let stripped = strip_remote_target_secrets(&ssh);
    assert!(stripped.get("password").is_none() && stripped.get("privateKeyPassphrase").is_none());
    assert!(strip_remote_target_secrets(&server_target()).get("token").is_none());
    // invalid target -> invalid-host-identity
    let err = remote_project_host_id_for_target(&json!({"kind":"nope"}), None).unwrap_err();
    assert_eq!(err.to_string(), "remote-project.invalid-host-identity");
    // source server id wins over the target
    let id = remote_project_host_id_for_target(&server_target(), Some("My Server")).unwrap();
    assert_eq!(id, "remote:server:my-server");
}

// ---------- workspace-settings ----------
fn local_project(path: &str) -> Value {
    json!({"roots": [{"rootPath": path}]})
}
#[test]
fn workspace_settings_local_only() {
    let dir = json!({"hosts": [], "entries": []});
    let projects = json!([local_project("/a"), local_project("/b"), local_project("/a"), {"deleted": true, "roots": [{"rootPath": "/dead"}]}]);
    let out = project_workspace_settings(&projects, &dir, &json!({})).unwrap();
    assert_eq!(out["lastWorkspaceSession"], json!([
        {"kind":"local","workspacePath":"/a","workspacePurpose":"project"},
        {"kind":"local","workspacePath":"/b","workspacePurpose":"project"},
    ]));
    assert_eq!(out["recentProjects"], json!(["/a", "/b"]));
    assert_eq!(out["lastActiveWorkspace"], Value::Null);
    assert_eq!(out["lastActiveTabIndex"], 0);
}

fn remote_dir() -> Value {
    json!({
        "hosts": [{"id": "remote:server:srv", "target": {"kind":"server","url":"https://server.example.com","serverId":"srv"}, "lastOpenedAt": 7}],
        "entries": [
            {"hostId": "remote:server:srv", "roots": [{"rootPath": "/work/a"}, {"rootPath": "/work/b"}], "legacyWorkspace": null},
            {"hostId": "remote:server:srv", "roots": [{"rootPath": "/work/a"}], "legacyWorkspace": null},
            {"hostId": "ghost", "roots": [{"rootPath": "/nowhere"}]}
        ]
    })
}
#[test]
fn workspace_settings_remote_projection() {
    let out = project_workspace_settings(&json!([local_project("/local")]), &remote_dir(), &json!({})).unwrap();
    let session = out["lastWorkspaceSession"].as_array().unwrap();
    assert_eq!(session.len(), 3, "local + 2 deduped remote paths (second /work/a entry, ghost host skipped)");
    let remote_a = &session[1];
    assert_eq!(remote_a["kind"], "remote");
    assert_eq!(remote_a["workspacePath"], "/work/a");
    assert_eq!(remote_a["workspaceIdentity"], "remote:server:srv:/work/a");
    assert_eq!(remote_a["workspacePurpose"], "project");
    assert_eq!(remote_a["lastOpenedAt"], 7);
    assert_eq!(remote_a["lastConnectionStatus"], "connected");
    assert_eq!(remote_a["target"]["serverId"], "srv");
    // active selection falls back to the session entry at lastActiveTabIndex
    let settings = json!({"lastActiveTabIndex": 1, "lastWorkspaceSession": [{"kind":"local","workspacePath":"/local"},{"kind":"remote","workspacePath":"/work/b","workspaceIdentity":"remote:server:srv:/work/b","workspacePurpose":"project"}]});
    let out = project_workspace_settings(&json!([local_project("/local")]), &remote_dir(), &settings).unwrap();
    let active = &out["lastActiveWorkspace"];
    assert_eq!(active["kind"], "remote");
    assert_eq!(active["workspaceIdentity"], "remote:server:srv:/work/b");
    assert_eq!(active["target"]["url"], "https://server.example.com");
    assert_eq!(out["lastActiveTabIndex"], 2, "local + a + b");
}
#[test]
fn workspace_settings_active_rules() {
    let dir = remote_dir();
    // explicit null active: stays null, index 0
    let out = project_workspace_settings(&json!([]), &dir, &json!({"lastActiveWorkspace": null})).unwrap();
    assert_eq!(out["lastActiveWorkspace"], Value::Null);
    assert_eq!(out["lastActiveTabIndex"], 0);
    // remote active whose host is gone and purpose is not conversation -> null
    let settings = json!({"lastActiveWorkspace": {"kind":"remote","workspacePath":"/work/a","workspaceIdentity":"remote:server:gone:/work/a","workspacePurpose":"project"}});
    let out = project_workspace_settings(&json!([]), &dir, &settings).unwrap();
    assert_eq!(out["lastActiveWorkspace"], Value::Null);
    // a stale SERVER-kind identity gets no route fallback: conversation purpose or not, it is null
    let settings = json!({"lastActiveWorkspace": {"kind":"remote","workspacePath":"/work/a","workspaceIdentity":"remote:server:gone:/work/a","workspacePurpose":"conversation","target":{"kind":"server","url":"https://server.example.com","serverId":"srv"}}});
    let out = project_workspace_settings(&json!([]), &dir, &settings).unwrap();
    assert_eq!(out["lastActiveWorkspace"], Value::Null);
    // a conversation whose host is found is kept even without retention
    let settings = json!({"lastActiveWorkspace": {"kind":"remote","workspacePath":"/elsewhere","workspaceIdentity":"remote:server:srv:/elsewhere","workspacePurpose":"conversation"}});
    let out = project_workspace_settings(&json!([]), &dir, &settings).unwrap();
    assert_eq!(out["lastActiveWorkspace"]["workspaceIdentity"], "remote:server:srv:/elsewhere");
    // a stale NON-server identity falls back to routing by target; one match -> kept + rewritten
    let settings = json!({"lastActiveWorkspace": {"kind":"remote","workspacePath":"/work/a","workspaceIdentity":"remote:ssh:old-host:22:me:/work/a","workspacePurpose":"project","target":{"kind":"server","url":"https://server.example.com","serverId":"srv"}}});
    let out = project_workspace_settings(&json!([]), &dir, &settings).unwrap();
    assert_eq!(out["lastActiveWorkspace"]["workspaceIdentity"], "remote:server:srv:/work/a");
    // legacy identity strings that parse as server-kind are rebuilt from path+target
    let dir_legacy = json!({
        "hosts": [{"id": "remote:server:srv", "target": {"kind":"server","url":"https://server.example.com","serverId":"srv"}}],
        "entries": [{"hostId": "remote:server:srv", "roots": [], "legacyWorkspace": {"workspacePath": "/work/leg", "workspaceIdentity": "remote:server:old:/old", "lastOpenedAt": 3, "lastConnectionStatus": "error"}}]
    });
    let out = project_workspace_settings(&json!([]), &dir_legacy, &json!({})).unwrap();
    let entry = &out["lastWorkspaceSession"][0];
    assert_eq!(entry["workspaceIdentity"], "remote:server:srv:/work/leg");
    assert_eq!(entry["lastOpenedAt"], 3);
    assert_eq!(entry["lastConnectionStatus"], "error");
}

// ---------- zcodeMcpQuotaProvider ----------
fn scope(family: &str, team: Option<(&str, &str)>) -> McpQuotaScope {
    match team {
        Some((o, p)) => McpQuotaScope { provider_family: family.into(), target_type: McpQuotaTargetType::Team, organization_id: Some(o.into()), project_id: Some(p.into()) },
        None => McpQuotaScope { provider_family: family.into(), target_type: McpQuotaTargetType::Personal, organization_id: None, project_id: None },
    }
}
fn request(family: &str, org: Option<&str>, proj: Option<&str>) -> McpQuotaRequestScope {
    McpQuotaRequestScope { provider_family: family.into(), organization_id: org.map(str::to_string), project_id: proj.map(str::to_string) }
}
#[test]
fn mcp_scope_matching() {
    assert!(matches_mcp_quota_scope(&scope("zai", None), &request("zai", None, None)));
    assert!(!matches_mcp_quota_scope(&scope("zai", None), &request("bigmodel", None, None)));
    assert!(!matches_mcp_quota_scope(&scope("zai", Some(("o", "p"))), &request("zai", None, None)));
    assert!(!matches_mcp_quota_scope(&scope("zai", None), &request("zai", Some("o"), Some("p"))));
    assert!(matches_mcp_quota_scope(&scope("zai", Some((" o ", "p"))), &request("zai", Some("o"), Some(" p "))));
    assert!(!matches_mcp_quota_scope(&scope("zai", Some(("o", "p"))), &request("zai", Some("o"), Some("q"))));
    // only one of org/project set counts as personal
    assert!(matches_mcp_quota_scope(&scope("zai", None), &request("zai", Some("o"), None)));
}
#[test]
fn mcp_aggregate_limit_mapping() {
    let limit = build_mcp_quota_aggregate_limit(&json!({"used": 25, "limit": 100, "remaining": 75}), Some(123.0)).unwrap();
    assert_eq!(limit["type"], "MCP_USAGE_LIMIT");
    assert_eq!(limit["currentValue"].as_f64(), Some(25.0));
    assert_eq!(limit["usage"].as_f64(), Some(25.0));
    assert_eq!(limit["remaining"].as_f64(), Some(75.0));
    assert_eq!(limit["percentage"].as_f64(), Some(25.0));
    assert_eq!(limit["nextResetTime"].as_f64(), Some(123.0));
    assert_eq!(limit["usageDetails"], json!([]));
    // corrupt data clamps
    let limit = build_mcp_quota_aggregate_limit(&json!({"used": -5, "limit": 100, "remaining": 250}), None).unwrap();
    assert_eq!(limit["remaining"].as_f64(), Some(100.0));
    assert_eq!(limit["percentage"], 0.0);
    assert!(limit.get("nextResetTime").is_none());
    // no usable limit -> no bar
    assert!(build_mcp_quota_aggregate_limit(&json!({"used": 0, "limit": 0, "remaining": 0}), None).is_none());
    assert!(build_mcp_quota_aggregate_limit(&json!({"used": 1, "limit": -3, "remaining": 0}), None).is_none());
}

struct FixedSource(Result<McpCredentialOutcome, String>);
impl OfficialMcpCredentialSource for FixedSource {
    fn resolve(&self) -> Result<McpCredentialOutcome, String> {
        match &self.0 {
            Ok(o) => Ok(o.clone()),
            Err(e) => Err(e.clone()),
        }
    }
}
fn ok_source() -> FixedSource {
    FixedSource(Ok(McpCredentialOutcome::Ok(OfficialMcpCredentialSnapshot {
        provider_family: "zai".into(),
        plan_scope: Some(OfficialMcpPlanScope::Personal),
        auth_headers: vec![("authorization".into(), "Bearer t".into())],
    })))
}

#[test]
fn mcp_fetch_degradations() {
    let env: HashMap<String, String> = HashMap::new();
    let http = SummaryHttp { body: json!({"code":0,"data":{"server_time":1000,"next_refresh_at":2000,"level":" pro ","total_usage":{"used":10,"limit":100,"remaining":90}}}) };
    let req = request("zai", None, None);
    // happy path
    let snap = fetch_mcp_quota_snapshot(&http, &ok_source(), &env, &req).unwrap().unwrap();
    assert_eq!(snap.server_time_ms, 1_000_000.0);
    assert_eq!(snap.level.as_deref(), Some("pro"));
    assert_eq!(snap.aggregate["nextResetTime"], 2_000_000.0);
    assert_eq!(snap.scope, scope("zai", None));
    // credential failures: resolve error, unavailable, missing scope, family mismatch
    assert!(fetch_mcp_quota_snapshot(&http, &FixedSource(Err("io".into())), &env, &req).unwrap().is_none());
    assert!(fetch_mcp_quota_snapshot(&http, &FixedSource(Ok(McpCredentialOutcome::Unavailable { reason: "official_auth_plan_required".into() })), &env, &req).unwrap().is_none());
    let no_scope = FixedSource(Ok(McpCredentialOutcome::Ok(OfficialMcpCredentialSnapshot { provider_family: "zai".into(), plan_scope: None, auth_headers: vec![] })));
    assert!(fetch_mcp_quota_snapshot(&http, &no_scope, &env, &req).unwrap().is_none());
    assert!(fetch_mcp_quota_snapshot(&http, &ok_source(), &env, &request("bigmodel", None, None)).unwrap().is_none());
    // transport failure / business failure / missing total_usage / bad schema
    let net = StubHttp { status: 200, body: String::new(), fail: true };
    assert!(fetch_mcp_quota_snapshot(&net, &ok_source(), &env, &req).unwrap().is_none());
    let http = SummaryHttp { body: json!({"code":1000,"msg":"storage"}) };
    assert!(fetch_mcp_quota_snapshot(&http, &ok_source(), &env, &req).unwrap().is_none());
    let http = SummaryHttp { body: json!({"code":0,"data":{"server_time":1}}) };
    assert!(fetch_mcp_quota_snapshot(&http, &ok_source(), &env, &req).unwrap().is_none());
    let http = SummaryHttp { body: json!({"data":{"server_time":1}}) };
    assert!(fetch_mcp_quota_snapshot(&http, &ok_source(), &env, &req).unwrap().is_none());
    let http = SummaryHttp { body: json!({"code":0,"data":{"server_time":"x","total_usage":{"used":1,"limit":2,"remaining":1}}}) };
    assert!(fetch_mcp_quota_snapshot(&http, &ok_source(), &env, &req).unwrap().is_none());
}
