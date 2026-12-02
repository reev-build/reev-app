#![allow(clippy::type_complexity)]
use reev_services::account_auth::Family;
use reev_services::coding_plan_availability::*;
use reev_services::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

/// Queue-backed mock; each request pops the next response and records the request.
struct MockHttp {
    responses: Mutex<Vec<Result<FullHttpResponse, String>>>,
    requests: Mutex<Vec<(String, String, Vec<(String, String)>)>>,
}
impl MockHttp {
    fn new(responses: Vec<Result<FullHttpResponse, String>>) -> Self {
        let mut r = responses;
        r.reverse();
        Self { responses: Mutex::new(r), requests: Mutex::new(vec![]) }
    }
    fn json(status: u16, body: Value) -> Result<FullHttpResponse, String> {
        Ok(FullHttpResponse { status, headers: vec![], body: body.to_string().into_bytes() })
    }
    fn take_requests(&self) -> Vec<(String, String, Vec<(String, String)>)> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}
impl HttpClient for MockHttp {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, String> {
        self.send_full(req).map(|r| HttpResponse { status: r.status, body: String::from_utf8_lossy(&r.body).into_owned() })
    }
    fn send_full(&self, req: HttpRequest) -> Result<FullHttpResponse, String> {
        self.requests.lock().unwrap().push((req.method.into(), req.url.clone(), req.headers.clone()));
        self.responses.lock().unwrap().pop().unwrap_or_else(|| Err("no queued response".into()))
    }
}

fn env() -> HashMap<String, String> {
    HashMap::new()
}
fn loader<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
}
fn ctx<'a>(
    client: Option<&'a dyn HttpClient>,
    credentials: Option<&'a dyn CredentialLoader>,
    selections: Option<&'a Value>,
    env: &'a HashMap<String, String>,
) -> AvailabilityContext<'a> {
    AvailabilityContext { api_client: client, credentials, selections, env, balance_cache: None }
}

#[test]
fn bearer_prefix_stripping_matches_the_regex() {
    assert_eq!(strip_bearer("Bearer abc.def.ghi"), "abc.def.ghi");
    assert_eq!(strip_bearer("bearer   x y"), "x y");
    assert_eq!(strip_bearer("bearer"), "bearer");
    assert_eq!(strip_bearer("BearerXYZ"), "BearerXYZ");
    assert_eq!(strip_bearer("  pat-token  "), "pat-token");
}
fn strip_bearer(v: &str) -> String {
    // Exercise through the subscription-list path's normalization indirectly:
    // replicate the public behavior via a provider with no client (Unknown means
    // it did not request) — instead assert via fetch_personal header recording below.
    // Direct access: the helper is private, so we go through validate with a mock.
    let http = MockHttp::new(vec![MockHttp::json(200, json!({"data": []}))]);
    let e = env();
    let provider = AvailabilityProvider {
        provider_id: "p".into(),
        family: Family::BigModel,
        plan_kind: PlanKind::IndividualCodingPlan,
        api_key: Some(v.to_string()),
    };
    let c = ctx(Some(&http), None, None, &e);
    let _ = validate_coding_plan_provider_availability(&provider, &c).unwrap();
    let reqs = http.take_requests();
    reqs[0]
        .2
        .iter()
        .find(|(k, _)| k == "Authorization")
        .map(|(_, val)| val.clone())
        .unwrap_or_default()
}

#[test]
fn personal_entitlement_contract() {
    // Active coding entry wins over unrelated entries.
    let http = MockHttp::new(vec![MockHttp::json(
        200,
        json!({"code": 0, "data": [
            {"productName": "other"},
            {"productId": "coding-plan", "status": "VALID", "inCurrentPeriod": true},
        ]}),
    )]);
    let r = fetch_personal_coding_plan_entitlement(&http, "tok", "https://x/", 1000).unwrap();
    assert!(matches!(r, Entitlement::Available { .. }));

    // Malformed coding entry keeps the outcome unknown (never "not subscribed").
    let http = MockHttp::new(vec![MockHttp::json(
        200,
        json!({"data": [{"productId": "coding-plan", "inCurrentPeriod": true}]}),
    )]);
    let r = fetch_personal_coding_plan_entitlement(&http, "tok", "https://x/", 1000).unwrap();
    assert_eq!(r, Entitlement::Unknown);

    // Only unrelated entries -> definitively unavailable.
    let http = MockHttp::new(vec![MockHttp::json(200, json!({"data": [{"productName": "video"}]}))]);
    let r = fetch_personal_coding_plan_entitlement(&http, "tok", "https://x/", 1000).unwrap();
    assert_eq!(r, Entitlement::Unavailable { reason: None });

    // Failed envelope is unknown, not unsubscribed.
    let http = MockHttp::new(vec![MockHttp::json(200, json!({"success": false, "data": []}))]);
    let r = fetch_personal_coding_plan_entitlement(&http, "tok", "https://x/", 1000).unwrap();
    assert_eq!(r, Entitlement::Unknown);

    // Blank authorization never issues a request.
    let http = MockHttp::new(vec![]);
    let r = fetch_personal_coding_plan_entitlement(&http, "   ", "https://x/", 1000).unwrap();
    assert_eq!(r, Entitlement::Unknown);
    assert!(http.take_requests().is_empty());
}

