//! A refresh that fails must not be read as a refusal. The three-way `Renewal` exists so that a token endpoint having a
//! bad minute cannot sign anyone out, but the trait's default `renew` can only answer Renewed or Refused - so a host
//! that owns two token sources has to dispatch to the side that can tell the difference.
use reev_agent_models::auth::{renew_dispatch, Renewal, TokenSource};
use std::sync::Mutex;

struct FailingRefresh { renew: Renewal, renews: Mutex<usize>, refreshes: Mutex<usize> }
impl TokenSource for FailingRefresh {
    fn access_token(&self, _p: &str) -> Result<Option<String>, String> { Ok(None) }
    fn refresh(&self, _p: &str) -> bool { *self.refreshes.lock().unwrap() += 1; false }
    fn renew(&self, _p: &str) -> Renewal { *self.renews.lock().unwrap() += 1; self.renew }
}

#[test]
fn a_failing_refresh_does_not_become_a_refusal() {
    let auth = FailingRefresh { renew: Renewal::Unreachable, renews: Mutex::new(0), refreshes: Mutex::new(0) };
    let services = FailingRefresh { renew: Renewal::Refused, renews: Mutex::new(0), refreshes: Mutex::new(0) };
    assert_eq!(renew_dispatch(true, &auth, &services, "chatgpt"), Renewal::Unreachable, "an unreachable endpoint is not a refusal: the account stays signed in");
    assert_eq!(renew_dispatch(false, &auth, &services, "zhipu"), Renewal::Refused, "a real refusal still refuses");
    assert_eq!((*auth.renews.lock().unwrap(), *services.renews.lock().unwrap()), (1, 1), "each side renews for its own providers");
    assert_eq!((*auth.refreshes.lock().unwrap(), *services.refreshes.lock().unwrap()), (0, 0), "the dispatch never falls back to refresh, which cannot tell the cases apart");
}

/// The counterfactual: the trait default, which is what ran in production before the dispatch existed. A source that
/// fails `refresh` and would answer Unreachable from `renew` comes back Refused through the default.
#[test]
fn the_trait_default_is_the_bug_this_replaces() {
    struct Defaulted(FailingRefresh);
    impl TokenSource for Defaulted {
        fn access_token(&self, p: &str) -> Result<Option<String>, String> { self.0.access_token(p) }
        fn refresh(&self, p: &str) -> bool { self.0.refresh(p) }
    }
    let d = Defaulted(FailingRefresh { renew: Renewal::Unreachable, renews: Mutex::new(0), refreshes: Mutex::new(0) });
    assert_eq!(d.renew("chatgpt"), Renewal::Refused, "the default turns an unreachable endpoint into a refusal, which is the sign-out");
}
