//! Tests for the browser module: schema fidelity, validation refines, executor relay,
//! broker auth/echo, REPL client cache and meta merge.

#[cfg(test)]
mod tests {
    use crate::ports::BrowserControlPort;
    use crate::browser::repl_bridge::{self, BrokerContext, SessionMetaSink};
    use crate::browser::{broker, executor, schemas, validate};
    use crate::contract::validate as cvalidate;
    use serde_json::{json, Value};
    
    use std::sync::{Arc, Mutex};

    // --- schema validation ---

    #[test]
    fn command_accepts_all_core_variants() {
        for cmd in [
            json!({"method": "navigate", "url": "https://example.com"}),
            json!({"method": "back"}),
            json!({"method": "click", "x": 10, "y": 20, "doubleClick": true}),
            json!({"method": "click", "ref": "e1", "button": "right", "modifiers": ["ControlOrMeta"]}),
            json!({"method": "fill", "ref": "e2", "value": "أهلا"}),
            json!({"method": "type", "text": "hello"}),
            json!({"method": "press", "key": "Enter"}),
            json!({"method": "cuaKeypress", "keys": ["Control", "a"]}),
            json!({"method": "cuaScroll", "x": 1, "y": 2, "scrollX": 0, "scrollY": 300}),
            json!({"method": "domCuaScroll", "scrollX": 0, "scrollY": -100}),
            json!({"method": "screenshot", "clip": {"x": 0, "y": 0, "width": 100, "height": 50}}),
            json!({"method": "select", "ref": "e3", "values": ["a"]}),
            json!({"method": "check", "ref": "e4"}),
            json!({"method": "drag", "from": {"x": 1, "y": 1}, "to": {"x": 2, "y": 2}}),
            json!({"method": "cuaDrag", "path": [{"x": 0, "y": 0}, {"x": 5, "y": 5}]}),
            json!({"method": "waitFor", "selector": "#app", "timeoutMs": 5000}),
            json!({"method": "playwrightWaitForTimeout", "timeoutMs": 0}),
            json!({"method": "playwright", "action": {"name": "waitForLoadState", "state": "load"}}),
            json!({"method": "playwright", "action": {"name": "locator", "selector": "#x", "operation": "count"}}),
            json!({"method": "browserViewportSet", "width": 1280, "height": 720}),
            json!({"method": "recordingStatus", "recordingId": "r1", "outputPath": "out/run.webm"}),
            json!({"method": "finalizeTabs", "keep": [{"tabId": "t1", "status": "handoff"}]}),
            json!({"method": "handleDialog", "accept": true, "promptText": "x"}),
            json!({"method": "list"}),
        ] {
            validate::command(&cmd).unwrap_or_else(|e| panic!("{cmd} rejected: {e:?}"));
        }
    }

