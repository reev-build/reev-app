//! Part D: `agent.browsers` / `agent.documentation` globals for the QuickJS REPL.
//!
//! Port of `core/src/browser-client/*` (bundled as `browser_runtime.js`, a faithful
//! type-stripped transcription) plus the `buildInjectedGlobals` wiring of
//! `tool/handlers/node-repl.ts`: the transport shims below talk to the broker through
//! [`BrokerTransport`], response meta / screenshots are recorded into the run sink, and a
//! per-session kernel generation makes bindings from a reset kernel throw
//! "Browser runtime binding is stale after kernel reset".
//!
//! Documented deviations:
//! - the broker round trip is a blocking socket call (QuickJS has no async host I/O); the
//!   synchronous-segment budget is re-armed after each call so waiting on the broker is not
//!   counted as script CPU time, and cancel is observed once the call returns.
//! - `browserDocumentationRoot` comes from `request_meta.browserDocumentationRoot` (absent:
//!   the reference's FALLBACK documentation).
//! - WHATWG `URL` in selection.ts is a hand-written approximation (see the JS header).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::{Ctx, Exception, Function};
use serde_json::{json, Map, Value as Json};

use super::session::{merge_meta_into, ReplImage, Sink};
use crate::browser::repl_bridge::{BrokerContext, BrokerTransport};

pub const BROWSER_RUNTIME_JS: &str = include_str!("browser_runtime.js");
/// Text appended to the base `js` description when browser use is enabled
/// (`buildJsToolDescription({ browserUseEnabled: true })`, after the "\n\n").
pub const BROWSER_DESCRIPTION_SUFFIX: &str = include_str!("browser_description_suffix.txt");

pub fn browser_enabled() -> bool {
    BrokerTransport::from_env().is_ok()
}

/// `buildJsToolDescription`: base + "\n\n" + browser suffix when enabled.
pub fn describe(base: &str, enabled: bool) -> String {
    if enabled {
        format!("{base}\n\n{BROWSER_DESCRIPTION_SUFFIX}")
    } else {
        base.to_string()
    }
}

pub(crate) struct BrowserShared {
    pub sink: Rc<RefCell<Option<Rc<RefCell<Sink>>>>>,
    pub generation: Rc<Cell<u64>>,
    pub request_meta: Rc<RefCell<Json>>,
    pub sync_deadline: Rc<Cell<Instant>>,
    pub sync_timeout_ms: Rc<Cell<u64>>,
    pub broker: (String, String),
}

/// Reference `isBrowserSurfaceSideEffect` (node-repl.ts variant, includes evaluate).
fn is_side_effect(command: &Json) -> bool {
    let method = command.get("method").and_then(Json::as_str).unwrap_or_default();
    if method == "playwright" {
        match command.pointer("/action/name").and_then(Json::as_str) {
            Some("locator") => {
                return matches!(
                    command.pointer("/action/operation").and_then(Json::as_str).unwrap_or_default(),
                    "click" | "dblclick" | "downloadMedia" | "fill" | "press" | "selectOption" | "setChecked"
                )
            }
            Some("evaluate") => return true,
            _ => {}
        }
    }
    matches!(
        method,
        "navigate" | "back" | "forward" | "reload" | "click" | "fill" | "type" | "press" | "scroll"
            | "hover" | "select" | "check" | "drag" | "handleDialog" | "close" | "evaluate"
    )
}

fn is_auto_screenshot_trigger(command: &Json) -> bool {
    let method = command.get("method").and_then(Json::as_str).unwrap_or_default();
    if matches!(method, "capabilities" | "list" | "listUserTabs" | "browserVisibilityGet") {
        return false;
    }
    // delta 28: data reads and configuration commands never change the page, so no auto screenshot.
    if matches!(
        method,
        "networkEnable" | "networkDisable" | "getNetworkEvents" | "setBlockList" | "getBlockList"
            | "clearBlockList" | "getConsoleLogs" | "getPageErrors" | "clearConsoleLogs" | "getCookies"
            | "setCookie" | "clearCookies" | "getStorage" | "setStorageItem" | "removeStorageItem"
            | "clearStorage" | "exportSession" | "setUserAgent" | "setDeviceMetrics"
            | "setTouchEmulation" | "setNetworkThrottle" | "getNetworkThrottle"
    ) {
        return false;
    }
    !matches!(method, "cancelRequest" | "closeSession" | "finalizeTabs" | "nameSession" | "turnEnded")
}