#[test]
fn team_entitlement_state_machine() {
    let cases = [
        (json!({"hasSubscription": false}), Entitlement::Unavailable { reason: None }),
        (json!({"hasSubscription": true, "status": "EXPIRED"}), Entitlement::Unavailable { reason: Some("expired") }),
        (json!({"hasSubscription": true, "status": "EFFECTIVE", "memberGrantStatus": "UNASSIGNED"}), Entitlement::Unavailable { reason: Some("unassigned") }),
        (json!({"hasSubscription": true, "status": "EFFECTIVE", "memberGrantStatus": "VALID"}), Entitlement::Available { subscription: json!({"hasSubscription": true, "status": "EFFECTIVE", "memberGrantStatus": "VALID"}) }),
        (json!({"hasSubscription": true, "status": "PENDING", "memberGrantStatus": "VALID"}), Entitlement::Unknown),
        (json!({"status": "EFFECTIVE"}), Entitlement::Unknown),
    ];
    for (data, expected) in cases {
        let http = MockHttp::new(vec![MockHttp::json(200, json!({"code": 200, "data": data}))]);
        let r = fetch_team_coding_plan_entitlement(&http, "tok", "https://host/", "org", "proj", 1000).unwrap();
        assert_eq!(r, expected, "data: {data}");
        let reqs = http.take_requests();
        assert_eq!(reqs[0].1, "https://host/api/biz/team/subscribe/product/querySubscribeDetail");
        assert!(reqs[0].2.contains(&("bigmodel-organization".into(), "org".into())));
        assert!(reqs[0].2.contains(&("bigmodel-project".into(), "proj".into())));
    }
}

#[test]
fn bigmodel_start_plan_jwt_resolution() {
    let pairs = [("oauth:active_provider", "bigmodel"), ("zcodejwttoken", "jwt-1")];
    let l = loader(&pairs);
    assert_eq!(resolve_bigmodel_start_plan_zcode_jwt(Some(&l), Some("key"), false), "jwt-1");
    // Active provider is not bigmodel and no trust override -> provider key copy.
    let pairs = [("oauth:active_provider", "zai"), ("zcodejwttoken", "jwt-1")];
    let l = loader(&pairs);
    assert_eq!(resolve_bigmodel_start_plan_zcode_jwt(Some(&l), Some("  key-2 "), false), "key-2");
    // Trust override reads the cached JWT regardless of active provider.
    assert_eq!(resolve_bigmodel_start_plan_zcode_jwt(Some(&l), Some("key-2"), true), "jwt-1");
    assert_eq!(resolve_bigmodel_start_plan_zcode_jwt(None, None, false), "");
}

#[test]
fn balance_url_carries_app_version() {
    let url = build_zai_start_plan_balance_url(&env()).unwrap();
    assert!(url.ends_with("/api/v1/zcode-plan/billing/balance?app_version=3.4.0"), "{url}");
}

#[test]
fn balance_model_ids_normalize_and_dedupe() {
    let payload = json!({"data": {"balances": [
        {"capabilities": ["model: glm-4.6 ", "Model:GLM-4.5", "tool:search"], "show_name": "ignored"},
        {"show_name": "GLM-4.6"},
        {"show_name": "custom-model"},
    ]}});
    let models = resolve_zai_start_plan_balance_model_ids(&payload);
    assert_eq!(models, vec!["GLM-4.6", "GLM-4.5", "custom-model"]);
}

