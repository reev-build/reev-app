#![allow(clippy::type_complexity)]
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use reev_services::usage_stats::*;
use reev_services::ServiceResult;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct Mock(Mutex<Vec<(String, Vec<(String, String)>)>>);
impl HttpClient for Mock {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        self.0.lock().unwrap().push((r.url.clone(), r.headers.clone()));
        let body = if r.url.contains("model-usage") { json!({"code":200,"success":true,"data":{"x_time":[],"modelCallCount":[],"tokensUsage":[],"totalUsage":{}}}) }
        else if r.url.contains("tool-usage") { json!({"success":true,"code":200}) }
        else if r.url.contains("model-performance") { json!({"code":200,"data":{"proMaxDecodeSpeed":[10.0,null,42.5,0]}}) }
        else { json!({"code":500,"msg":"boom"}) };
        Ok(HttpResponse { status: 200, body: body.to_string() })
    }
}
struct A(Option<TeamContext>);
impl UsageAuth for A {
    fn resolve(&self, _: &AuthRequest) -> ServiceResult<Option<ResolvedAuth>> {
        Ok(Some(ResolvedAuth { authorization: "k".into(), quota_url: "https://bigmodel.cn/api/monitor/usage/quota/limit".into(), team: self.0.clone(), provider_id: "account:bigmodel-individual-coding-plan".into(), provider_name: "BM".into() }))
    }
}
fn svc(team: Option<TeamContext>) -> (UsageStatsService, Arc<Mock>) {
    let m = Arc::new(Mock(Mutex::new(vec![])));
    (UsageStatsService::new(m.clone(), Arc::new(A(team)), HashMap::new()), m)
}

#[test]
fn urls_and_headers() {
    let r = ResolvedAuth { authorization: "k".into(), quota_url: "https://bigmodel.cn/api/monitor/usage/quota/limit".into(), team: Some(TeamContext { organization_id: "o".into(), project_id: "p".into(), family: "bigmodel".into() }), provider_id: "x".into(), provider_name: "x".into() };
    assert_eq!(build_usage_monitor_url(&r, "model-usage", "a b", "c").unwrap(), "https://bigmodel.cn/api/monitor/usage/model-usage?type=2&startTime=a+b&endTime=c");
    assert_eq!(build_credit_usage_url(&r, "activity", "s", "e", Some("MCP")).unwrap(), "https://bigmodel.cn/api/monitor/credit-usage/activity?type=3&startTime=s&endTime=e&usageType=MCP");
}
#[test]
fn envelope() {
    assert!(is_successful_envelope(&json!({"success":true})));
    assert!(!is_successful_envelope(&json!({"code":401})));
    assert!(read_monitor_data(&json!({"code":200,"msg":"m"}), "f", true).is_ok());
    assert!(read_monitor_data(&json!({"code":200}), "f", false).is_err());
    assert!(read_monitor_data(&json!({"code":500,"msg":"bad"}), "f", true).unwrap_err().to_string().contains("bad"));
}
#[test]
fn snapshot_and_tps_and_errors() {
    let (s, m) = svc(None);
    let v = s.call("getSnapshot", &[json!({"range":"7d"})]).unwrap();
    assert_eq!(v["sourceProvider"]["id"], "account:bigmodel-individual-coding-plan");
    assert!(m.0.lock().unwrap().iter().all(|(_, h)| h[0] == ("authorization".to_string(), "k".to_string())));
    let req = json!({"preferredProviderId":"account:bigmodel-individual-coding-plan"});
    assert_eq!(s.call("getCodingPlanRegularTps", std::slice::from_ref(&req)).unwrap(), json!(42.5));
    let n = m.0.lock().unwrap().len();
    s.call("getCodingPlanRegularTps", &[req]).unwrap();
    assert_eq!(m.0.lock().unwrap().len(), n, "cached");
    assert!(s.call("getCodingPlanUsageSnapshot", &[json!({"preferredProviderId":"openai"})]).unwrap_err().to_string().contains("no_bigmodel_api_key"));
    assert!(s.call("nope", &[]).is_err());
    let _: Value = Value::Null;
}