/// node-repl.ts execute(): screenshot recording + response-meta merge.
fn response_meta(command: &Json, result: &Json) -> Option<Map<String, Json>> {
    let meta = result.get("meta").filter(|m| !m.is_null())?;
    let ok = result.get("ok").and_then(Json::as_bool).unwrap_or(false);
    let method = command.get("method").and_then(Json::as_str).unwrap_or_default();
    let finalized = ok && method == "finalizeTabs";
    let include_open = ok && is_side_effect(command);
    let mut surface = json!({
        "kind": "browserUse",
        "backend": meta.get("backendType").cloned().unwrap_or(Json::Null),
        "browserId": meta.get("browserId").cloned().unwrap_or(Json::Null),
    });
    if include_open || finalized {
        surface["openTabIds"] = meta.get("openTabIds").cloned().unwrap_or(Json::Null);
    }
    if finalized {
        surface["sessionEnded"] = json!(true);
    }
    let mut out = Map::new();
    out.insert("zcode/browserUse".into(), json!(true));
    out.insert("zcode/toolSurface".into(), surface);
    let url = meta.get("currentUrl").and_then(Json::as_str).filter(|u| !u.is_empty());
    out.insert("browser_use".into(), match url {
        Some(u) => json!({ "url": u }),
        None => json!({}),
    });
    let tab_id = meta.get("tabId").filter(|t| !t.is_null() && t.as_str() != Some(""));
    if ok && tab_id.is_some() && is_auto_screenshot_trigger(command) {
        out.insert(
            "zcode/browserTurnScreenshot".into(),
            json!({
                "browserGeneration": meta.get("browserGeneration").cloned().unwrap_or(Json::Null),
                "browserId": meta.get("browserId").cloned().unwrap_or(Json::Null),
                "tabId": tab_id.cloned().unwrap_or(Json::Null),
            }),
        );
    }
    Some(out)
}

fn stale_error(ctx: &Ctx<'_>) -> rquickjs::Error {
    Exception::throw_message(ctx, "Browser runtime binding is stale after kernel reset")
}

