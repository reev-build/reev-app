//! In-process `MobileBrowserBridge` for the Android WebView host: replaces the stdio relay (no child process on
//! device). Requests (`REEV_BROWSER_REQ {..}\n` lines) go to a callback the JNI layer registers (Kotlin
//! `ReevBrowserHost.handle`); the host answers with `REEV_BROWSER_RES {..}\n` lines passed to `deliver_response`.
use reev_agent_tools::browser::executor::MobileBrowserBridge;
use std::sync::{Arc, Mutex};

type Handler = Arc<dyn Fn(&str) + Send + Sync>;
pub type RequestSink = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Default, Clone)]
pub struct CallbackBridge {
    sink: Arc<Mutex<Option<RequestSink>>>,
    handlers: Arc<Mutex<Vec<(u64, Handler)>>>,
    next: Arc<Mutex<u64>>,
}

impl CallbackBridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Where requests go (the JNI trampoline into Kotlin). Unset = no WebView host yet: requests are dropped and
    /// the engine side times out / reports backend_unavailable, same as an absent stdio peer.
    pub fn set_request_sink(&self, sink: Option<RequestSink>) {
        // Device-debug marker: on 29d3c22 the Browser tool failed fast, which means the Kotlin
        // host never attached (or detached). This line proves which side ran.
        log::info!(target: "REEV", "REEV_BROWSER host {}", if sink.is_some() { "attached" } else { "detached" });
        *crate::lock_recover(&self.sink) = sink;
    }

    /// A response line from the host.
    pub fn deliver_response(&self, line: &str) {
        let hs: Vec<Handler> = crate::lock_recover(&self.handlers).iter().map(|(_, h)| h.clone()).collect();
        let mut l = line.to_string();
        if !l.ends_with('\n') {
            l.push('\n');
        }
        for h in hs {
            h(&l);
        }
    }
}

impl MobileBrowserBridge for CallbackBridge {
    fn write_request(&self, payload: &str) {
        let sink = crate::lock_recover(&self.sink).clone();
        if let Some(s) = sink {
            s(payload);
        }
    }

    fn is_attached(&self) -> bool {
        crate::lock_recover(&self.sink).is_some()
    }

    fn on_response(&self, handler: Arc<dyn Fn(&str) + Send + Sync>) -> Box<dyn FnOnce() + Send> {
        let id = {
            let mut n = crate::lock_recover(&self.next);
            *n += 1;
            *n
        };
        crate::lock_recover(&self.handlers).push((id, handler));
        let hs = self.handlers.clone();
        Box::new(move || crate::lock_recover(&hs).retain(|(i, _)| *i != id))
    }
}

/// Process-wide bridge: the JNI layer attaches Kotlin to it, `build_production_agent` builds its executor on it.
pub fn global() -> &'static CallbackBridge {
    static G: std::sync::OnceLock<CallbackBridge> = std::sync::OnceLock::new();
    G.get_or_init(CallbackBridge::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_tools::browser::executor::{MobileBrowserExecutor, MobileBrowserRequestContext};
    use serde_json::{json, Value};

    #[test]
    fn executor_round_trips_through_the_host_callback() {
        let bridge = CallbackBridge::new();
        let b2 = bridge.clone();
        // fake Kotlin host: echo an ok state result for whatever request arrives
        bridge.set_request_sink(Some(Arc::new(move |line: &str| {
            let raw = line.trim().strip_prefix("REEV_BROWSER_REQ ").unwrap();
            let v: Value = serde_json::from_str(raw).unwrap();
            let res = json!({"id": v["id"], "result": {"ok": true, "state": {"url": "https://example.com/", "title": "t", "canGoBack": false, "canGoForward": false}, "elapsedMs": 1}});
            let b3 = b2.clone();
            std::thread::spawn(move || b3.deliver_response(&format!("REEV_BROWSER_RES {res}")));
        })));
        let ex = MobileBrowserExecutor::new(Arc::new(bridge.clone()), Some(3000), None);
        let ctx = MobileBrowserRequestContext { request_id: "r".into(), session_id: "s".into(), workspace_key: "w".into(), workspace_path: "/w".into(), client_mode: "desktop-continuous".into(), session_context: "live".into(), ..Default::default() };
        let r = ex.execute(json!({"method": "getState"}), &ctx).unwrap();
        assert_eq!(r["state"]["url"], "https://example.com/");
        assert_eq!(ex.list(&ctx).len(), 1);
        ex.dispose();
    }

    #[test]
    fn no_host_fails_fast_not_timeout() {
        let bridge = CallbackBridge::new();
        let ex = MobileBrowserExecutor::new(Arc::new(bridge), Some(100), None);
        let ctx = MobileBrowserRequestContext { request_id: "r".into(), session_id: "s".into(), workspace_key: "w".into(), workspace_path: "/w".into(), client_mode: "desktop-continuous".into(), session_context: "live".into(), ..Default::default() };
        let started = std::time::Instant::now();
        let e = ex.execute(json!({"method": "navigate", "url": "https://example.com"}), &ctx).unwrap_err();
        assert!(e.contains("no WebView host is attached"), "{e}");
        assert!(started.elapsed() < std::time::Duration::from_millis(100), "must fail fast, not after the command timeout");
        assert!(ex.list(&ctx).is_empty());
    }
}