#[test]
fn has_active_start_plan_identity_rules() {
    // Real billing shape: plan_id/name identify the Start Plan.
    let p = json!({"data": {"plans": [{"plan_id": "zcode-v3-start-plan", "name": "ZCode V3 Start Plan", "status": "active"}]}});
    assert!(has_active_start_plan(&p));
    // Active but unrelated identity.
    let p = json!({"data": {"plans": [{"plan_id": "pro", "name": "Pro", "status": "active"}]}});
    assert!(!has_active_start_plan(&p));
    // No identity at all still counts (contract: empty plan_id and name => true).
    let p = json!({"data": {"plans": [{"status": " ACTIVE "}]}});
    assert!(has_active_start_plan(&p));
    let p = json!({"data": {"plans": [{"plan_id": "zcode-v3-start-plan", "status": "expired"}]}});
    assert!(!has_active_start_plan(&p));
}

#[test]
fn start_plan_availability_pending_and_available() {
    // Active plan, no models, all entitlements effective in the future -> pending at min.
    let future = now_plus(3600);
    let body = json!({"code": 0, "data": {"plans": [{
        "plan_id": "zcode-v3-start-plan",
        "status": "active",
        "starts_at": future + 100.0,
        "entitlements": [{"period": "monthly", "effective_at": future}],
    }]}});
    let http = MockHttp::new(vec![MockHttp::json(200, body)]);
    let e = env();
    let pairs = [("zcodejwttoken", "jwt")];
    let l = loader(&pairs);
    let provider = AvailabilityProvider {
        provider_id: "account:zai-start-plan".into(),
        family: Family::Zai,
        plan_kind: PlanKind::StartPlan,
        api_key: None,
    };
    let c = ctx(Some(&http), Some(&l), None, &e);
    let r = validate_coding_plan_provider_availability(&provider, &c).unwrap();
    match r {
        Availability::Pending { effective_at, models } => {
            assert_eq!(effective_at, future);
            assert!(models.is_empty());
        }
        other => panic!("expected pending, got {other:?}"),
    }
    // Authorization is the credential JWT with Bearer prefix.
    let reqs = http.take_requests();
    assert!(reqs[0].2.contains(&("Authorization".into(), "Bearer jwt".into())));

    // Models present -> available with the whitelist.
    let body = json!({"code": 0, "data": {"plans": [{"plan_id": "zcode-v3-start-plan", "status": "active"}],
        "balances": [{"capabilities": ["model:glm-4.6"]}]}});
    let http = MockHttp::new(vec![MockHttp::json(200, body)]);
    let c = ctx(Some(&http), Some(&l), None, &e);
    let r = validate_coding_plan_provider_availability(&provider, &c).unwrap();
    assert_eq!(r, Availability::Available { models: Some(vec!["GLM-4.6".into()]) });

    // Missing JWT and no provider key -> not authenticated, no request.
    let http = MockHttp::new(vec![]);
    let l2 = loader(&[]);
    let c = ctx(Some(&http), Some(&l2), None, &e);
    let r = validate_coding_plan_provider_availability(&provider, &c).unwrap();
    assert_eq!(r, Availability::Unavailable { reason: UnavailableReason::NotAuthenticated });
    assert!(http.take_requests().is_empty());

    // Business failure envelope -> auth failed.
    let http = MockHttp::new(vec![MockHttp::json(200, json!({"code": 40101, "msg": "bad token"}))]);
    let c = ctx(Some(&http), Some(&l), None, &e);
    let r = validate_coding_plan_provider_availability(&provider, &c).unwrap();
    assert_eq!(r, Availability::Unavailable { reason: UnavailableReason::AuthFailed });

    // HTTP 401 -> auth failed; HTTP 500 -> unknown.
    let http = MockHttp::new(vec![MockHttp::json(401, json!({"message": "nope"}))]);
    let c = ctx(Some(&http), Some(&l), None, &e);
    assert_eq!(
        validate_coding_plan_provider_availability(&provider, &c).unwrap(),
        Availability::Unavailable { reason: UnavailableReason::AuthFailed }
    );
    let http = MockHttp::new(vec![MockHttp::json(500, json!({}))]);
    let c = ctx(Some(&http), Some(&l), None, &e);
    assert_eq!(validate_coding_plan_provider_availability(&provider, &c).unwrap(), Availability::Unknown);
}
fn now_plus(secs: i64) -> f64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + secs) as f64
}

