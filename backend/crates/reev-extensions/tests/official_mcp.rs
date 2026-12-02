use reev_extensions::official_mcp::*;
use std::cell::RefCell;

struct Seq(RefCell<Vec<Result<Inputs, Failure>>>);
impl CredentialSource for Seq {
    fn read(&self) -> Result<Inputs, Failure> { let mut v = self.0.borrow_mut(); if v.len() > 1 { v.remove(0) } else { v[0].clone() } }
}
fn inp(jwt: &str, maas: Option<&str>, exists: bool) -> Inputs {
    Inputs { jwt: jwt.into(), active_provider: Some(Family::Zai), maas_jwt: maas.map(String::from),
        selected: Some(Selected { family: Family::Zai, provider_exists: exists, plan_scope: Some(Scope::Personal), wire_scope: Some(Scope::Team { organization_id: "o".into(), project_id: "p".into() }) }) }
}

#[test]
fn headers_team_pair_atomic_and_bearer() {
    let s = resolve(&Seq(RefCell::new(vec![Ok(inp("J", Some(" M "), true))]))).unwrap();
    let h = build_headers(&s);
    assert!(h.contains(&("Authorization".into(), "Bearer J".into())));
    assert!(h.contains(&("X-Bigmodel-Authorization".into(), "Bearer M".into())));
    assert!(h.contains(&("Bigmodel-Organization".into(), "o".into())) && h.contains(&("Bigmodel-Project".into(), "p".into())));
    let mut s2 = s.clone();
    s2.wire_scope = Some(Scope::Team { organization_id: "o".into(), project_id: "".into() });
    assert!(build_headers(&s2).iter().all(|(k, _)| k != "Bigmodel-Organization" && k != "Bigmodel-Project" && k != "Bigmodel-Target-Type"));
    assert!(!format!("{s:?}").contains("Bearer") && !format!("{s:?}").contains('J') || !format!("{s:?}").contains("jwt"));
}
#[test]
fn failures_and_retry_on_change() {
    assert_eq!(resolve(&Seq(RefCell::new(vec![Ok(inp("J", None, true))]))).unwrap_err(), Failure::Unavailable);
    assert_eq!(resolve(&Seq(RefCell::new(vec![Ok(inp("J", Some("M"), false))]))).unwrap_err(), Failure::PlanRequired);
    let mut wrong = inp("J", Some("M"), true);
    wrong.active_provider = Some(Family::Bigmodel);
    assert_eq!(resolve(&Seq(RefCell::new(vec![Ok(wrong)]))).unwrap_err(), Failure::Unavailable);
    // value changes between the two reads of attempt 1, stable on attempt 2 -> success with the fresh value
    let seq = Seq(RefCell::new(vec![Ok(inp("A", Some("M"), true)), Ok(inp("B", Some("M"), true)), Ok(inp("B", Some("M"), true)), Ok(inp("B", Some("M"), true))]));
    assert_eq!(resolve(&seq).unwrap().jwt, "B");
    // identity-only when nothing is selected
    let mut none = inp("J", None, true);
    none.selected = None;
    let s = resolve(&Seq(RefCell::new(vec![Ok(none)]))).unwrap();
    assert!(s.coding_plan_authorization.is_none());
    assert_eq!(build_headers(&s).len(), 1);
}
#[test]
fn audit_jwt_and_reserved() {
    let mut a = IssuanceAudit::new(2);
    assert!(a.mark_first("p", "m", "w1"));
    assert!(!a.mark_first("p", "m", "w1"));
    assert!(a.mark_first("p", "m", "w2") && a.mark_first("p", "m", "w3"));
    assert!(a.mark_first("p", "m", "w1"), "oldest evicted at capacity");
    assert!(is_reserved_header(" authorization ") && is_reserved_header("MCP-Session-Id") && !is_reserved_header("x-other"));
    // {"exp":2000}
    let tok = "h.eyJleHAiOjIwMDB9.s";
    assert_eq!(jwt_expires_in_seconds(tok, 1000.0), Some(1000));
    assert_eq!(jwt_expires_in_seconds("bad", 0.0), None);
    assert_eq!(Family::Bigmodel.maas_jwt_key(), "oauth:bigmodel:access_token");
}