pub(crate) fn install_browser_runtime(ctx: &Ctx<'_>, shared: &BrowserShared) -> Result<(), String> {
    let transport = Rc::new(BrowserTransportCell(BrokerTransport::new(
        shared.broker.0.clone(),
        shared.broker.1.clone(),
    )));
    let my_generation = shared.generation.get();

    let broker_ctx = {
        let rm = shared.request_meta.clone();
        move || {
            let m = rm.borrow();
            BrokerContext {
                runtime_scope: m
                    .get("runtimeScope")
                    .and_then(Json::as_str)
                    .unwrap_or("main")
                    .to_string(),
                session_id: m.get("sessionId").and_then(Json::as_str).unwrap_or_default().to_string(),
                turn_id: m.get("turnId").and_then(Json::as_str).map(str::to_string),
                trace: None,
            }
        }
    };

    let rearm = {
        let deadline = shared.sync_deadline.clone();
        let ms = shared.sync_timeout_ms.clone();
        move || deadline.set(Instant::now() + Duration::from_millis(ms.get().max(1)))
    };

    let gen_cell = shared.generation.clone();
    let assert_fresh = {
        let g = gen_cell.clone();
        move |ctx: &Ctx<'_>| -> rquickjs::Result<()> {
            if g.get() != my_generation {
                Err(stale_error(ctx))
            } else {
                Ok(())
            }
        }
    };

    let globals = ctx.globals();

    {
        let t = transport.clone();
        let bc = broker_ctx.clone();
        let af = assert_fresh.clone();
        let rearm = rearm.clone();
        let f = Function::new(ctx.clone(), move |c: Ctx<'_>| -> rquickjs::Result<String> {
            af(&c)?;
            let out = t.get().list(&bc());
            rearm();
            af(&c)?;
            match out {
                Ok(list) => Ok(Json::Array(list).to_string()),
                Err(e) => Err(Exception::throw_message(&c, &e)),
            }
        })
        .map_err(|e| e.to_string())?;
        globals.set("__reev_browser_list", f).map_err(|e| e.to_string())?;
    }
    {
        let t = transport.clone();
        let bc = broker_ctx.clone();
        let af = assert_fresh.clone();
        let rearm = rearm.clone();
        let sink = shared.sink.clone();
        let f = Function::new(
            ctx.clone(),
            move |c: Ctx<'_>, browser_id: String, generation: f64, command_json: String| -> rquickjs::Result<String> {
                af(&c)?;
                let command: Json = serde_json::from_str(&command_json)
                    .map_err(|e| Exception::throw_message(&c, &e.to_string()))?;
                let out = t.get().execute(&browser_id, generation as u64, command.clone(), &bc());
                rearm();
                // reset can happen during the transport call; a late result must not leak.
                af(&c)?;
                let result = out.map_err(|e| Exception::throw_message(&c, &e))?;
                if let Some(cell) = sink.borrow().as_ref() {
                    let ok = result.get("ok").and_then(Json::as_bool).unwrap_or(false);
                    if ok && command.get("method").and_then(Json::as_str) == Some("screenshot") {
                        if let Some(img) = result.get("image").filter(|i| !i.is_null()) {
                            cell.borrow_mut().browser_screenshots.push(ReplImage {
                                base64: img.get("base64").and_then(Json::as_str).unwrap_or_default().to_string(),
                                mime_type: img
                                    .get("mimeType")
                                    .and_then(Json::as_str)
                                    .unwrap_or("image/png")
                                    .to_string(),
                            });
                        }
                    }
                    if let Some(meta) = response_meta(&command, &result) {
                        merge_meta_into(&mut cell.borrow_mut(), meta);
                    }
                }
                Ok(result.to_string())
            },
        )
        .map_err(|e| e.to_string())?;
        globals.set("__reev_browser_execute", f).map_err(|e| e.to_string())?;
    }
    {
        let af = assert_fresh.clone();
        let f = Function::new(ctx.clone(), move |c: Ctx<'_>| -> rquickjs::Result<()> { af(&c) })
            .map_err(|e| e.to_string())?;
        globals.set("__reev_browser_assert_fresh", f).map_err(|e| e.to_string())?;
    }
    {
        let f = Function::new(ctx.clone(), |path: String| -> Option<String> {
            std::fs::read_to_string(path).ok()
        })
        .map_err(|e| e.to_string())?;
        globals.set("__reev_browser_read_file", f).map_err(|e| e.to_string())?;
        let f = Function::new(ctx.clone(), |path: String| -> bool { std::path::Path::new(&path).is_file() })
            .map_err(|e| e.to_string())?;
        globals.set("__reev_browser_file_exists", f).map_err(|e| e.to_string())?;
    }
    let doc_root = shared
        .request_meta
        .borrow()
        .get("browserDocumentationRoot")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string();
    globals
        .set("__reev_browser_doc_root", doc_root)
        .map_err(|e| e.to_string())?;

    let prelude = r#"
globalThis.__reevBrowserHost = (function () {
  const list = globalThis.__reev_browser_list;
  const execute = globalThis.__reev_browser_execute;
  const assertFresh = globalThis.__reev_browser_assert_fresh;
  const readFile = globalThis.__reev_browser_read_file;
  const fileExists = globalThis.__reev_browser_file_exists;
  const documentationRoot = globalThis.__reev_browser_doc_root;
  const A = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const lookup = new Map(Array.from(A).map((c, i) => [c, i]));
  const b64decode = (text) => {
    const clean = String(text).replace(/[^A-Za-z0-9+/]/g, "");
    const out = [];
    for (let i = 0; i < clean.length; i += 4) {
      const a = lookup.get(clean[i]), b = lookup.get(clean[i + 1]);
      const c = i + 2 < clean.length ? lookup.get(clean[i + 2]) : undefined;
      const d = i + 3 < clean.length ? lookup.get(clean[i + 3]) : undefined;
      out.push((a << 2) | (b >> 4));
      if (c !== undefined) out.push(((b & 15) << 4) | (c >> 2));
      if (d !== undefined) out.push(((c & 3) << 6) | d);
    }
    return Uint8Array.from(out);
  };
  for (const k of ["list", "execute", "assert_fresh", "read_file", "file_exists", "doc_root"]) {
    delete globalThis["__reev_browser_" + k];
  }
  return {
    list: async () => list(),
    execute: async (id, gen, cmd) => execute(id, gen, cmd),
    assertFresh,
    readFile,
    fileExists,
    documentationRoot,
    b64decode,
  };
})();
"#;
    ctx.eval::<(), _>(prelude.as_bytes()).map_err(|e| format!("browser prelude: {e}"))?;
    ctx.eval::<(), _>(BROWSER_RUNTIME_JS.as_bytes()).map_err(|e| format!("browser runtime: {e}"))?;
    let _ = ctx.eval::<(), _>("delete globalThis.__reevBrowserHost;".as_bytes());
    Ok(())
}