#[test]
fn expired_plans_do_not_extend_entitlement() {
    // Plan active in payload but ends_at in the past (per HTTP Date) -> expired, balance dropped.
    let past = now_plus(-3600);
    let body = json!({"code": 0, "data": {
        "plans": [{"user_plan_id": "u1", "plan_id": "zcode-v3-start-plan", "status": "active", "ends_at": past}],
        "balances": [{"user_plan_id": "u1", "capabilities": ["model:glm-4.6"]}],
    }});
    let http = MockHttp::new(vec![Ok(FullHttpResponse {
        status: 200,
        // Far-future Date header: the plan's ends_at is computed from the real clock
        // (now - 1h), so the reference "now" must always be ahead of it.
        headers: vec![("date".into(), "Tue, 02 Dec 2031 02:00:00 GMT".into())],
        body: body.to_string().into_bytes(),
    })]);
    let e = env();
    let pairs = [("zcodejwttoken", "jwt")];
    let l = loader(&pairs);
    let provider = AvailabilityProvider {
        provider_id: "account:zai-start-plan".into(),
        family: Family::Zai,
        plan_kind: PlanKind::StartPlan,
        api_key: None,
    };
    let c = ctx(Some(&http), Some(&l), None, &e);
    let r = validate_coding_plan_provider_availability(&provider, &c).unwrap();
    assert_eq!(r, Availability::Unavailable { reason: UnavailableReason::NotEntitled });
}

#[test]
fn team_availability_paths() {
    let e = env();
    let selections = json!({"bigmodel": {"kind": "team-coding-plan", "organizationId": "o1", "projectId": "p1", "productId": "prod"}});

    // No token -> not connected.
    let http = MockHttp::new(vec![]);
    let l = loader(&[]);
    let c = ctx(Some(&http), Some(&l), Some(&selections), &e);
    let r = validate_bigmodel_account_provider_availability(
        &[AvailabilityProvider { provider_id: "account:bigmodel-team-coding-plan".into(), family: Family::BigModel, plan_kind: PlanKind::TeamCodingPlan, api_key: None }],
        &c,
    )
    .unwrap();
    assert_eq!(r["account:bigmodel-team-coding-plan"], Availability::Unavailable { reason: UnavailableReason::NotConnected });

    // Stale-token defense: bigmodel access token equal to zcodejwttoken -> not connected.
    let pairs = [("oauth:bigmodel:access_token", "same"), ("zcodejwttoken", "same")];
    let l = loader(&pairs);
    let http = MockHttp::new(vec![]);
    let c = ctx(Some(&http), Some(&l), Some(&selections), &e);
    let r = validate_bigmodel_account_provider_availability(
        &[AvailabilityProvider { provider_id: "t".into(), family: Family::BigModel, plan_kind: PlanKind::TeamCodingPlan, api_key: None }],
        &c,
    )
    .unwrap();
    assert_eq!(r["t"], Availability::Unavailable { reason: UnavailableReason::NotConnected });
    assert!(http.take_requests().is_empty());

    // CustomerInfo without the selected team project -> not entitled.
    let pairs = [("oauth:bigmodel:access_token", "tok")];
    let l = loader(&pairs);
    let customer = json!({"code": 0, "data": {"organizations": [
        {"organizationId": "o1", "projects": [{"projectId": "p1", "projectType": 1}]},
    ]}});
    let http = MockHttp::new(vec![MockHttp::json(200, customer)]);
    let c = ctx(Some(&http), Some(&l), Some(&selections), &e);
    let r = validate_bigmodel_account_provider_availability(
        &[AvailabilityProvider { provider_id: "t".into(), family: Family::BigModel, plan_kind: PlanKind::TeamCodingPlan, api_key: None }],
        &c,
    )
    .unwrap();
    assert_eq!(r["t"], Availability::Unavailable { reason: UnavailableReason::NotEntitled });

    // Full happy path: team project found (projectType "2" as string), subscription valid.
    let customer = json!({"code": 0, "data": {"organizations": [
        {"organizationId": "o1", "projects": [{"projectId": "p1", "projectType": "2"}]},
    ]}});
    let sub = json!({"code": 0, "data": {"hasSubscription": true, "status": "EFFECTIVE", "memberGrantStatus": "VALID"}});
    let http = MockHttp::new(vec![MockHttp::json(200, customer), MockHttp::json(200, sub)]);
    let c = ctx(Some(&http), Some(&l), Some(&selections), &e);
    let r = validate_bigmodel_account_provider_availability(
        &[AvailabilityProvider { provider_id: "t".into(), family: Family::BigModel, plan_kind: PlanKind::TeamCodingPlan, api_key: None }],
        &c,
    )
    .unwrap();
    assert_eq!(r["t"], Availability::Available { models: None });
    let reqs = http.take_requests();
    assert!(reqs[0].1.ends_with("/api/biz/customer/getCustomerInfo"));
    // BigModel login auth: raw token, no Bearer prefix.
    assert!(reqs[0].2.contains(&("Authorization".into(), "tok".into())));

    // Team provider without a team selection -> unknown.
    let no_selection = json!({});
    let http = MockHttp::new(vec![]);
    let c = ctx(Some(&http), Some(&l), Some(&no_selection), &e);
    let r = validate_bigmodel_account_provider_availability(
        &[AvailabilityProvider { provider_id: "t".into(), family: Family::BigModel, plan_kind: PlanKind::TeamCodingPlan, api_key: None }],
        &c,
    )
    .unwrap();
    assert_eq!(r["t"], Availability::Unknown);
}

