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
    fn a_screenshot_result_carrying_the_hosts_capture_path_validates() {
        // Every screenshot was rejected before its image reached the transcript with
        // "image.via: expected recognized property, got unrecognized". The field is the device
        // host's own report of which capture path ran (ReevBrowserHost.kt:475, :545), so the schema
        // accepts exactly its two values - and still refuses anything else.
        for via in ["cdp", "software-draw"] {
            let r = json!({"ok": true, "elapsedMs": 12, "image": {"base64": "iVBORw0KGgo=", "mimeType": "image/png", "via": via}});
            assert_eq!(crate::browser::validate::command_result(&r), Ok(()), "via {via} is a path the host reports");
        }
        let bad = json!({"ok": true, "elapsedMs": 12, "image": {"base64": "iVBORw0KGgo=", "mimeType": "image/png", "via": "guessed"}});
        assert!(crate::browser::validate::command_result(&bad).is_err(), "an invented path is still refused");
    }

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
            json!({"method": "screenshot", "clip": {"x": 0, "y": 0, "width": 100, "height": 50}}),
            json!({"method": "select", "ref": "e3", "values": ["a"]}),
            json!({"method": "check", "ref": "e4"}),
            json!({"method": "waitFor", "selector": "#app", "timeoutMs": 5000}),
            json!({"method": "playwrightWaitForTimeout", "timeoutMs": 0}),
            json!({"method": "playwright", "action": {"name": "waitForLoadState", "state": "load"}}),
            json!({"method": "playwright", "action": {"name": "waitForTimeout", "timeoutMs": 0}}),
            json!({"method": "browserViewportSet", "width": 1280, "height": 720}),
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
        // playwright actions outside the two the host runs are refused outright now, so the old
        // selectOption refine (which lived on the locator action) has nothing left to refine
        assert!(validate::command(&json!({"method": "playwright", "action": {"name": "locator",
            "selector": "#s", "operation": "count"}})).is_err());
        assert!(validate::command(&json!({"method": "playwright", "action": {"name": "domSnapshot"}})).is_err());
        // cuaKeypress min 1 key
        assert!(validate::command(&json!({"method": "cuaKeypress", "keys": []})).is_err());
    }

    #[test]
    fn recording_commands_are_not_advertised_while_unimplemented() {
        // The descriptor no longer offers recordingStart/Status/Cancel because the Kotlin host has
        // no arm for them. The `.webm` outputPath refine in validate.rs stays, but it is unreachable
        // until recording lands; what matters here is that the model is not offered the method.
        for m in ["recordingStart", "recordingStatus", "recordingCancel"] {
            let cmd = json!({"method": m, "recordingId": "r", "outputPath": "ok/file.webm"});
            assert!(validate::command(&cmd).is_err(), "{m} is advertised again but the host cannot run it");
        }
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

        // The invalid-result half runs on its own executor with a generous budget. One executor was
        // asserting two different things: the timeout case above SHOULD time out at 100 ms, while
        // this case is about a response with a missing field and should never time out at all. A
        // 100 ms budget made the helper thread's 5 ms poll load-bearing, which is a race on a
        // loaded runner, not a property of the code. The timeout case below still uses 100 ms.
        let bridge2 = FakeBridge::new();
        let exec2 = executor::MobileBrowserExecutor::new(bridge2.clone(), Some(5000), None);
        let b2 = bridge2.clone();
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
        let result = exec2.execute(json!({"method": "back"}), &ctx()).unwrap();
        h.join().unwrap();
        assert_eq!(result["ok"], false);
        assert_eq!(result["error"]["code"], "execution_error");
        assert!(result["error"]["message"].as_str().unwrap().starts_with("browser backend returned invalid result:"));

        exec.dispose();
        exec2.dispose();
        assert!(exec.execute(json!({"method": "back"}), &ctx()).is_err());
        assert!(exec2.execute(json!({"method": "back"}), &ctx()).is_err());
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

    // --- descriptor / dispatch parity (fails the build, not a warning) ---
    //
    // The descriptor is what the model sees; the Kotlin host is what can run a command. An
    // advertised command dispatch cannot handle is the model being lied to - it will keep trying
    // something that cannot work - and an implemented command nobody advertises is unreachable.
    // KNOWN_UNIMPLEMENTED is the reviewed gap and must equal the advertised-but-unimplemented set
    // exactly, so this fails both when the gap grows and when one of these is implemented but
    // left in the table. The command ids come from the real schema, not from parsing it.

    // The dialog pair is the deliberate exception. The descriptor and the JS runtime both keep
    // getDialog/handleDialog, and ReevBrowserHost.kt has no dispatch arm for either yet, so they are
    // listed here: the gap is reviewed instead of silent, and the assertion below still fails if any
    // other command is advertised without an arm.
    //
    // Exit condition, so this does not become permanent: trim the pair only when the dialog helper
    // (createJsDialog in browser_runtime.js) and the tab dialog accessor (getJsDialog) are refactored
    // onto some other surface, or when ReevBrowserHost.kt gains getDialog/handleDialog dispatch arms.
    // In that second case they leave this table in the same commit that adds the arms, because the
    // assertion below requires the table to equal the advertised-but-unimplemented set exactly.
    const KNOWN_UNIMPLEMENTED: &[&str] = &["getDialog", "handleDialog"];

    /// String literals in the Kotlin host that look like command ids but are not: mouse buttons,
    /// key modifiers, error codes, and the two other `when` subjects in the extension layer.
    const NON_COMMAND_LITERALS: &[&str] = &[
        "Alt", "ControlOrMeta", "Meta", "Shift", "left", "middle", "right", "no_match",
        "not_checkable", "not_editable", "not_select", "ref_not_found", "local", "session",
    ];

    fn app_runtime_sources() -> String {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../app/android/app/src/main/kotlin/ai/reev/runtime"
        );
        let mut out = String::new();
        for f in ["ReevBrowserHost.kt", "ReevBrowserExt.kt"] {
            let p = format!("{dir}/{f}");
            let s = std::fs::read_to_string(&p).unwrap_or_else(|e| {
                panic!("parity check needs the Android host sources; {p} is not readable: {e}")
            });
            out.push_str(&s);
            out.push('\n');
        }
        out
    }

    /// The labels of one dispatch arm, or None when the line's left-of-arrow text is not a
    /// label list. Structure is checked, not characters: quoted literals separated by commas.
    fn arm_labels(line: &str) -> Option<Vec<String>> {
        let arrow = line.find("->")?;
        let mut rest = &line[..arrow];
        let mut out = Vec::new();
        loop {
            let Some(a) = rest.find('"') else { break };
            if !rest[..a].chars().all(|c| c == ',' || c.is_whitespace()) { return None; }
            let after = &rest[a + 1..];
            let b = after.find('"')?;
            out.push(after[..b].to_string());
            rest = &after[b + 1..];
        }
        if out.is_empty() || !rest.chars().all(|c| c.is_whitespace()) { return None; }
        Some(out)
    }

    /// Command ids the Kotlin dispatch actually has an arm for.
    ///
    /// Scoped to the two real dispatch `when` blocks rather than every `->` in the file, because
    /// Kotlin uses `->` for lambdas, map literals and other `when`s too. A refactor that moves or
    /// renames either header fails loudly here instead of silently shrinking the implemented set.
    fn dispatch_ids(src: &str) -> std::collections::BTreeSet<String> {
        let mut ids = std::collections::BTreeSet::new();
        for header in ["cmd.getString(\"method\")", "return when (method)"] {
            let at = src.find(header)
                .unwrap_or_else(|| panic!("dispatch header not found in the Android host: {header}"));
            let mut depth = 0i32;
            let mut opened = false;
            for line in src[at..].lines() {
                if let Some(labels) = arm_labels(line) {
                    for id in labels {
                        if !NON_COMMAND_LITERALS.contains(&id.as_str()) && !id.is_empty() {
                            ids.insert(id);
                        }
                    }
                }
                for ch in line.chars() {
                    if ch == '{' { depth += 1; opened = true; }
                    else if ch == '}' { depth -= 1; }
                }
                if opened && depth <= 0 { break; }
            }
        }
        ids
    }

    /// Advertised method ids and the property names each variant declares.
    fn advertised() -> std::collections::BTreeMap<String, Vec<String>> {
        let schema = schemas::command();
        let mut out = std::collections::BTreeMap::new();
        for v in schema["oneOf"].as_array().expect("command schema is a oneOf") {
            let Some(id) = v["properties"]["method"]["const"].as_str() else { continue };
            let props = v["properties"].as_object().expect("variant properties");
            out.insert(id.to_string(), props.keys().cloned().collect());
        }
        out
    }

    #[test]
    fn descriptor_and_dispatch_agree_on_the_command_set() {
        let adv = advertised();
        let src = app_runtime_sources();
        let impl_ids = dispatch_ids(&src);
        assert!(!adv.is_empty(), "parsed no advertised commands - the schema reader is broken");
        assert!(!impl_ids.is_empty(), "parsed no dispatch ids - the Kotlin scan is broken, not the code");

        let mut unimpl: Vec<&str> = adv.keys().filter(|k| !impl_ids.contains(*k)).map(|s| s.as_str()).collect();
        unimpl.sort_unstable();
        let mut known: Vec<&str> = KNOWN_UNIMPLEMENTED.to_vec();
        known.sort_unstable();
        assert_eq!(
            unimpl, known,
            "advertised-but-unimplemented drifted from the reviewed table: the model is being \
             offered a command the host cannot run, or a command was implemented and left listed"
        );

        let extra: Vec<&String> = impl_ids.iter().filter(|k| !adv.contains_key(*k)).collect();
        assert!(extra.is_empty(), "implemented but not advertised (unreachable by the model): {extra:?}");
    }

    /// The playwright method carries its real command inside the command: every action arrives as
    /// method "playwright" with an action name, so `descriptor_and_dispatch_agree_on_the_command_set`
    /// cannot see it. ReevBrowserHost.kt:129-134 answers only waitForLoadState and waitForTimeout and
    /// throws Unsupported("playwright.<name>") for every other name, which makes the advertised action
    /// list a separate surface that drifts on its own. It had: six advertised names had no arm, and a
    /// seventh the host accepts (waitForTimeout) was not advertised, so playwright.waitForTimeout was
    /// a validation error on a call the host could have run.
    const HOST_PLAYWRIGHT_ACTIONS: &[&str] = &["waitForLoadState", "waitForTimeout"];

    #[test]
    fn playwright_action_list_matches_the_host_dispatch() {
        let schema = schemas::playwright_action();
        let mut advertised: Vec<&str> = schema["oneOf"]
            .as_array()
            .expect("playwright_action is a oneOf")
            .iter()
            .filter_map(|v| v["properties"]["name"]["const"].as_str())
            .collect();
        assert!(!advertised.is_empty(), "read no playwright action names - the schema reader is broken");
        advertised.sort_unstable();
        let mut host: Vec<&str> = HOST_PLAYWRIGHT_ACTIONS.to_vec();
        host.sort_unstable();
        assert_eq!(
            advertised, host,
            "playwright action list drifted from ReevBrowserHost.kt:129-134, which runs only \
             waitForLoadState and waitForTimeout and throws Unsupported for every other name"
        );
    }

    /// Every key the Kotlin dispatch reads off the command object must be declared by some
    /// advertised variant. Since unknown keys are refused by the runtime, a dispatch that reads
    /// an undeclared key is a command that fails at validation rather than doing its job.
    #[test]
    fn every_key_dispatch_reads_is_declared_in_the_descriptor() {
        let adv = advertised();
        let mut declared: std::collections::BTreeSet<String> = ["method".into(), "tabId".into()].into_iter().collect();
        for props in adv.values() { declared.extend(props.iter().cloned()); }

        let src = app_runtime_sources();
        let mut read: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        // Only the command object is schema-validated; the context object (`c`) is not, so its
        // keys such as workspaceKey are deliberately not part of this check.
        for pat in ["cmd.has(\"", "cmd.getString(\"", "cmd.optString(\"", "cmd.getDouble(\"",
                    "cmd.getInt(\"", "cmd.optInt(\"", "cmd.getBoolean(\"", "cmd.optBoolean(\"",
                    "cmd.optJSONArray(\"", "cmd.optJSONObject(\""] {
            let mut from = 0;
            while let Some(i) = src[from..].find(pat) {
                let start = from + i + pat.len();
                if let Some(end) = src[start..].find('"') {
                    read.insert(src[start..start + end].to_string());
                }
                from = start;
            }
        }
        assert!(!read.is_empty(), "parsed no command keys - the Kotlin scan is broken");
        let undeclared: Vec<&String> = read.iter().filter(|k| !declared.contains(*k)).collect();
        assert!(undeclared.is_empty(), "dispatch reads keys no advertised schema declares, so validation will refuse them: {undeclared:?}");
    }

    // --- stealth: named overrides, individually switchable, and stock when off ---

    #[test]
    fn every_stealth_override_is_named_switchable_and_documented() {
        use crate::browser::stealth;
        let ids: Vec<&str> = stealth::OVERRIDES.iter().map(|o| o.id).collect();
        let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "duplicate override id");
        for o in stealth::OVERRIDES {
            assert!(!o.why.trim().is_empty(), "override {} has no recorded reason", o.id);
            assert!(!o.title.trim().is_empty(), "override {} has no title", o.id);
        }
        // Defaults are exactly the overrides marked default_enabled.
        let mut defaults = stealth::default_enabled();
        defaults.sort_unstable();
        let mut expected: Vec<&str> = stealth::OVERRIDES.iter().filter(|o| o.default_enabled).map(|o| o.id).collect();
        expected.sort_unstable();
        assert_eq!(defaults, expected);
        // Each one is switchable on its own, and nothing else comes with it.
        for id in &ids {
            let on = stealth::resolve(&[id.to_string()]);
            assert_eq!(on.len(), 1, "override {id} did not resolve alone");
            assert_eq!(on[0].id, *id);
        }
        // All off is a real state: nothing resolves, so the host applies nothing.
        assert!(stealth::resolve(&[]).is_empty(), "with every override off, nothing may be applied");
        // Unknown ids are dropped rather than fatal.
        assert!(stealth::resolve(&["no-such-override".to_string()]).is_empty());
        // What we deliberately do not spoof is recorded with a reason, per the no-black-box rule.
        assert!(!stealth::NOT_SPOOFED.is_empty());
        for (name, why) in stealth::NOT_SPOOFED {
            assert!(!name.trim().is_empty() && why.trim().len() > 20, "unexplained non-spoof: {name}");
        }
    }

    /// The UA override must be in place before anything can navigate. Statically that is a
    /// structural property, not a line-number one: the only WebView the host ever creates is
    /// constructed inside `hardened`, and inside it the UA is assigned before the client, the
    /// layout and the return. File order is not enough - the navigate handler sits earlier in the
    /// file - so the check is about creation order, which is what a first request actually follows.
    #[test]
    fn the_user_agent_override_is_applied_before_the_first_load() {
        let src = app_runtime_sources();
        let constructions = src.matches("WebView(ctx)").count();
        assert_eq!(constructions, 1, "exactly one place may create the WebView, so one place configures it");
        let create = src.find("WebView(ctx)").unwrap();
        let guard = src.find("StealthOverrides.UA in StealthOverrides.enabled")
            .expect("the UA override must be applied behind a membership guard");
        let assign = src.find("settings.userAgentString =").expect("the UA override must assign the UA");
        assert!(create < guard && guard < assign, "the UA must be assigned after the view exists and behind the guard");
        assert!(assign - guard < 600, "the UA assignment must be the guarded action, not a later one");
        for marker in ["webViewClient =", "layout(web)"] {
            let at = src.find(marker).unwrap_or_else(|| panic!("{marker} missing from the host"));
            assert!(assign < at, "{marker} must come after the UA override, or the first request leaves with the WebView UA");
        }
    }

    /// Media autoplay must be allowed, and it must be set on the one WebView the host builds.
    ///
    /// Ahmed asked for a browser that can play a video with sound. Android's default is
    /// `mediaPlaybackRequiresUserGesture = true`, and a page the agent opened has no user gesture
    /// to spend on it, so the video sits paused with no error - which reads as a broken browser.
    /// The setting is a property of `WebSettings`, so the only honest static proof is that it is
    /// assigned inside the same `settings.apply { }` block that builds the one WebView, and that
    /// nothing re-enables it later. The device half of this test is the emulator run recorded in
    /// docs/media-autoplay-device-test.md.
    #[test]
    fn media_autoplay_is_allowed_in_the_hardened_settings() {
        let src = app_runtime_sources();
        let settings = src.find("web.settings.apply {")
            .expect("the host configures its WebView through one settings.apply block");
        let block_end = src[settings..]
            .find("CookieManager.getInstance().setAcceptThirdPartyCookies")
            .map(|i| settings + i)
            .expect("the settings block ends before the cookie policy is applied");
        let block = &src[settings..block_end];
        assert!(
            block.contains("mediaPlaybackRequiresUserGesture = false"),
            "autoplay must be allowed in the hardened settings block, or every video the agent opens \
             stays paused with no error"
        );
        assert!(
            !src.contains("mediaPlaybackRequiresUserGesture = true"),
            "nothing may re-enable the gesture requirement; that silently mutes video again"
        );
    }
}