    #[test]
    fn delta28_extension_commands_validate_strictly() {
        for cmd in [
            json!({"method": "networkEnable", "bodyMaxBytes": 262144, "textTypesOnly": true}),
            json!({"method": "getNetworkEvents", "sinceSeq": 0, "limit": 500, "urlGlob": "*api*", "httpMethod": "GET", "resourceType": "xhr"}),
            json!({"method": "setBlockList", "patterns": ["*.doubleclick.net", "ads.example.com"]}),
            json!({"method": "getConsoleLogs", "levels": ["warn", "error"], "limit": 1000}),
            json!({"method": "getPageErrors"}),
            json!({"method": "setCookie", "name": "a", "value": "\u{628}", "domain": "example.com", "sameSite": "Lax", "secure": true}),
            json!({"method": "getStorage", "area": "local", "origin": "https://example.com"}),
            json!({"method": "setStorageItem", "area": "session", "key": "k", "value": "v"}),
            json!({"method": "importSession", "session": {"version": 1, "cookies": []}}),
            json!({"method": "setUserAgent", "reset": true}),
            json!({"method": "setDeviceMetrics", "width": 393, "height": 852, "deviceScaleFactor": 3, "mobile": true, "touch": true}),
            json!({"method": "setTouchEmulation", "enabled": false}),
            json!({"method": "setNetworkThrottle", "preset": "offline", "offline": true, "latencyMs": 0, "downKbps": 0, "upKbps": 0}),
            json!({"method": "getNetworkThrottle"}),
        ] {
            validate::command(&cmd).unwrap_or_else(|e| panic!("{cmd} rejected: {e:?}"));
        }
        for bad in [
            json!({"method": "getNetworkEvents", "limit": 501}),
            json!({"method": "getNetworkEvents", "surprise": 1}),
            json!({"method": "setBlockList"}),
            json!({"method": "getStorage", "area": "cookie"}),
            json!({"method": "setCookie", "name": "a"}),
            json!({"method": "setNetworkThrottle", "preset": "5g"}),
            json!({"method": "setDeviceMetrics", "width": 100, "height": 720}),
            json!({"method": "getConsoleLogs", "levels": ["trace"]}),
        ] {
            assert!(validate::command(&bad).is_err(), "{bad} accepted");
        }
    }

