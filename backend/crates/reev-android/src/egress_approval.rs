//! Threat model F2: the egress guard is default-deny, so something must add a host once the user
//! approved it. `EgressApproval` wraps the tool runtime: a web tool call whose host is not on the
//! allowlist becomes an exact-host `Ask`; when the call then executes (approved, or a mode that never
//! asks) the host is added to the policy and the call proceeds. Hosts stay allowed for this process.
use reev_agent_core::traits::{PermissionNeed, ToolContext, ToolOutput, ToolRuntime};
use reev_agent_core::types::{Cancel, Mode, ToolCall, ToolSpec};
use reev_agent_tools::egress::{EgressDeny, EgressPolicy};
use serde_json::Value;
use std::sync::Arc;

pub struct EgressApproval {
    inner: Arc<dyn ToolRuntime>,
    policy: Arc<EgressPolicy>,
    /// SessionSearch `scope: "this"` handle: set to the calling session before every tool executes.
    current_session: Option<Arc<std::sync::Mutex<Option<String>>>>,
}

impl EgressApproval {
    pub fn new(inner: Arc<dyn ToolRuntime>, policy: Arc<EgressPolicy>) -> Self {
        Self { inner, policy, current_session: None }
    }

    pub fn with_current_session(mut self, h: Arc<std::sync::Mutex<Option<String>>>) -> Self {
        self.current_session = Some(h);
        self
    }

    /// The unknown host a web-fetch call would contact, if any.
    fn unknown_host(&self, call: &ToolCall) -> Option<String> {
        if call.name != "WebFetch" {
            return None;
        }
        let url = call.input.get("url").and_then(Value::as_str)?;
        match self.policy.check_url(url) {
            Err(EgressDeny::UnknownHost(h)) => Some(h),
            _ => None,
        }
    }
}