#[test]
fn family_view_initializes_all_providers_and_queries_start_independently() {
    // Start plan has an active plan; individual has no key (unknown); no team selection.
    let e = env();
    let body = json!({"code": 0, "data": {"plans": [{"plan_id": "zcode-v3-start-plan", "status": "active"}],
        "balances": [{"capabilities": ["model:glm-4.6"]}]}});
    let http = MockHttp::new(vec![MockHttp::json(200, body)]);
    let pairs = [("zcodejwttoken", "jwt")];
    let l = loader(&pairs);
    let providers = vec![
        AvailabilityProvider { provider_id: "account:zai-start-plan".into(), family: Family::Zai, plan_kind: PlanKind::StartPlan, api_key: None },
        AvailabilityProvider { provider_id: "account:zai-individual-coding-plan".into(), family: Family::Zai, plan_kind: PlanKind::IndividualCodingPlan, api_key: None },
        AvailabilityProvider { provider_id: "account:zai-team-coding-plan".into(), family: Family::Zai, plan_kind: PlanKind::TeamCodingPlan, api_key: None },
    ];
    let selections = json!({});
    let c = ctx(Some(&http), Some(&l), Some(&selections), &e);
    let r = validate_zai_account_provider_availability(&providers, &c).unwrap();
    assert_eq!(r["account:zai-start-plan"], Availability::Available { models: Some(vec!["GLM-4.6".into()]) });
    assert_eq!(r["account:zai-individual-coding-plan"], Availability::Unknown);
    assert_eq!(r["account:zai-team-coding-plan"], Availability::Unknown);
}

#[test]
fn subscription_list_empty_key_is_unknown_without_request() {
    let e = env();
    let http = MockHttp::new(vec![]);
    let provider = AvailabilityProvider {
        provider_id: "p".into(),
        family: Family::Zai,
        plan_kind: PlanKind::IndividualCodingPlan,
        api_key: None,
    };
    let c = ctx(Some(&http), None, None, &e);
    assert_eq!(validate_coding_plan_provider_availability(&provider, &c).unwrap(), Availability::Unknown);
    assert!(http.take_requests().is_empty());
    // No API client at all -> unknown.
    let c = ctx(None, None, None, &e);
    assert_eq!(validate_coding_plan_provider_availability(&provider, &c).unwrap(), Availability::Unknown);
}

#[test]
fn balance_cache_dedupes_within_one_second() {
    let cache = StartPlanBalanceCache::new();
    let body = json!({"code": 0, "data": {"plans": []}});
    let http = MockHttp::new(vec![MockHttp::json(200, body)]);
    let e = env();
    let first = cache.fetch(&http, &e, "Bearer a", false).unwrap();
    let second = cache.fetch(&http, &e, "Bearer a", false).unwrap();
    assert_eq!(first, second);
    assert_eq!(http.take_requests().len(), 1);
    // Invalidate forces a refetch (and fails loudly here: no queued response).
    assert!(cache.fetch(&http, &e, "Bearer a", true).is_err());
    // The failure is also retained within the window.
    assert!(cache.fetch(&http, &e, "Bearer a", false).is_err());
    assert_eq!(http.take_requests().len(), 1);
}

#[test]
fn family_availability_resolver_dispatches_by_family() {
    let e = env();
    let http = MockHttp::new(vec![]);
    let resolver = CodingPlanFamilyAvailabilityResolver {
        api_client: &http,
        credentials: None,
        env: &e,
        balance_cache: None,
    };
    let providers = vec![AvailabilityProvider {
        provider_id: "account:bigmodel-individual-coding-plan".into(),
        family: Family::BigModel,
        plan_kind: PlanKind::IndividualCodingPlan,
        api_key: None,
    }];
    let selections = json!({});
    let r = resolver.resolve(&Family::BigModel, &providers, &selections).unwrap();
    assert_eq!(r["account:bigmodel-individual-coding-plan"], Availability::Unknown);
}
