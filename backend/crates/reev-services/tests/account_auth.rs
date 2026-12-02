use reev_services::account_auth::*;
use reev_services::usage_stats::{AuthRequest, UsageAuth};
use reev_services::ServiceResult;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct B { access: Mutex<Option<AccountAccess>>, login: Option<OAuthTokenSet> }
impl AccountAuthBackend for B {
    fn resolve_current_account_access(&self, _: &ProviderAccountAccess) -> ServiceResult<Option<AccountAccess>> { Ok(self.access.lock().unwrap().clone()) }
    fn load_oauth_token_set(&self, _: &str) -> ServiceResult<Option<OAuthTokenSet>> { Ok(self.login.clone()) }
    fn load_individual_plan_material(&self, _: &str, _: &Family, _: Option<&str>) -> ServiceResult<Option<ProjectAccessTokenMaterial>> {
        Ok(Some(ProjectAccessTokenMaterial { token: " tok ".into(), api_key_id: "kid".into(), organization_id: "o".into(), project_id: "p".into() }))
    }
    fn resolve_team_plan_material(&self, _: &AccountAccess, _: Option<&str>) -> ServiceResult<Option<ProjectAccessTokenMaterial>> {
        Ok(Some(ProjectAccessTokenMaterial { token: "team".into(), api_key_id: "k2".into(), organization_id: "o".into(), project_id: "p".into() }))
    }
}
fn login() -> Option<OAuthTokenSet> { Some(OAuthTokenSet { access_token: Some("at".into()), zcode_jwt_token: Some("jwt".into()) }) }
fn svc(a: Option<AccountAccess>, l: Option<OAuthTokenSet>) -> AccountRequestAuthService {
    AccountRequestAuthService::new(Arc::new(B { access: Mutex::new(a), login: l }))
}
fn ind() -> AccountAccess { AccountAccess::IndividualCodingPlan { family: Family::BigModel } }
fn input(a: AccountAccess, reason: &str) -> AccountRequestAuthInput {
    AccountRequestAuthInput { provider_id: "account:bigmodel-individual-coding-plan".into(), model_id: None, account_access: AccessInput::Account(a), expected_account_scope: None, rejected_project_token_fingerprint: None, reason: reason.into() }
}

#[test]
fn parse_strict() {
    assert!(AccountAccess::from_value(&json!({"type":"zhipu-account","family":"zai","planKind":"start-plan"})).is_some());
    assert!(AccountAccess::from_value(&json!({"type":"zhipu-account","family":"zai","planKind":"start-plan","x":1})).is_none());
    assert!(AccountAccess::from_value(&json!({"type":"zhipu-account","family":"zai","planKind":"team-coding-plan","productId":"p","organizationId":"o"})).is_none());
    assert!(matches!(AccessInput::from_value(&json!({"type":"zhipu-account","accountType":"zai","mode":"off-peak","entitled":true})), Some(AccessInput::Provider(_))));
}
#[test]
fn start_plan_uses_jwt() {
    let m = svc(None, login()).resolve_current(&input(AccountAccess::StartPlan { family: Family::Zai }, "usage")).unwrap();
    assert_eq!(m.api_key.as_deref(), Some("jwt"));
    assert!(svc(None, Some(OAuthTokenSet::default())).resolve_current(&input(AccountAccess::StartPlan { family: Family::Zai }, "usage")).is_err());
}
#[test]
fn usage_is_unscoped_request_is_scoped() {
    let s = svc(Some(ind()), login());
    let u = s.resolve_current(&input(ind(), "usage")).unwrap();
    assert_eq!((u.api_key.as_deref(), u.api_key_id.as_deref(), u.account_scope.is_none()), (Some("tok"), Some("kid"), true));
    let r = s.resolve_current(&input(ind(), "model-request")).unwrap();
    let scope = r.account_scope.unwrap();
    assert_eq!(scope.len(), 64);
    // same hash as Node: sha256(JSON.stringify(["bigmodel","individual-coding-plan",null,"at","jwt"]))
    use sha2::{Digest, Sha256};
    let want: String = Sha256::digest(br#"["bigmodel","individual-coding-plan",null,"at","jwt"]"#).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(scope, want);
    let mut bad = input(ind(), "usage");
    bad.expected_account_scope = Some("other".into());
    assert!(s.resolve_current(&bad).unwrap_err().to_string().contains(SCOPE_INVALIDATED));
    let mut rej = input(ind(), "model-request");
    rej.rejected_project_token_fingerprint = Some("f".into());
    assert!(s.resolve_current(&rej).is_err());
}
#[test]
fn usage_auth_coding_plan_and_team() {
    let team = AccountAccess::TeamCodingPlan { family: Family::Zai, product_id: "pr".into(), organization_id: "o1".into(), project_id: "p1".into() };
    let a = AccountUsageAuth::new(svc(Some(team.clone()), login()), HashMap::new());
    let acc = json!({"type":"zhipu-account","family":"zai","planKind":"team-coding-plan","productId":"pr","organizationId":"o1","projectId":"p1"});
    let r = a.resolve(&AuthRequest { preferred_provider_id: Some("account:zai-team-coding-plan"), account_access: Some(&acc), require_preferred_provider: true }).unwrap().unwrap();
    assert_eq!(r.authorization, "team");
    assert_eq!(r.quota_url, "https://api.z.ai/api/monitor/usage/quota/limit");
    assert_eq!(r.team.unwrap().organization_id, "o1");
    assert_eq!(r.provider_name, "BigModel - Coding Plan"); // team zai id keeps the original label rule
    assert!(a.resolve(&AuthRequest { preferred_provider_id: Some("account:zai-team-coding-plan"), account_access: None, require_preferred_provider: true }).unwrap().is_none());
    assert!(a.resolve(&AuthRequest { preferred_provider_id: Some("openai"), account_access: Some(&acc), require_preferred_provider: false }).unwrap().is_none());
    let (auth, _, label) = a.resolve_start_plan_authorization("account:zai-start-plan", Some(&AccountAccess::StartPlan { family: Family::Zai })).unwrap();
    assert_eq!((auth.as_str(), label.as_str()), ("Bearer jwt", "Z.ai - Coding Plan"));
}