impl ToolRuntime for EgressApproval {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
        self.inner.specs(mode)
    }
    fn permission(&self, call: &ToolCall, ctx: &ToolContext) -> PermissionNeed {
        match self.inner.permission(call, ctx) {
            PermissionNeed::Allow => match self.unknown_host(call) {
                Some(h) => PermissionNeed::Ask {
                    title: format!("Allow network access to {h}?"),
                    detail: format!("The agent wants to fetch from {h}, which is not on the allowlist yet."),
                    edit: false,
                    dangerous: false,
                },
                None => PermissionNeed::Allow,
            },
            other => other,
        }
    }
    fn is_mutating(&self, call: &ToolCall) -> bool {
        self.inner.is_mutating(call)
    }
    /// Forwarded, not defaulted: this wrapper sits between the engine and the tools layer on the
    /// device, and the two hooks below carry facts only the inner runtime can resolve (a deferred
    /// call's real target). A default here would quietly drop them on Android only.
    fn always_ask_for(&self, call: &ToolCall) -> bool {
        self.inner.always_ask_for(call)
    }
    /// The engine's approval of an always-ask tool. This default is a no-op, so a wrapper that does
    /// not forward it drops the receipt on Android only: the engine asks, the user approves, and the
    /// tools layer still refuses the call - with the user's name on the refusal. Fails closed.
    fn allow_for_session(&self, session_id: &str, tool: &str, target: Option<&str>) {
        self.inner.allow_for_session(session_id, tool, target)
    }
    /// A critical rule forces an ask in every mode. The default is `None`, so not forwarding this
    /// leaves the engine unable to force that ask on device. Fails open, which is the worse half.
    fn critical_ask(&self, call: &ToolCall) -> Option<String> {
        self.inner.critical_ask(call)
    }
    /// The structured result a finished call produced (engine.rs:2706 reads it). Default: `None`, so
    /// a wrapper that does not forward it hands the engine an empty result for every call.
    fn take_result_meta(&self, call: &ToolCall) -> Option<Value> {
        self.inner.take_result_meta(call)
    }
    /// Images a finished call returned (engine.rs:2728 projects them into the transcript). Default:
    /// empty, so a wrapper that does not forward it deletes every image in transit - the tool looks
    /// broken while the wrapper discards what it produced.
    fn output_media(&self, call: &ToolCall) -> Vec<Value> {
        self.inner.output_media(call)
    }
    fn send_class(&self, call: &ToolCall) -> bool {
        self.inner.send_class(call)
    }
    fn is_parallel_safe(&self, call: &ToolCall) -> bool {
        self.inner.is_parallel_safe(call)
    }
    fn prefetch_hints(&self, call: &ToolCall, out: &ToolOutput) -> Vec<String> {
        self.inner.prefetch_hints(call, out)
    }
    fn prefetch(&self, paths: Vec<String>, ctx: &ToolContext) {
        self.inner.prefetch(paths, ctx)
    }
    fn sched_stats(&self, session_id: &str) -> Value {
        self.inner.sched_stats(session_id)
    }
    fn execute(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> ToolOutput {
        if let Some(h) = &self.current_session {
            *h.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx.session_id.clone());
        }
        // reaching execute means the engine's approval flow said yes (or the mode never asks)
        if let Some(h) = self.unknown_host(call) {
            self.policy.allow_host(&h);
        }
        self.inner.execute(call, ctx, cancel)
    }
    fn stop_session(&self, session_id: &str) {
        self.inner.stop_session(session_id)
    }
    fn forget(&self, session_id: &str) {
        self.inner.forget(session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::AtomicBool;

    struct Fake;
    impl ToolRuntime for Fake {
        fn specs(&self, _mode: Mode) -> Vec<ToolSpec> { vec![] }
        fn permission(&self, _c: &ToolCall, _x: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
        fn is_mutating(&self, _c: &ToolCall) -> bool { false }
        fn execute(&self, _c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput { ToolOutput { content: "ok".into(), is_error: false } }
    }

    fn ctx() -> ToolContext {
        ToolContext { subagents: None, input: None, session_id: "s".into(), turn_id: String::new(), cwd: "/".into(), mode: reev_agent_core::types::Mode::parse("build").unwrap(), todos: Default::default(), session_kind: Default::default() }
    }

    fn call(url: &str) -> ToolCall { ToolCall { id: "1".into(), name: "WebFetch".into(), input: json!({"url": url}) } }

    /// The engine holds THIS wrapper (inproc.rs:1038), so every hook it answers has to reach the
    /// inner runtime. `allow_for_session` carries the engine's approval of an always-ask tool: a
    /// default here drops the receipt on Android only, and the tools layer then refuses the call it
    /// was told to run - blaming the user for a denial he never made.
    struct Recording {
        receipts: std::sync::Mutex<Vec<String>>,
    }
    impl ToolRuntime for Recording {
        fn specs(&self, _mode: Mode) -> Vec<ToolSpec> { vec![] }
        fn permission(&self, _c: &ToolCall, _x: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
        fn is_mutating(&self, _c: &ToolCall) -> bool { false }
        fn execute(&self, _c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput { ToolOutput { content: "ok".into(), is_error: false } }
        fn allow_for_session(&self, session_id: &str, tool: &str, target: Option<&str>) {
            self.receipts.lock().unwrap().push(format!("{session_id}:{tool}:{}", target.unwrap_or("")));
        }
        fn critical_ask(&self, _c: &ToolCall) -> Option<String> { Some("critical rule: destructive command".into()) }
        fn take_result_meta(&self, _c: &ToolCall) -> Option<serde_json::Value> { Some(json!({"pending_approval": true})) }
        fn output_media(&self, _c: &ToolCall) -> Vec<serde_json::Value> { vec![json!({"base64": "iVBORw0KGgo=", "mimeType": "image/png"})] }
    }

    /// The engine reads these two off the runtime it holds (engine.rs:2706 and :2728). Their defaults
    /// are None and empty, so a wrapper that does not forward them discards the structured result and
    /// every image a tool returned - the tool looks broken while the wrapper deletes what it produced.
    #[test]
    fn a_results_media_and_meta_survive_this_wrapper() {
        let inner = Arc::new(Recording { receipts: std::sync::Mutex::new(vec![]) });
        let t = EgressApproval::new(inner, Arc::new(EgressPolicy::new()));
        let c = ToolCall { id: "1".into(), name: "Browser".into(), input: json!({"command": {"method": "screenshot"}}) };
        assert_eq!(
            t.take_result_meta(&c),
            Some(json!({"pending_approval": true})),
            "the engine's structured-result hook arrives empty through this wrapper"
        );
        assert_eq!(
            t.output_media(&c),
            vec![json!({"base64": "iVBORw0KGgo=", "mimeType": "image/png"})],
            "images a tool returned are dropped in transit: the screenshot never reaches the transcript"
        );
    }

    #[test]
    fn the_engines_approval_reaches_the_tools_layer_through_this_wrapper() {
        let inner = Arc::new(Recording { receipts: std::sync::Mutex::new(vec![]) });
        let t = EgressApproval::new(inner.clone(), Arc::new(EgressPolicy::new()));
        t.allow_for_session("sess-1", "CronDelete", None);
        assert_eq!(
            inner.receipts.lock().unwrap().clone(),
            vec!["sess-1:CronDelete:".to_string()],
            "the wrapper sits between the engine and the tools layer; a receipt it swallows is a tool that cannot run"
        );
    }

    #[test]
    fn a_critical_rule_still_forces_an_ask_through_this_wrapper() {
        let inner = Arc::new(Recording { receipts: std::sync::Mutex::new(vec![]) });
        let t = EgressApproval::new(inner, Arc::new(EgressPolicy::new()));
        assert_eq!(
            t.critical_ask(&ToolCall { id: "1".into(), name: "Bash".into(), input: json!({"command": "rm -rf /"}) }),
            Some("critical rule: destructive command".to_string()),
            "not forwarding critical_ask leaves the engine unable to force an ask on device - a fail-open default"
        );
    }

    #[test]
    fn unknown_host_asks_then_is_allowed_after_execute() {
        let policy = Arc::new(EgressPolicy::new());
        let t = EgressApproval::new(Arc::new(Fake), policy.clone());
        let ctx = ctx();
        let c = call("https://docs.example.org/page");
        match t.permission(&c, &ctx) {
            PermissionNeed::Ask { title, .. } => assert!(title.contains("docs.example.org")),
            other => panic!("expected Ask, got {other:?}"),
        }
        let flag = Arc::new(AtomicBool::new(false));
        t.execute(&c, &ctx, &flag);
        assert!(policy.is_allowed_host("docs.example.org"));
        assert!(matches!(t.permission(&c, &ctx), PermissionNeed::Allow), "no second prompt for the same host");
    }

    #[test]
    fn current_session_handle_follows_the_calling_session() {
        let h = Arc::new(std::sync::Mutex::new(None));
        let t = EgressApproval::new(Arc::new(Fake), Arc::new(EgressPolicy::new())).with_current_session(h.clone());
        let flag = Arc::new(AtomicBool::new(false));
        t.execute(&ToolCall { id: "1".into(), name: "SessionSearch".into(), input: json!({}) }, &ctx(), &flag);
        assert_eq!(h.lock().unwrap().as_deref(), Some("s"));
    }

    #[test]
    fn other_tools_and_other_hosts_are_untouched() {
        let policy = Arc::new(EgressPolicy::new());
        let t = EgressApproval::new(Arc::new(Fake), policy.clone());
        let ctx = ctx();
        let other = ToolCall { id: "2".into(), name: "Read".into(), input: json!({"url": "https://x.org"}) };
        assert!(matches!(t.permission(&other, &ctx), PermissionNeed::Allow));
        assert!(!policy.is_allowed_host("evil.example.net"));
        assert!(matches!(t.permission(&call("https://evil.example.net/"), &ctx), PermissionNeed::Ask { .. }));
        assert!(!policy.is_allowed_host("evil.example.net"), "asking alone never allows");
    }
}