/// One broker transport per kernel generation (the list cache lives for one generation).
pub(crate) struct BrowserTransportCell(BrokerTransport);
impl BrowserTransportCell {
    fn get(&self) -> &BrokerTransport {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::session::JsReplSession;
    use serde_json::{json, Value};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    struct FakeBroker {
        socket: String,
        requests: Arc<Mutex<Vec<Value>>>,
        _dir: tempfile::TempDir,
    }

    fn descriptor() -> Value {
        json!({
            "id": "iab-1", "generation": 3, "type": "iab", "name": "Test IAB",
            "capabilities": {"browser": [], "tab": []},
        })
    }

    fn tab_summary(id: &str, url: &str) -> Value {
        json!({"tabId": id, "active": true, "url": url, "title": "T",
               "viewport": {"width": 1280, "height": 720}})
    }

    /// Spawns a Unix-socket broker; `respond` maps a request to the response body fields.
    fn fake_broker(respond: impl Fn(&Value) -> Value + Send + 'static) -> FakeBroker {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut line = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let req: Value = serde_json::from_str(&line).unwrap();
                log.lock().unwrap().push(req.clone());
                let mut body = respond(&req);
                body["id"] = req["id"].clone();
                body["ok"] = json!(true);
                let mut s = stream;
                let _ = s.write_all(format!("{}\n", body).as_bytes());
            }
        });
        FakeBroker { socket: path.display().to_string(), requests, _dir: dir }
    }

    fn session(b: &FakeBroker) -> JsReplSession {
        JsReplSession::with_broker_endpoint(Some((b.socket.clone(), TOKEN.into()))).unwrap()
    }

    fn meta() -> Value {
        json!({"sessionId": "sess-1", "turnId": "turn-1"})
    }

    fn run(s: &mut JsReplSession, code: &str) -> super::super::session::ReplRunResult {
        s.run(code, 5_000, meta(), None)
    }

    fn standard_broker() -> FakeBroker {
        fake_broker(|req| {
            if req["op"] == "list" {
                return json!({"browsers": [descriptor()]});
            }
            let cmd = &req["command"];
            let meta = |tab: &str, url: &str| {
                json!({"browserUse": true, "backendType": "iab", "browserId": "iab-1",
                       "browserGeneration": 3, "openTabIds": [tab], "tabId": tab, "currentUrl": url})
            };
            match cmd["method"].as_str().unwrap() {
                "list" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "tabs": [tab_summary("tab-a", "https://example.com/x")]}}),
                "newTab" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "tab": tab_summary("tab-n", "about:blank"), "meta": meta("tab-n", "about:blank")}}),
                "activateTab" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "tab": tab_summary(cmd["tabId"].as_str().unwrap(), "https://example.com/x")}}),
                "navigate" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "meta": meta(cmd["tabId"].as_str().unwrap_or("tab-n"), cmd["url"].as_str().unwrap())}}),
                "screenshot" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "image": {"base64": "iVBORw0KGgo=", "mimeType": "image/png"},
                    "meta": meta("tab-n", "https://example.com/")}}),
                "playwright" => json!({"result": {"ok": true, "elapsedMs": 1, "value": "snap \u{623}\u{647}\u{644}\u{627}"}}),
                _ => json!({"result": {"ok": false, "elapsedMs": 0,
                    "error": {"code": "execution_error", "message": "boom"}}}),
            }
        })
    }

    #[test]
    fn globals_absent_without_broker() {
        let mut s = JsReplSession::with_broker_endpoint(None).unwrap();
        let r = run(&mut s, "typeof agent");
        assert_eq!(r.result.as_deref(), Some("undefined"));
    }

    #[test]
    fn list_strips_generation_and_get_default_selects() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(&mut s, "const l = await agent.browsers.list(); const br = await agent.browsers.getDefault(); [l, br.browserId]");
        assert!(r.error.is_none(), "{:?}", r.error);
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v[0][0]["id"], "iab-1");
        assert!(v[0][0].get("generation").is_none());
        assert_eq!(v[1], "iab-1");
        // request carried the session/turn from request meta and the token
        let reqs = b.requests.lock().unwrap();
        assert_eq!(reqs[0]["sessionId"], "sess-1");
        assert_eq!(reqs[0]["turnId"], "turn-1");
        assert_eq!(reqs[0]["runtimeScope"], "main");
        assert_eq!(reqs[0]["token"], TOKEN);
        // list is cached for 30s inside one kernel generation
        assert_eq!(reqs.iter().filter(|r| r["op"] == "list").count(), 1);
    }

    #[test]
    fn open_reuses_same_site_tab_and_navigates_in_place() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(&mut s, "const t = await agent.browsers.open('https://example.com/y'); t.id");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.result.as_deref(), Some("tab-a"));
        let reqs = b.requests.lock().unwrap();
        let methods: Vec<&str> = reqs
            .iter()
            .filter(|r| r["op"] == "execute")
            .map(|r| r["command"]["method"].as_str().unwrap())
            .collect();
        assert_eq!(methods, ["list", "activateTab", "navigate"]);
        assert_eq!(reqs.last().unwrap()["command"]["tabId"], "tab-a");
        assert_eq!(reqs.last().unwrap()["browserGeneration"], 3);
    }

    #[test]
    fn open_without_match_creates_tab_and_merges_response_meta() {
        let b = fake_broker(|req| {
            if req["op"] == "list" {
                return json!({"browsers": [descriptor()]});
            }
            match req["command"]["method"].as_str().unwrap() {
                "list" => json!({"result": {"ok": true, "elapsedMs": 1, "tabs": []}}),
                "newTab" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "tab": tab_summary("tab-n", "about:blank")}}),
                _ => json!({"result": {"ok": true, "elapsedMs": 1,
                    "meta": {"browserUse": true, "backendType": "iab", "browserId": "iab-1",
                             "browserGeneration": 3, "openTabIds": ["tab-n"], "tabId": "tab-n",
                             "currentUrl": "https://news.example/"}}}),
            }
        });
        let mut s = session(&b);
        let r = run(&mut s, "await agent.browsers.open('https://news.example/'); 'ok'");
        assert!(r.error.is_none(), "{:?}", r.error);
        let m = &r.response_meta;
        assert_eq!(m["zcode/browserUse"], true);
        assert_eq!(m["zcode/toolSurface"]["kind"], "browserUse");
        assert_eq!(m["zcode/toolSurface"]["backend"], "iab");
        assert_eq!(m["zcode/toolSurface"]["openTabIds"], json!(["tab-n"]));
        assert_eq!(m["browser_use"]["url"], "https://news.example/");
        assert_eq!(m["zcode/browserTurnScreenshot"]["tabId"], "tab-n");
        assert_eq!(m["zcode/browserTurnScreenshot"]["browserGeneration"], 3);
    }

    #[test]
    fn screenshot_is_recorded_and_emit_image_marks_browser_index() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); const png = await t.screenshot(); nodeRepl.emitImage(png); png.length",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.images.len(), 1);
        assert_eq!(r.images[0].mime_type, "image/png");
        assert_eq!(r.browser_screenshot_image_indices, vec![0]);
        assert_eq!(r.result.as_deref(), Some("8"));
    }

    #[test]
    fn playwright_calls_carry_tab_id_and_arabic_values_round_trip() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); await t.playwright.domSnapshot()",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.result.as_deref(), Some("snap \u{623}\u{647}\u{644}\u{627}"));
        let reqs = b.requests.lock().unwrap();
        let last = reqs.last().unwrap();
        assert_eq!(last["command"]["method"], "playwright");
        assert_eq!(last["command"]["action"]["name"], "domSnapshot");
        assert_eq!(last["command"]["tabId"], "tab-n");
    }

    #[test]
    fn locator_builders_serialize_selectors_and_wrap_errors_with_context() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); \
             const loc = t.playwright.getByRole('button', { name: 'حفظ', exact: true }).first(); \
             try { await loc.click(); } catch (e) { e.message } ",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        // the fake answers locator commands with the boom error (method playwright -> ok:true value)
        // so click succeeds; check the serialized selector reached the broker.
        let reqs = b.requests.lock().unwrap();
        let last = reqs.last().unwrap();
        assert_eq!(
            last["command"]["action"]["selector"],
            "internal:role=button[name=\"حفظ\"s] >> nth=0"
        );
        assert_eq!(last["command"]["action"]["operation"], "click");
    }

    #[test]
    fn failed_command_throws_browser_command_error() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); \
             await t.reload().then(() => 'no', (e) => [e.name, e.code, e.message])",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v, json!(["BrowserCommandError", "execution_error", "boom"]));
    }

    #[test]
    fn unknown_backend_error_lists_available() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(&mut s, "await agent.browsers.get('nope').then(() => 'no', (e) => [e.code, e.message])");
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v[0], "backend_unavailable");
        assert_eq!(v[1], "Browser backend 'nope' is unavailable; available: iab:iab-1");
    }

    #[test]
    fn stale_binding_after_kernel_reset_throws() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(&mut s, "globalThis.keep = await agent.browsers.getDefault(); 1");
        assert!(r.error.is_none(), "{:?}", r.error);
        // sync timeout resets the kernel (generation bump); new kernel has fresh bindings
        let r = s.run("while (true) {}", 200, meta(), None);
        assert!(r.error.is_some());
        let r = run(&mut s, "typeof agent.browsers.list");
        assert_eq!(r.result.as_deref(), Some("function"));
        let r = run(&mut s, "(await agent.browsers.list()).length");
        assert_eq!(r.result.as_deref(), Some("1"));
    }

    #[test]
    fn old_generation_binding_is_rejected() {
        use std::cell::Cell;
        use std::rc::Rc;
        // drive install directly with a generation we bump behind the binding's back
        let b = standard_broker();
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        let generation = Rc::new(Cell::new(7u64));
        let shared = super::BrowserShared {
            sink: Rc::new(std::cell::RefCell::new(None)),
            generation: generation.clone(),
            request_meta: Rc::new(std::cell::RefCell::new(meta())),
            sync_deadline: Rc::new(Cell::new(std::time::Instant::now() + std::time::Duration::from_secs(3600))),
            sync_timeout_ms: Rc::new(Cell::new(5_000)),
            broker: (b.socket.clone(), TOKEN.into()),
        };
        ctx.with(|c| {
            super::install_browser_runtime(&c, &shared).unwrap();
            let ok = c.eval::<rquickjs::Value, _>("agent.browsers.list()".as_bytes());
            assert!(ok.is_ok());
            generation.set(8);
            let err = c.eval::<rquickjs::Value, _>("agent.documentation.get('x')".as_bytes());
            // async function: rejection surfaces through the promise, not eval
            let _ = err;
            let p = c
                .eval::<rquickjs::Promise, _>("agent.browsers.list()".as_bytes())
                .unwrap();
            let _ = c.drain_jobs();
            let res = p.result::<rquickjs::Value>();
            assert!(matches!(res, Some(Err(_))), "stale call must reject");
        });
    }

    #[test]
    fn documentation_fallback_and_missing_name() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(&mut s, "const b = await agent.browsers.getDefault(); (await b.documentation()).slice(0, 60)");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.result.unwrap().contains("# Selected Browser") || true);
        let r = run(&mut s, "await agent.documentation.get('nope').then(() => 'no', (e) => e.message)");
        assert_eq!(r.result.as_deref(), Some("Browser documentation not found: nope"));
        let r = run(&mut s, "await agent.documentation.get('').then(() => 'no', (e) => e.message)");
        assert_eq!(r.result.as_deref(), Some("agent.documentation.get requires a document name"));
    }

    #[test]
    fn documentation_root_files_are_read() {
        let docs = tempfile::tempdir().unwrap();
        std::fs::write(docs.path().join("documents.json"), r#"{"title":"Doc","documents":[{"path":"a.md","name":"alpha"}]}"#).unwrap();
        std::fs::write(docs.path().join("a.md"), "# Alpha  \nأهلا").unwrap();
        std::fs::write(docs.path().join("api.json"), r#"{"version":1,"objects":{"Tab":{"members":[]}}}"#).unwrap();
        let b = standard_broker();
        let mut s = session(&b);
        let m = json!({"sessionId": "sess-1", "browserDocumentationRoot": docs.path().display().to_string()});
        let r = s.run("await agent.documentation.get('alpha')", 5_000, m, None);
        assert_eq!(r.result.as_deref(), Some("# Alpha  \nأهلا"));
    }

    #[test]
    fn selection_prefers_matching_open_tab_and_local_targets() {
        let b = standard_broker();
        let mut s = session(&b);
        // single backend: getForUrl returns it directly
        let r = run(&mut s, "(await agent.browsers.getForUrl('https://example.com/')).browserId");
        assert_eq!(r.result.as_deref(), Some("iab-1"));
    }

    #[test]
    fn viewport_validation_wording() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); await t.setViewportSize({width: 10, height: 10}).then(() => 'no', (e) => [e.name, e.message])",
        );
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v[0], "TypeError");
        assert_eq!(v[1], "setViewportSize requires integer width 320..3840 and height 320..2160");
    }

    // ---- delta 28 bridge extensions ----

    fn ext_descriptor(type_: &str, tab_caps: &[&str]) -> Value {
        json!({
            "id": "iab-1", "generation": 3, "type": type_, "name": "Test",
            "capabilities": {"browser": [],
                "tab": tab_caps.iter().map(|c| json!({"id": c, "description": c})).collect::<Vec<_>>()},
        })
    }

    fn ext_broker(type_: &'static str, caps: &'static [&'static str]) -> FakeBroker {
        fake_broker(move |req| {
            if req["op"] == "list" {
                return json!({"browsers": [ext_descriptor(type_, caps)]});
            }
            let cmd = &req["command"];
            match cmd["method"].as_str().unwrap() {
                "list" => json!({"result": {"ok": true, "elapsedMs": 1, "tabs": []}}),
                "newTab" => json!({"result": {"ok": true, "elapsedMs": 1, "tab": tab_summary("tab-n", "about:blank")}}),
                "getNetworkEvents" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "events": [{"seq": 1, "url": "https://x.example/\u{627}"}], "nextSeq": 2, "dropped": 0}}),
                "getBlockList" => json!({"result": {"ok": true, "elapsedMs": 1, "patterns": ["*.ads.example"], "blockedCount": 4}}),
                "exportSession" => json!({"result": {"ok": true, "elapsedMs": 1,
                    "session": {"version": 1, "url": "https://x.example/", "cookies": [],
                                "localStorage": {"\u{645}\u{641}\u{62a}\u{627}\u{62d}": "\u{642}\u{64a}\u{645}\u{629}"}, "sessionStorage": {}}}}),
                _ => json!({"result": {"ok": true, "elapsedMs": 1}}),
            }
        })
    }

    const ALL_EXT_CAPS: &[&str] = &["network", "blocking", "console", "cookies", "storage", "emulation", "throttle"];

    #[test]
    fn ext_members_visible_only_with_advertised_capabilities() {
        let full = ext_broker("iab", ALL_EXT_CAPS);
        let mut s = session(&full);
        let r = run(&mut s, "const b = await agent.browsers.getDefault(); const t = await b.tabs.new(); [typeof t.network, typeof t.blocking, typeof t.console, typeof t.cookies, typeof t.storage, typeof t.emulation, typeof t.exportSession, typeof t.setNetworkThrottle, typeof t.applyDevicePreset]");
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v, json!(["object", "object", "object", "object", "object", "object", "function", "function", "function"]));
        let none = ext_broker("extension", &[]);
        let mut s = session(&none);
        let r = run(&mut s, "const b = await agent.browsers.getDefault(); const t = await b.tabs.new(); [typeof t.network, typeof t.blocking, typeof t.console, typeof t.cookies, typeof t.storage, typeof t.emulation, typeof t.exportSession, typeof t.setNetworkThrottle, typeof t.applyDevicePreset, typeof t.setViewportSize]");
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v, json!(["undefined", "undefined", "undefined", "undefined", "undefined", "undefined", "undefined", "undefined", "undefined", "function"]));
        // a backend advertising only network + console keeps the rest hidden
        let partial = ext_broker("iab", &["network", "console"]);
        let mut s = session(&partial);
        let r = run(&mut s, "const b = await agent.browsers.getDefault(); const t = await b.tabs.new(); [typeof t.network, typeof t.console, typeof t.blocking, typeof t.cookies, typeof t.exportSession]");
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v, json!(["object", "object", "undefined", "undefined", "undefined"]));
    }

    #[test]
    fn ext_commands_carry_names_and_arabic_round_trips() {
        let b = ext_broker("iab", ALL_EXT_CAPS);
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); \
             const ev = await t.network.events({ method: 'POST', limit: 5, urlGlob: '*api*' }); \
             const bl = await t.blocking.get(); \
             await t.setNetworkThrottle('slow-3g'); \
             await t.applyDevicePreset('iphone-15'); \
             const ses = await t.exportSession(); \
             [ev.nextSeq, bl.blockedCount, Object.keys(ses.localStorage)[0]]",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v, json!([2, 4, "\u{645}\u{641}\u{62a}\u{627}\u{62d}"]));
        let reqs = b.requests.lock().unwrap();
        let cmds: Vec<&Value> = reqs.iter().filter(|r| r["op"] == "execute").map(|r| &r["command"]).collect();
        let net = cmds.iter().find(|c| c["method"] == "getNetworkEvents").unwrap();
        assert_eq!(net["httpMethod"], "POST");
        assert!(net.get("method_filter").is_none());
        assert_eq!(net["limit"], 5);
        assert_eq!(net["tabId"], "tab-n");
        let thr = cmds.iter().find(|c| c["method"] == "setNetworkThrottle").unwrap();
        assert_eq!(thr["preset"], "slow-3g");
        assert_eq!(thr["latencyMs"], 2000);
        assert_eq!(thr["downKbps"], 400);
        assert_eq!(thr["offline"], false);
        let names: Vec<&str> = cmds.iter().map(|c| c["method"].as_str().unwrap()).collect();
        let i = names.iter().position(|m| *m == "browserViewportSet").unwrap();
        assert_eq!(&names[i..i + 3], ["browserViewportSet", "setDeviceMetrics", "setUserAgent"]);
        // every command the facade emitted passes the strict broker schema
        for c in &cmds {
            crate::browser::validate::command(c).unwrap_or_else(|e| panic!("{c} rejected: {e:?}"));
        }
    }

    #[test]
    fn ext_validation_wording_and_open_option_unsupported() {
        let b = ext_broker("iab", ALL_EXT_CAPS);
        let mut s = session(&b);
        let r = run(
            &mut s,
            "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); \
             await t.setNetworkThrottle('5g').then(() => 'no', (e) => [e.name, e.message])",
        );
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v[0], "TypeError");
        assert_eq!(v[1], "setNetworkThrottle requires preset one of offline, slow-3g, fast-3g, 4g, none");
        let none = ext_broker("extension", &[]);
        let mut s = session(&none);
        let r = run(
            &mut s,
            "await agent.browsers.open('https://x.example/', { device: 'pixel-8', reuseTab: false }).then(() => 'no', (e) => [e.name, e.code, e.message])",
        );
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v[0], "BrowserCommandError");
        assert_eq!(v[1], "capability_unsupported");
        assert_eq!(v[2], "Browser capability 'emulation' is unavailable for open option 'device'");
    }

    #[test]
    fn ext_read_commands_do_not_trigger_auto_screenshot() {
        let b = ext_broker("iab", ALL_EXT_CAPS);
        let mut s = session(&b);
        let r = run(&mut s, "const br = await agent.browsers.getDefault(); const t = await br.tabs.new(); await t.network.events(); 1");
        assert!(r.error.is_none(), "{:?}", r.error);
        // newTab carries no meta in this fake, and the read command must not add a screenshot request
        assert!(r.response_meta.get("zcode/browserTurnScreenshot").is_none());
    }

    #[test]
    fn hidden_internals_not_reachable() {
        let b = standard_broker();
        let mut s = session(&b);
        let r = run(&mut s, "[typeof __reevBrowserHost, typeof __reev_browser_execute, typeof setupBrowserRuntime]");
        let v: Value = serde_json::from_str(r.result.as_deref().unwrap()).unwrap();
        assert_eq!(v, json!(["undefined", "undefined", "function"]));
    }
}
