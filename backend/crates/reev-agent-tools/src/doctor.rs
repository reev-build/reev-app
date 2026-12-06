//! `Doctor`: harness self-diagnostics. Runs a set of checks and reports
//! pass/fail with one-line details, so a user (or the agent itself, told
//! "something feels slow/expensive") gets an answer in one call instead of
//! a debugging session.
//!
//! Check model: each check is a `Probe` — an id, a title, and a closure
//! returning ok/fail/skip with a detail line. Pure checks are built in
//! (cache-layout stability); anything touching the network, the recorder,
//! or engine state is injected by the host, so the tool is fully testable
//! offline and the engine decides what is checkable in this build.
//!
//! Host wiring (engine lane): `Doctor::new()` gets the built-in pure
//! checks; then `.with_probe(...)` for each of:
//!   - "provider-reachable": HEAD/GET the provider base URL (UreqTransport::warm
//!     already does the connection; wrap it and report latency).
//!   - "recorder-consent": report the consent flag state (NOT "turn it on" —
//!     the doctor informs, the user decides).
//!   - "sessions-root-writable": try a temp file in the sessions dir.
//!
//! Not in `Registry::with_builtin`: the meaningful version needs host state.
use crate::{Tool, ToolCtx, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

pub enum ProbeStatus {
    Ok,
    Fail,
    /// Check cannot run in this build (e.g. no network probe wired).
    Skip,
}

pub struct ProbeResult {
    pub status: ProbeStatus,
    pub detail: String,
}

pub struct Probe {
    pub id: &'static str,
    pub title: &'static str,
    pub run: Arc<dyn Fn() -> ProbeResult + Send + Sync>,
}

impl Probe {
    pub fn new(id: &'static str, title: &'static str, run: impl Fn() -> ProbeResult + Send + Sync + 'static) -> Self {
        Probe { id, title, run: Arc::new(run) }
    }
}

pub fn probe_ok(detail: impl Into<String>) -> ProbeResult {
    ProbeResult { status: ProbeStatus::Ok, detail: detail.into() }
}
pub fn probe_fail(detail: impl Into<String>) -> ProbeResult {
    ProbeResult { status: ProbeStatus::Fail, detail: detail.into() }
}
pub fn probe_skip(detail: impl Into<String>) -> ProbeResult {
    ProbeResult { status: ProbeStatus::Skip, detail: detail.into() }
}

/// Reachability of every connected provider, one labelled line each. The doctor has no session context, so it cannot
/// know which provider the asking session uses; probing only a saved default made a custom-provider session report
/// the ChatGPT plan endpoint. `get` returns the HTTP status or an error text for a base URL.
pub fn probe_providers(providers: &[Value], get: &dyn Fn(&str) -> Result<(u16, u128), String>) -> ProbeResult {
    if providers.is_empty() {
        return probe_skip("no provider configured");
    }
    let mut lines = vec![];
    let mut failed = 0;
    let mut checked = 0;
    for p in providers {
        let id = p["providerId"].as_str().unwrap_or("?");
        let base = p["config"]["api"]["baseUrl"].as_str().unwrap_or("");
        if base.is_empty() {
            lines.push(format!("{id}: skipped (no baseUrl)"));
            continue;
        }
        checked += 1;
        // The catalog reads `{base}/models` (`admin_impl::fetch_models`), so the doctor asks the
        // same URL. A provider's base URL is not a path it promises to serve: probing the base
        // itself answered 404 for every custom provider on the device, and the doctor printed
        // that as `ok` with "0 check(s) failed" under it. A status is not a verdict either - only
        // 2xx is, plus an auth refusal, which is the expected answer to a probe that carries no key.
        let url = format!("{}/models", base.trim_end_matches('/'));
        match get(&url) {
            Ok((status, ms)) => match status {
                200..=299 => lines.push(format!("{id}: HTTP {status} in {ms}ms")),
                401 | 403 => lines.push(format!("{id}: HTTP {status} in {ms}ms (answered; it wants a sign-in or key, which the probe does not send)")),
                404 => {
                    failed += 1;
                    lines.push(format!("{id}: HTTP 404 in {ms}ms (answered, but nothing is served at {url})"));
                }
                500..=599 => {
                    failed += 1;
                    lines.push(format!("{id}: HTTP {status} in {ms}ms (answered, server error)"));
                }
                _ => {
                    failed += 1;
                    lines.push(format!("{id}: HTTP {status} in {ms}ms (answered, request refused)"));
                }
            },
            Err(e) => {
                failed += 1;
                lines.push(format!("{id}: {e}"));
            }
        }
    }
    // One provider per line: a verdict on four providers joined with "; " reads as one line, and
    // the four 404s that started this were invisible in exactly that shape.
    let detail = lines.join("\n  ");
    if checked == 0 {
        probe_skip(detail)
    } else if failed > 0 {
        probe_fail(detail)
    } else {
        probe_ok(detail)
    }
}

/// Cache-layout stability: assemble the same request twice (system, tools,
/// history, dynamic state) and compare canonical bytes of the cache-relevant
/// blocks (system + tools). A difference means every request rebuilds the
/// provider's prompt cache from scratch — the single most expensive
/// misconfiguration this harness can have. `perturb` simulates a mid-flight
/// schema change for testing.
pub fn cache_layout_stable(system: &str, tools: &[Value], perturb: bool) -> ProbeResult {
    let msgs = vec![json!({"role":"user","content":"probe"})];
    let a = reev_context::build_request(system, tools, &msgs, "doctor", true);
    let mut tools2 = tools.to_vec();
    if perturb {
        tools2.push(json!({"name":"zz_late_tool","description":"arrived mid-session"}));
    }
    let b = reev_context::build_request(system, &tools2, &msgs, "doctor2", true);
    let (ta, tb) = (&a["tools"], &b["tools"]);
    let (sa, sb) = (&a["system"], &b["system"]);
    if reev_context::canonical(sa) != reev_context::canonical(sb) {
        return probe_fail("system block differs between identical builds");
    }
    if reev_context::canonical(ta) != reev_context::canonical(tb) {
        return probe_fail("tools block differs: tool-set changed mid-session; hold changes until cache expiry (see engine spec)");
    }
    probe_ok("system and tools blocks byte-stable across builds; dynamic state stays trailing")
}

pub struct Doctor {
    probes: Vec<Probe>,
}

impl Doctor {
    /// Built-in pure checks only.
    pub fn new(system_prompt: &str, tool_defs: &[Value]) -> Self {
        let sys = system_prompt.to_string();
        let tdefs = tool_defs.to_vec();
        let mut d = Doctor { probes: vec![] };
        d.probes.push(Probe::new("cache-layout", "cache layout stability", move || cache_layout_stable(&sys, &tdefs, false)));
        d
    }
    pub fn with_probe(mut self, p: Probe) -> Self {
        self.probes.push(p);
        self
    }
}

impl Tool for Doctor {
    fn name(&self) -> &str {
        "Doctor"
    }
    fn description(&self) -> String {
        "Run harness self-diagnostics: cache layout stability, provider reachability, recorder consent state, storage checks. Returns one line per check (ok/fail/skip with detail). Use when the user reports slowness, high cost, or missing logs.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "check":{"type":"string","description":"Run only this check id; default runs all."}
        },"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    /// A check that hits the network is Network kind for that call.
    fn kind_for(&self, input: &Value) -> ToolKind {
        let only = input.get("check").and_then(Value::as_str);
        let networky = |p: &Probe| p.id.contains("reachable") || p.id.contains("network");
        if match only {
            Some(id) => self.probes.iter().find(|p| p.id == id).map(networky).unwrap_or(false),
            None => self.probes.iter().any(networky),
        } { ToolKind::Network } else { ToolKind::Read }
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let only = input.get("check").and_then(Value::as_str);
        let mut out = String::new();
        let mut fails = 0;
        for p in &self.probes {
            if let Some(id) = only {
                if p.id != id {
                    continue;
                }
            }
            let r = (p.run)();
            let (mark, detail) = match r.status {
                ProbeStatus::Ok => ("ok", r.detail),
                ProbeStatus::Fail => {
                    fails += 1;
                    ("FAIL", r.detail)
                }
                ProbeStatus::Skip => ("skip", r.detail),
            };
            out.push_str(&format!("{mark}  {}: {detail}\n", p.title));
        }
        if out.is_empty() {
            // Asking for a check that does not exist is a failed request, not a skipped one, and the
            // model needs the ids to pick a real one.
            let ids: Vec<String> = self.probes.iter().map(|p| p.id.to_string()).collect();
            return Ok(ToolOutput::err(format!(
                "no check with id `{}`; the checks are {}",
                only.unwrap_or(""),
                ids.join(", ")
            )));
        }
        let summary = format!("{} check(s) failed", fails);
        let mut o = ToolOutput::ok(format!("{out}{summary}"));
        if fails > 0 {
            o.is_error = true;
        }
        Ok(o)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_unknown_check_id_is_a_failure_that_lists_the_ids() {
        let mut r = crate::Registry::with_builtin();
        r.register(std::sync::Arc::new(Doctor::new("p", &[])));
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let o = r.execute(&ctx, "Doctor", json!({"check":"cache layout stability"}));
        assert!(o.is_error, "an unknown check id is a failed request: {}", o.text);
        assert!(o.text.contains("no check with id"), "{}", o.text);
    }

    use super::*;

    fn defs() -> Vec<Value> {
        vec![json!({"name":"Read","description":"read a file"}), json!({"name":"Bash","description":"run"})]
    }

    #[test]
    fn cache_layout_stable_on_static_tools() {
        let r = cache_layout_stable("SYS", &defs(), false);
        assert!(matches!(r.status, ProbeStatus::Ok), "{}", r.detail);
    }

    #[test]
    fn cache_layout_catches_mid_session_tool_add() {
        let r = cache_layout_stable("SYS", &defs(), true);
        assert!(matches!(r.status, ProbeStatus::Fail));
        assert!(r.detail.contains("tool-set changed"));
    }

    #[test]
    fn doctor_runs_probes_and_marks_failures() {
        let d = Doctor::new("SYS", &defs())
            .with_probe(Probe::new("recorder-consent", "recorder consent", || probe_ok("on (user setting)")))
            .with_probe(Probe::new("provider-reachable", "provider reachability", || probe_fail("connect timeout after 20s")));
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        let out = d.call(&ctx, json!({})).unwrap();
        assert!(out.is_error, "a failing probe marks the output as error");
        assert!(out.text.contains("FAIL  provider reachability: connect timeout"));
        assert!(out.text.contains("1 check(s) failed"));
        assert_eq!(d.kind_for(&json!({"check":"provider-reachable"})), ToolKind::Network);
        assert_eq!(d.kind_for(&json!({"check":"recorder-consent"})), ToolKind::Read);
        let one = d.call(&ctx, json!({"check":"recorder-consent"})).unwrap();
        assert!(!one.is_error && one.text.contains("ok  recorder consent"));
    }
}

#[cfg(test)]
mod provider_probe_tests {
    use super::*;

    #[test]
    fn every_connected_provider_is_probed_and_labelled() {
        let ps = vec![
            json!({"providerId":"custom","config":{"api":{"baseUrl":"https://custom.example/v1"}}}),
            json!({"providerId":"other","config":{"api":{"baseUrl":"https://down.example"}}}),
            json!({"providerId":"nourl","config":{"api":{}}}),
        ];
        let seen = std::cell::RefCell::new(vec![]);
        let r = probe_providers(&ps, &|u: &str| {
            seen.borrow_mut().push(u.to_string());
            if u.contains("down") { Err("connect timeout".into()) } else { Ok((200, 12)) }
        });
        assert!(matches!(r.status, ProbeStatus::Fail));
        assert!(r.detail.contains("custom: HTTP 200") && r.detail.contains("other: connect timeout") && r.detail.contains("nourl: skipped"), "{}", r.detail);
        assert_eq!(*seen.borrow(), vec!["https://custom.example/v1/models".to_string(), "https://down.example/models".to_string()]);
        // a custom-only setup never touches the ChatGPT endpoint
        assert!(!seen.borrow().iter().any(|u| u.contains("chatgpt.com")));
        assert!(matches!(probe_providers(&[], &|_| Ok((200, 1))).status, ProbeStatus::Skip));
    }

    /// The sweep that found this: four providers, four 404s, and the doctor printed
    /// "ok  provider reachability: ..." with "0 check(s) failed" underneath. An HTTP
    /// status is not a verdict on the provider - only 2xx is.
    #[test]
    fn a_404_is_a_finding_and_not_a_pass() {
        let ps = vec![json!({"providerId":"personal-custom-bb448066","config":{"api":{"baseUrl":"https://custom.example/v1"}}})];
        let r = probe_providers(&ps, &|_| Ok((404, 310)));
        assert!(matches!(r.status, ProbeStatus::Fail), "a 404 was reported as ok: {}", r.detail);
        assert!(r.detail.contains("404"), "{}", r.detail);
    }

    /// The catalog reads `{base}/models`. A provider's base URL is not a path it promises
    /// to serve, so probing the base made a 404 look like a verdict on the provider.
    #[test]
    fn the_probe_asks_the_models_path_the_catalog_asks() {
        let ps = vec![json!({"providerId":"p","config":{"api":{"baseUrl":"https://custom.example/v1/"}}})];
        let seen = std::cell::RefCell::new(vec![]);
        let _ = probe_providers(&ps, &|u: &str| { seen.borrow_mut().push(u.to_string()); Ok((200, 5)) });
        assert_eq!(*seen.borrow(), vec!["https://custom.example/v1/models".to_string()]);
    }
}