    #[test]
    fn delta28_results_state_and_descriptor() {
        validate::command_result(&json!({"ok": true, "elapsedMs": 1, "events": [], "nextSeq": 3, "dropped": 0,
            "timing": [], "bodiesCaptured": false})).unwrap();
        validate::command_result(&json!({"ok": true, "elapsedMs": 1,
            "state": {"url": "u", "title": "t", "canGoBack": false, "canGoForward": false, "blockedCount": 2}})).unwrap();
        validate::backend_descriptor(&executor::android_webview_descriptor()).unwrap();
        let d = executor::android_webview_descriptor();
        let ids: Vec<&str> = d["capabilities"]["tab"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        for id in ["network", "blocking", "console", "cookies", "storage", "emulation"] {
            assert!(ids.contains(&id), "iab descriptor missing {id}");
        }
        assert!(!ids.contains(&"throttle"), "throttle must not be advertised (throughput not shaped)");
        for m in ["getNetworkEvents", "setBlockList", "getConsoleLogs", "exportSession", "setNetworkThrottle"] {
            assert!(!repl_bridge::is_auto_screenshot_trigger_command(&json!({"method": m})));
        }
    }

    #[test]
    fn ref_actions_are_advertised_honestly() {
        let d = executor::android_webview_descriptor();
        validate::backend_descriptor(&d).unwrap();
        let caps = d["capabilities"]["tab"].as_array().unwrap();
        let ids: Vec<&str> = caps.iter().map(|c| c["id"].as_str().unwrap()).collect();
        for id in ["fill", "hover", "select", "check"] {
            assert!(ids.contains(&id), "iab descriptor missing {id}");
        }
        let ov = &d["apiSupportOverrides"];
        // ref actions are implemented, so their overrides flip on
        assert_eq!(ov["click.ref"], true);
        assert_eq!(ov["fill.ref"], true);
        // nothing else moved: playwright stays off, and screenshots stay viewport-only
        assert_eq!(ov["playwright.locator"], false);
        assert_eq!(ov["playwright.evaluate"], false);
        let shot = caps.iter().find(|c| c["id"] == "screenshot").unwrap();
        assert!(!shot["description"].as_str().unwrap().contains("ref"));
        // the synthetic-event limits are stated where the model reads them, not hidden
        let click = caps.iter().find(|c| c["id"] == "click").unwrap();
        assert!(click["description"].as_str().unwrap().contains("PARTIAL"));
    }

    #[test]
    fn command_rejects_strict_violations_and_bounds() {
        // unknown key (strict object)
        assert!(validate::command(&json!({"method": "back", "surprise": 1})).is_err());
        // unknown method
        assert!(validate::command(&json!({"method": "explode"})).is_err());
        // missing required
        assert!(validate::command(&json!({"method": "navigate"})).is_err());
        // viewport bounds
        assert!(validate::command(&json!({"method": "browserViewportSet", "width": 100, "height": 720})).is_err());
        assert!(validate::command(&json!({"method": "browserViewportSet", "width": 1280, "height": 4000})).is_err());
        // selectOption refine: at least one of value/label/index
        assert!(validate::command(&json!({"method": "playwright", "action": {"name": "locator",
            "selector": "#s", "operation": "selectOption", "selections": [{}]}})).is_err());
        assert!(validate::command(&json!({"method": "playwright", "action": {"name": "locator",
            "selector": "#s", "operation": "selectOption", "selections": [{"label": "L"}]}})).is_ok());
        // cuaKeypress min 1 key
        assert!(validate::command(&json!({"method": "cuaKeypress", "keys": []})).is_err());
    }

    #[test]
    fn recording_output_path_refines() {
        let base = |p: &str| json!({"method": "recordingStatus", "recordingId": "r", "outputPath": p});
        assert!(validate::command(&base("/abs/x.webm")).is_err());
        assert!(validate::command(&base("C:\\x.webm")).is_err());
        assert!(validate::command(&base("../escape.webm")).is_err());
        assert!(validate::command(&base("a//b.webm")).is_err());
        assert!(validate::command(&base("ok/file.mp4")).is_err());
        assert!(validate::command(&base("ok/file.WEBM")).is_ok());
        let err = validate::command(&base("ok/file.mp4")).unwrap_err();
        assert_eq!(err[0].expected, "recording outputPath must end with .webm");
    }

    #[test]
    fn command_result_validation() {
        let good = json!({"ok": true, "elapsedMs": 12,
            "state": {"url": "https://x", "title": "t", "canGoBack": true, "canGoForward": false}});
        validate::command_result(&good).unwrap();
        let bad = json!({"ok": true});
        assert!(validate::command_result(&bad).is_err());
        let err_bad = json!({"ok": false, "elapsedMs": 0,
            "error": {"code": "not_a_code", "message": "m"}});
        assert!(validate::command_result(&err_bad).is_err());
        let dialog = json!({"ok": true, "elapsedMs": 1, "dialog": Value::Null});
        validate::command_result(&dialog).unwrap();
    }

    // --- executor relay ---

    struct FakeBridge {
        pub sent: Mutex<Vec<String>>,
        pub handler: Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>>,
    }
    impl FakeBridge {
        fn new() -> Arc<Self> {
            Arc::new(Self { sent: Mutex::new(vec![]), handler: Mutex::new(None) })
        }
        fn respond(&self, line: &str) {
            let h = self.handler.lock().unwrap().clone().unwrap();
            h(line);
        }
    }
    impl executor::MobileBrowserBridge for FakeBridge {
        fn write_request(&self, payload: &str) {
            self.sent.lock().unwrap().push(payload.to_string());
        }
        fn on_response(&self, handler: Arc<dyn Fn(&str) + Send + Sync>) -> Box<dyn FnOnce() + Send> {
            *self.handler.lock().unwrap() = Some(handler);
            Box::new(|| {})
        }
    }

    fn ctx() -> executor::MobileBrowserRequestContext {
        executor::MobileBrowserRequestContext {
            request_id: "req1".into(),
            session_id: "sess1".into(),
            workspace_key: "wk".into(),
            workspace_path: "/repo".into(),
            client_mode: "web-remote-replayable".into(),
            session_context: "live".into(),
            ..Default::default()
        }
    }

    #[test]
    fn executor_roundtrip_and_prefixes() {
        let bridge = FakeBridge::new();
        let exec = executor::MobileBrowserExecutor::new(bridge.clone(), Some(500), None);
        let b2 = bridge.clone();
        let handle = std::thread::spawn(move || {
            // wait for the request line, then answer it
            for _ in 0..100 {
                if let Some(line) = b2.sent.lock().unwrap().first() {
                    let payload: Value = serde_json::from_str(line.strip_prefix(crate::browser::REQUEST_PREFIX).unwrap()).unwrap();
                    let id = payload["id"].as_str().unwrap().to_string();
                    b2.respond(&format!("{}{}\n", crate::browser::RESPONSE_PREFIX,
                        json!({"id": id, "result": {"ok": true, "elapsedMs": 3,
                            "state": {"url": "u", "title": "t", "canGoBack": false, "canGoForward": false}}})));
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("no request written");
        });
        let result = exec.execute(json!({"method": "getState"}), &ctx()).unwrap();
        handle.join().unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["state"]["url"], "u");
        let sent = bridge.sent.lock().unwrap();
        assert!(sent[0].starts_with(crate::browser::REQUEST_PREFIX));
        assert!(sent[0].ends_with('\n'));
        let payload: Value = serde_json::from_str(sent[0].strip_prefix(crate::browser::REQUEST_PREFIX).unwrap()).unwrap();
        assert_eq!(payload["command"]["method"], "getState");
        assert_eq!(payload["context"]["sessionId"], "sess1");
        assert_eq!(payload["context"]["workspaceKey"], "wk");
    }

    #[test]
    fn executor_timeout_and_invalid_result_and_dispose() {
        let bridge = FakeBridge::new();
        let exec = executor::MobileBrowserExecutor::new(bridge.clone(), Some(100), None);
        let err = exec.execute(json!({"method": "reload"}), &ctx()).unwrap_err();
        assert_eq!(err, "mobile browser command timeout: reload");
        assert_eq!(exec.pending_count(), 0);

        // invalid backend result -> execution_error result, not a relay error
        let b2 = bridge.clone();
        let h = std::thread::spawn(move || {
            for _ in 0..100 {
                if let Some(line) = b2.sent.lock().unwrap().last() {
                    let payload: Value = serde_json::from_str(line.strip_prefix(crate::browser::REQUEST_PREFIX).unwrap()).unwrap();
                    let id = payload["id"].as_str().unwrap().to_string();
                    b2.respond(&format!("{}{}\n", crate::browser::RESPONSE_PREFIX,
                        json!({"id": id, "result": {"ok": true}}))); // missing elapsedMs
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        let result = exec.execute(json!({"method": "back"}), &ctx()).unwrap();
        h.join().unwrap();
        assert_eq!(result["ok"], false);
        assert_eq!(result["error"]["code"], "execution_error");
        assert!(result["error"]["message"].as_str().unwrap().starts_with("browser backend returned invalid result:"));

        exec.dispose();
        assert!(exec.execute(json!({"method": "back"}), &ctx()).is_err());
    }

    #[test]
    fn snapshot_dom_as_string_is_coerced_to_a_text_node() {
        // Device 3a0d21b: the Kotlin host returns snapshot.dom as one string; the protocol schema
        // wants an array of nodes, so every snapshot failed schema validation (execution_error).
        let bridge = FakeBridge::new();
        let exec = executor::MobileBrowserExecutor::new(bridge.clone(), Some(2000), None);
        let b2 = bridge.clone();
        let h = std::thread::spawn(move || {
            for _ in 0..200 {
                if let Some(line) = b2.sent.lock().unwrap().last() {
                    let payload: Value = serde_json::from_str(line.strip_prefix(crate::browser::REQUEST_PREFIX).unwrap()).unwrap();
                    let id = payload["id"].as_str().unwrap().to_string();
                    b2.respond(&format!("{}{}\n", crate::browser::RESPONSE_PREFIX,
                        json!({"id": id, "result": {"ok": true, "elapsedMs": 3,
                            "snapshot": {"url": "https://example.com/", "title": "Example",
                                "dom": "Example Domain This domain is for examples",
                                "elements": [], "truncated": false}}})));
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        let result = exec.execute(json!({"method": "snapshot"}), &ctx()).unwrap();
        h.join().unwrap();
        assert_eq!(result["ok"], true, "{result}");
        let dom = result["snapshot"]["dom"].as_array().unwrap();
        assert_eq!(dom.len(), 1);
        assert_eq!(dom[0]["tag"], "#text");
        assert!(dom[0]["text"].as_str().unwrap().contains("Example Domain"));
    }

    #[test]
    fn snapshot_dom_double_encoded_json_is_unwrapped_to_the_array() {
        // If the host builds dom with a nested serializer, it crosses the bridge as a JSON string
        // containing the array; the model should see the nodes, not a wrapped text blob.
        let bridge = FakeBridge::new();
        let exec = executor::MobileBrowserExecutor::new(bridge.clone(), Some(2000), None);
        let b2 = bridge.clone();
        let h = std::thread::spawn(move || {
            for _ in 0..200 {
                if let Some(line) = b2.sent.lock().unwrap().last() {
                    let payload: Value = serde_json::from_str(line.strip_prefix(crate::browser::REQUEST_PREFIX).unwrap()).unwrap();
                    let id = payload["id"].as_str().unwrap().to_string();
                    let dom = json!([{"tag": "h1", "depth": 2, "inViewport": true, "text": "Example Domain"}]).to_string();
                    b2.respond(&format!("{}{}\n", crate::browser::RESPONSE_PREFIX,
                        json!({"id": id, "result": {"ok": true, "elapsedMs": 3,
                            "snapshot": {"url": "https://example.com/", "title": "Example",
                                "dom": dom, "elements": [], "truncated": false}}})));
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        let result = exec.execute(json!({"method": "snapshot"}), &ctx()).unwrap();
        h.join().unwrap();
        assert_eq!(result["ok"], true, "{result}");
        let dom = result["snapshot"]["dom"].as_array().unwrap();
        assert_eq!(dom.len(), 1);
        assert_eq!(dom[0]["tag"], "h1", "the real node array must survive, not a wrapped #text node: {result}");
    }

    #[test]
    fn executor_list_descriptor() {
        let bridge = FakeBridge::new();
        let exec = executor::MobileBrowserExecutor::new(bridge.clone(), Some(500), None);
        // channel failure -> empty list
        assert!(exec.list(&ctx()).is_empty());
        // successful list -> the fixed Android WebView descriptor
        let answered = bridge.sent.lock().unwrap().len();
        let b2 = bridge.clone();
        let h = std::thread::spawn(move || {
            for _ in 0..200 {
                let line = b2.sent.lock().unwrap().get(answered).cloned();
                if let Some(line) = line {
                    let payload: Value = serde_json::from_str(line.strip_prefix(crate::browser::REQUEST_PREFIX).unwrap()).unwrap();
                    let id = payload["id"].as_str().unwrap().to_string();
                    b2.respond(&format!("{}{}\n", crate::browser::RESPONSE_PREFIX,
                        json!({"id": id, "result": {"ok": true, "elapsedMs": 1}})));
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        let list = exec.list(&ctx());
        h.join().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "iab-android-webview");
        // The host implements click-by-ref (ReevBrowserHost.kt `click()`: a `ref` is resolved through
        // window.__reevRefs and clicked at its point), so the descriptor declares it supported and the
        // facade advertises it. This assertion used to say false; it was the last copy of the state
        // before ref actions landed, and `ref_actions_are_advertised_honestly` below already says true.
        assert_eq!(list[0]["apiSupportOverrides"]["click.ref"], true);
        // the descriptor itself must satisfy the backend descriptor schema
        cvalidate(schemas::backend_descriptor(), &list[0]).unwrap();
    }

    // --- broker ---

    struct FakeControl {
        pub browsers: Vec<Value>,
        pub executed: Mutex<Vec<Value>>,
    }
    impl BrowserControlPort for FakeControl {
        fn list(&self, _s: &str, _t: Option<&str>, _tr: Option<&Value>) -> Result<Vec<Value>, String> {
            Ok(self.browsers.clone())
        }
        fn execute(&self, browser_id: &str, gen: u64, _s: &str, _t: Option<&str>, command: Value, _tr: Option<&Value>) -> Result<Value, String> {
            assert_eq!(browser_id, "iab-android-webview");
            assert_eq!(gen, 0);
            self.executed.lock().unwrap().push(command.clone());
            Ok(json!({"ok": true, "elapsedMs": 1}))
        }
    }

    fn broker_request_line(token: &str, extra: Value) -> String {
        let mut v = json!({
            "id": crate::browser::uuid_v4(),
            "token": token,
            "runtimeScope": "main",
            "sessionId": "sess1",
            "op": "list",
        });
        if let (Value::Object(m), Value::Object(x)) = (&mut v, &extra) {
            for (k, val) in x {
                m.insert(k.clone(), val.clone());
            }
        }
        serde_json::to_string(&v).unwrap()
    }

    #[test]
    fn broker_end_to_end_list_and_execute() {
        let control = Arc::new(FakeControl { browsers: vec![executor::android_webview_descriptor()], executed: Mutex::new(vec![]) });
        let b = broker::create_node_repl_browser_broker(control.clone(), None).unwrap();
        std::env::set_var(crate::browser::NODE_REPL_BROWSER_BROKER_SOCKET_ENV, &b.socket_path);
        std::env::set_var(crate::browser::NODE_REPL_BROWSER_BROKER_TOKEN_ENV, &b.token);
        let transport = repl_bridge::BrokerTransport::from_env().unwrap();
        let ctx = BrokerContext { runtime_scope: "main".into(), session_id: "sess1".into(), turn_id: None, trace: None };
        let browsers = transport.list(&ctx).unwrap();
        assert_eq!(browsers[0]["id"], "iab-android-webview");
        let result = transport.execute("iab-android-webview", 0, json!({"method": "reload"}), &ctx).unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(control.executed.lock().unwrap()[0]["method"], "reload");
        b.close();
        assert!(!b.socket_path.exists());
    }

    #[test]
    fn broker_rejects_bad_token_and_caches_list() {
        let control = Arc::new(FakeControl { browsers: vec![], executed: Mutex::new(vec![]) });
        let b = broker::create_node_repl_browser_broker(control.clone(), None).unwrap();
        std::env::set_var(crate::browser::NODE_REPL_BROWSER_BROKER_SOCKET_ENV, &b.socket_path);
        std::env::set_var(crate::browser::NODE_REPL_BROWSER_BROKER_TOKEN_ENV, "0".repeat(64));
        let transport = repl_bridge::BrokerTransport::from_env().unwrap();
        let ctx = BrokerContext { runtime_scope: "main".into(), session_id: "sess1".into(), turn_id: None, trace: None };
        let err = transport.list(&ctx).unwrap_err();
        assert_eq!(err, "Node REPL browser broker request is not authorized");
        b.close();

        // from_env with no vars
        std::env::remove_var(crate::browser::NODE_REPL_BROWSER_BROKER_SOCKET_ENV);
        std::env::remove_var(crate::browser::NODE_REPL_BROWSER_BROKER_TOKEN_ENV);
        match repl_bridge::BrokerTransport::from_env() {
            Err(e) => assert_eq!(e, "Browser control is unavailable for this node_repl session"),
            Ok(_) => panic!("expected unavailable error"),
        }
    }


    #[test]
    fn broker_read_times_out_instead_of_hanging() {
        // A broker that accepts and never answers must not wedge the caller.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hang.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if let Ok(_s) = stream {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
            }
        });
        let transport = repl_bridge::BrokerTransport::new(
            path.display().to_string(),
            "0".repeat(64),
        )
        .with_timeout(std::time::Duration::from_millis(200));
        let ctx = BrokerContext { runtime_scope: "main".into(), session_id: "sess1".into(), turn_id: None, trace: None };
        let err = transport.list(&ctx).unwrap_err();
        assert_eq!(err, "Browser broker did not answer within 0s");
    }

    // --- meta merge helpers ---

    struct FakeSink {
        screenshots: Mutex<Vec<(String, String)>>,
        merged: Mutex<Vec<Value>>,
    }
    impl SessionMetaSink for FakeSink {
        fn record_browser_screenshot(&self, base64: &str, mime: &str) {
            self.screenshots.lock().unwrap().push((base64.to_string(), mime.to_string()));
        }
        fn merge_response_meta(&self, meta: Value) {
            self.merged.lock().unwrap().push(meta);
        }
    }

    #[test]
    fn meta_merge_matches_reference_rules() {
        let sink = FakeSink { screenshots: Mutex::new(vec![]), merged: Mutex::new(vec![]) };
        let meta = json!({"browserUse": true, "backendType": "iab", "browserId": "iab-android-webview",
            "browserGeneration": 0, "openTabIds": ["t1"], "tabId": "t1", "currentUrl": "https://x"});
        // navigate with image -> screenshot recorded + openTabIds published
        let result = json!({"ok": true, "elapsedMs": 1, "meta": meta,
            "image": {"base64": "AAAA", "mimeType": "image/png"}});
        repl_bridge::merge_browser_response_meta(&sink, &json!({"method": "navigate", "url": "https://x"}), &result);
        assert_eq!(sink.screenshots.lock().unwrap().len(), 1);
        let merged = sink.merged.lock().unwrap();
        assert_eq!(merged[0]["zcode/toolSurface"]["openTabIds"], json!(["t1"]));
        assert_eq!(merged[0]["browser_use"]["url"], "https://x");
        assert!(merged[0].get("zcode/browserTurnScreenshot").is_some());
        drop(merged);
        // finalizeTabs -> sessionEnded, and not an auto-screenshot trigger
        repl_bridge::merge_browser_response_meta(&sink, &json!({"method": "finalizeTabs", "keep": []}),
            &json!({"ok": true, "elapsedMs": 1, "meta": meta}));
        let merged = sink.merged.lock().unwrap();
        assert_eq!(merged[1]["zcode/toolSurface"]["sessionEnded"], true);
        assert!(merged[1].get("zcode/browserTurnScreenshot").is_none());
        // pure getters: no openTabIds
        assert!(!repl_bridge::is_browser_surface_side_effect(&json!({"method": "snapshot"})));
        assert!(repl_bridge::is_browser_surface_side_effect(&json!({"method": "playwright",
            "action": {"name": "locator", "selector": "#s", "operation": "click"}})));
        assert!(!repl_bridge::is_browser_surface_side_effect(&json!({"method": "playwright",
            "action": {"name": "locator", "selector": "#s", "operation": "count"}})));
        assert!(!repl_bridge::is_auto_screenshot_trigger_command(&json!({"method": "list"})));
        assert!(!repl_bridge::is_auto_screenshot_trigger_command(&json!({"method": "turnEnded"})));
    }

    #[test]
    fn uuid_and_token_format() {
        let id = crate::browser::uuid_v4();
        let re = regex::Regex::new("(?i)^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$").unwrap();
        assert!(re.is_match(&id));
        assert_eq!(crate::browser::broker_token().len(), 64);
    }

    #[test]
    fn utf16_bounds_in_schemas() {
        // Arabic strings validate structurally; the crate validator counts UTF-16 units.
        let long = "أ".repeat(4001);
        validate::command(&json!({"method": "type", "text": long})).unwrap(); // type.text is unbounded
        // broker token min 32 is a UTF-16-unit bound
        let req = json!({"id": crate::browser::uuid_v4(), "token": "t".repeat(31),
            "runtimeScope": "main", "sessionId": "s", "op": "list"});
        assert!(validate::broker_request(&req).is_err());
    }
}
