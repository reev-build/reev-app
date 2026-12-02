use reev_services::cipher::Cipher;
use reev_services::coding_plan::CodingPlanSubscriptionService;
use reev_services::credential::CredentialService;
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<(String, String, Vec<(String, String)>, Option<String>)>>>;
struct Mock { routes: Vec<(&'static str, u16, String)>, log: Log }
impl HttpClient for Mock {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        self.log.lock().unwrap().push((r.method.into(), r.url.clone(), r.headers.clone(), r.body.clone()));
        for (pat, st, body) in &self.routes {
            if r.url.contains(pat) { return Ok(HttpResponse { status: *st, body: body.clone() }); }
        }
        Ok(HttpResponse { status: 404, body: "{}".into() })
    }
}
fn svc(routes: Vec<(&'static str, u16, Value)>, logins: &[(&str, &str)]) -> (tempfile::TempDir, CodingPlanSubscriptionService, Log) {
    let d = tempfile::tempdir().unwrap();
    let cs = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
    for (k, v) in logins { cs.save(k, v).unwrap(); }
    let log: Log = Default::default();
    let m = Mock { routes: routes.into_iter().map(|(p, s, b)| (p, s, b.to_string())).collect(), log: log.clone() };
    (d, CodingPlanSubscriptionService::new(Arc::new(m), cs, HashMap::new()), log)
}
fn code(r: Result<Value, reev_services::ServiceError>) -> String {
    match r.unwrap_err() { reev_services::ServiceError::Project(m) => m, e => e.to_string() }
}

#[test]
fn auth_required_and_zai_guards() {
    let (_d, s, log) = svc(vec![], &[]);
    assert_eq!(code(s.call("checkPendingOrders", &[])), "bigmodel_oauth_required");
    assert_eq!(code(s.call("queryStripeCards", &[json!({"providerId": "account:zai-individual-coding-plan"})])), "zai_oauth_required");
    assert!(log.lock().unwrap().is_empty());
    let (_d, s, _) = svc(vec![], &[("oauth:zai:access_token", "zt")]);
    assert_eq!(code(s.call("createSign", &[json!({"bizId": "b", "providerId": "account:zai-individual-coding-plan"})])), "coding_plan_zai_overseas_payment_required");
    assert_eq!(code(s.call("queryStripeCards", &[])), "bigmodel_oauth_required");
    // stale zcode JWT stored as the bigmodel token
    let (_d, s, _) = svc(vec![], &[("oauth:bigmodel:access_token", "j"), ("zcodejwttoken", "j")]);
    assert_eq!(code(s.call("getEnterpriseBalance", &[])), "bigmodel_oauth_required");
}

#[test]
fn bigmodel_requests_and_envelope() {
    let (_d, s, log) = svc(vec![
        ("/pay/create-sign", 200, json!({"code": 200, "data": {"url": "u"}})),
        ("/pay/check?", 200, json!({"code": 200, "data": "PAID"})),
        ("/pay/preview", 200, json!({"code": 500, "msg": "nope"})),
        ("/order/N%2F1/cancel", 200, json!({"success": true, "data": {"ok": true}})),
    ], &[("oauth:bigmodel:access_token", "tok")]);
    assert_eq!(s.call("createSign", &[json!({"bizId": "b1"})]).unwrap(), json!({"url": "u"}));
    {
        let l = log.lock().unwrap();
        assert_eq!(l[0].1, "https://bigmodel.cn/api/biz/pay/create-sign");
        assert!(l[0].2.contains(&("Authorization".into(), "tok".into())));
        assert_eq!(serde_json::from_str::<Value>(l[0].3.as_ref().unwrap()).unwrap(), json!({"bizId": "b1", "payType": "ALI", "renew": null, "isDelay": 0, "effectiveTime": null}));
    }
    assert_eq!(s.call("checkPayment", &[json!({"bizId": "a b"})]).unwrap(), json!({"status": "PAID"}));
    let u = log.lock().unwrap()[1].1.clone();
    assert!(u.ends_with("/api/biz/pay/check?bizId=a+b"), "{u}");
    assert_eq!(code(s.call("preview", &[json!({"productId": "p"})])), "nope");
    assert_eq!(s.call("cancelEnterpriseOrder", &[json!({"orderNo": "N/1"})]).unwrap(), json!({"ok": true}));
}

#[test]
fn html_error_pages_become_system_busy() {
    let (_d, s, _) = svc(vec![("/pay/check-pending", 403, Value::String("<!DOCTYPE html><html>blocked</html>".into()))], &[("oauth:bigmodel:access_token", "t")]);
    assert_eq!(code(s.call("checkPendingOrders", &[])), "coding_plan_system_busy");
}

#[test]
fn client_config_snapshot_and_getters() {
    let cfg = json!({"code": 0, "data": {"configs": {
        "codingPlanStaticProducts": {"builtin:bigmodel-coding-plan": [{"productId": "x"}], "account:zai-individual-coding-plan": []},
        "forceUpdate": {"minimalVersion": " 1.2.3 "},
        "startPlanPreview": {"planId": "sp", "name": "Start", "entitlements": [{"grantUnits": 1, "meter": "m", "period": "p", "showName": "s", "unitType": "u"}, {"grantUnits": "bad"}]},
        "offPeak": {"enable_offpeak_task": true},
        "dynamicWorkflow": {"mode": "onDemand"},
        "codingPlanBillingDiscount": {"rate": 0.8}
    }}});
    let (_d, s, log) = svc(vec![("/api/v1/client/configs", 200, cfg)], &[]);
    let p = s.call("getStaticProducts", &[]).unwrap();
    assert!(p.get("builtin:bigmodel-coding-plan").is_none());
    assert_eq!(p["account:bigmodel-individual-coding-plan"], json!([{"productId": "x"}]));
    assert_eq!(s.call("getForceUpdateConfig", &[]).unwrap(), json!({"minimalVersion": "1.2.3"}));
    assert_eq!(s.call("getStartPlanPreview", &[]).unwrap()["entitlements"].as_array().unwrap().len(), 1);
    assert_eq!(s.call("getBillingDiscount", &[]).unwrap(), json!({"rate": 0.8}));
    assert_eq!(s.call("getDynamicWorkflowClientConfig", &[]).unwrap(), json!({"mode": "onDemand", "enabled": true, "source": "remote", "offeredMode": "onDemand"}));
    // off-peak needs a model: no view supplied -> disabled
    assert_eq!(s.call("getOffPeakClientConfig", &[]).unwrap()["enabled"], false);
    assert_eq!(s.call("getModelContextBudgetStrategy", &[]).unwrap(), json!("preflight-v1"));
    assert_eq!(code(s.call("getStaticTeamProducts", &[])), "ZCode client config missing Coding Plan team products");
    assert_eq!(log.lock().unwrap().len(), 1, "one fetch serves every getter within the TTL");
    assert!(log.lock().unwrap()[0].1.starts_with("https://zcode.z.ai/api/v1/client/configs?app_version="));
    s.call("getOffPeakClientConfig", &[json!({"forceRefresh": true})]).unwrap();
    assert_eq!(log.lock().unwrap().len(), 2);
}

#[test]
fn manual_claim_flow() {
    let (_d, s, _) = svc(vec![], &[]);
    assert_eq!(s.call("claimManualPlan", &[json!({"planId": "p"})]).unwrap(), json!({"success": false, "code": 401, "message": ""}));
    let ok = json!({"code": "0", "msg": " done ", "data": {"server_time": 10, "plan": {"user_plan_id": "u", "plan_id": "", "status": "ACTIVE", "starts_at": 1, "ends_at": 2, "entitlements": [{"entitlement_id": "e", "show_name": "S", "effective_at": 3}, {"entitlement_id": ""}]}}});
    let (_d, s, log) = svc(vec![("/billing/claim", 200, ok), ("/billing/preview", 200, json!({"code": 0, "data": {"server_time": 5, "plans": [{"plan_id": "a", "entitlements": [{"entitlement_id": "e1", "grant_units": 7}]}, {"plan_id": " "}]}}))], &[("zcodejwttoken", "jwt")]);
    let r = s.call("claimManualPlan", &[json!({"planId": "wanted"})]).unwrap();
    assert_eq!(r["success"], true);
    assert_eq!(r["serverTime"], 10000.0);
    assert_eq!(r["plan"]["planId"], "wanted");
    assert_eq!(r["plan"]["entitlements"].as_array().unwrap().len(), 1);
    assert!(log.lock().unwrap()[0].2.contains(&("Authorization".into(), "Bearer jwt".into())));
    let p = s.call("getManualClaimPlanPreviews", &[]).unwrap();
    assert_eq!(p["plans"].as_array().unwrap().len(), 1);
    assert_eq!(p["plans"][0]["name"], "a");
    assert_eq!(p["plans"][0]["entitlements"][0]["grantUnits"], 7.0);
    assert_eq!(p["serverTime"], 5000.0);
}

#[test]
fn enterprise_pricing_enriches_team_projects_and_prewarms_keys() {
    let pricing = json!({"code": 200, "data": {"productList": [
        {"productId": "a", "tier": "LITE", "subscribed": false},
        {"productId": "b", "tier": "PRO", "subscribeMode": "ONE_TIME", "subscribePeriod": "MONTHLY"}
    ]}});
    let info = json!({"data": {"organizations": [{"organizationId": "o1", "organizationName": "Org", "projects": [
        {"projectId": "p1", "projectName": "P", "projectType": 2}, {"projectId": "p0", "projectType": 1}]}]}});
    let keys_list = json!({"code": 200, "data": [{"name": "zcode-team-api-key", "keyType": 2, "apiKey": "k"}]});
    let (_d, s, log) = svc(vec![
        ("/enterprise/v2/pricing", 200, pricing), ("/customer/getCustomerInfo", 200, info),
        ("/organization/o1/projects/p1/api_keys", 200, keys_list),
    ], &[("oauth:bigmodel:access_token", "tok")]);
    let r = s.call("getEnterprisePricing", &[]).unwrap();
    let b = &r["productList"][1];
    assert_eq!(b["subscribed"], true);
    assert_eq!(b["projectId"], "p1");
    assert_eq!(b["apiKeyStatus"], "available");
    assert_eq!(b["teamProjects"][0]["apiKeyStatus"], "available");
    assert_eq!(r["productList"][0].get("projectId"), None);
    let l = log.lock().unwrap();
    let keyreq = l.iter().find(|x| x.1.contains("api_keys")).unwrap();
    assert!(keyreq.2.contains(&("bigmodel-organization".into(), "o1".into())));
}

#[test]
fn unauthenticated_pricing_needs_no_login() {
    let (_d, s, log) = svc(vec![("/campaign/partner/enterprise/pricing", 200, json!({"code": 200, "data": {"productList": []}}))], &[]);
    assert_eq!(s.call("getEnterprisePricing", &[json!({"authenticated": false})]).unwrap(), json!({"productList": []}));
    assert!(log.lock().unwrap()[0].2.is_empty());
}
