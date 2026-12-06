//! `Browser` tool: the agent's way into the Android WebView host. One tool, one strict `BrowserCommand` per call
//! (spec: browser-host-bridge), relayed through `MobileBrowserExecutor` over the in-process `CallbackBridge`.
//! Screenshots are written under `<session cwd>/screenshots/` (inside the workspace the app's file
//! explorer and the model both read; the app cache is only a fallback when that is not writable), the
//! result carries that path instead of base64, and the bytes also ride in `meta.images` so the reply
//! can show the capture.
use reev_agent_tools::browser::executor::{MobileBrowserExecutor, MobileBrowserRequestContext};
use reev_agent_tools::browser::validate;
use reev_agent_tools::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub struct BrowserTool {
    pub exec: Arc<MobileBrowserExecutor>,
    /// Fallback when the session cwd is not writable (app cache; not user-visible).
    pub fallback_dir: PathBuf,
}

/// How many screenshots one directory keeps. A browsing run writes one per screenshot step and
/// nothing else reclaims them, so without a bound a long session fills the user's workspace. 20 covers
/// a long run's recent steps (the model reads a shot from the tool result it came back in, not by
/// re-reading old files), bounds a session at ~20 viewport PNGs - a few hundred KB each, so single
/// digit MB - and only ever touches files this tool named itself.
const KEEP_SCREENSHOTS: usize = 20;

impl BrowserTool {
    pub fn new(exec: Arc<MobileBrowserExecutor>, cache_dir: &std::path::Path) -> Self {
        Self { exec, fallback_dir: cache_dir.join("browser-shots") }
    }

/// Keep the newest `KEEP_SCREENSHOTS` `shot-*.png` files in `dir` and delete the rest. Anything this
/// tool did not name is left alone: the directory belongs to the user.
fn prune_screenshots(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut shots: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with("shot-") && n.ends_with(".png")
        })
        .filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok()).map(|t| (t, e.path())))
        .collect();
    if shots.len() <= KEEP_SCREENSHOTS {
        return;
    }
    shots.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
    let dropped = shots.len() - KEEP_SCREENSHOTS;
    for (_, p) in shots.into_iter().skip(KEEP_SCREENSHOTS) {
        let _ = std::fs::remove_file(p);
    }
    log::info!("REEV_BROWSER_SHOTS prune dir={} kept={KEEP_SCREENSHOTS} dropped={dropped}", dir.display());
}


    /// Write the PNG where the app can read it back: `<cwd>/screenshots/`, i.e. inside the workspace
    /// the file explorer lists. The app cache is the fallback only, because a file there is invisible
    /// to the explorer (the "file does not exist, or this environment cannot access that path" case).
    /// The bytes also go into `meta.images` so the engine can put the picture in the reply.
    fn save_image(&self, cwd: &std::path::Path, result: &mut Value) -> Option<Value> {
        let Some(img) = result.get("image").cloned() else { return None };
        let (Some(b64), Some(mime)) = (img["base64"].as_str(), img["mimeType"].as_str()) else { return None };
        use base64::Engine as _;
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else { return None };
        let name = format!("shot-{}.png", reev_agent_tools::browser::uuid_v4());
        let dir = cwd.join("screenshots");
        let mut path = dir.join(&name);
        let mut saved = std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, &bytes).is_ok();
        if !saved {
            let _ = std::fs::create_dir_all(&self.fallback_dir);
            path = self.fallback_dir.join(&name);
            saved = std::fs::write(&path, &bytes).is_ok();
        }
        // Prune after the write, so the directory settles at exactly KEEP_SCREENSHOTS rather than one
        // over: the shot just taken is the newest and is never the one dropped.
        if saved {
            if let Some(d) = path.parent() {
                Self::prune_screenshots(d);
            }
        }
        if saved {
            result["image"] = json!({"path": path.to_string_lossy(), "mimeType": mime, "bytes": bytes.len()});
            // The bytes go to the engine through `meta.images` (see `call`), never into the text the
            // model reads: a screenshot's base64 would eat the context window.
            Some(json!([{"base64": b64, "mimeType": mime}]))
        } else {
            result["image"] = json!({"omitted": "could not save screenshot"});
            None
        }
    }
}

impl Tool for BrowserTool {
    fn name(&self) -> &str {
        "Browser"
    }
    fn description(&self) -> String {
        "Control the in-app browser (Android WebView). Input: {\"command\": {\"method\": ...}}, e.g. {\"command\": {\"method\": \"navigate\", \"url\": \"https://example.com\"}}. The method is the bare name and each method accepts only its own fields (an unknown field is refused), so the URL rides in its own field and never inside the method string. Supported methods: newTab, navigate {url}, back, forward, reload, getState (tab url/title/history/viewport only, no page text), snapshot {maxElements?} (reads the page text and assigns element refs e1..eN; use this for questions about page content), screenshot (saved to a PNG file, the path is returned; viewport only), click {ref | x,y, button?: left|right|middle, doubleClick?, modifiers?: Alt|Control|Meta|Shift}, fill {ref, value}, type {text, ref?}, hover {ref}, select {ref, values}, check {ref, checked?}, press {key: Enter|Backspace|Escape|Tab|Arrow*}, scroll {x,y, ref?}, waitFor {selector|text|textGone, timeoutMs?}, browserViewportSet {width,height}, getConsoleLogs, close, closeSession. Refs come from the last snapshot and are resolved against it: a stale ref fails with ref_not_found, so take a fresh snapshot after the page changes. Modifiers, right/middle button and doubleClick are synthetic events, and a page that requires trusted input will not react to them. evaluate and playwright locators are not supported. Only http/https to public hosts.".into()
    }
    fn input_schema(&self) -> Value {
        // The command envelope used to declare `method` alone, so the model had to guess where a
        // method's arguments go: on the device it sent {"method": "navigate https://youtube.com"}
        // and read back "expected exactly one matching variant, got 0 matches" (Ahmed's audit,
        // 2026-12-06). The fields below are the union's own names (browser/schemas.rs), repeated
        // here as the shape hint the model sees; `validate::command` still decides, per method.
        json!({"type": "object", "properties": {"command": {
            "type": "object",
            "description": "A BrowserCommand: an object with a `method` and that method's own fields",
            "properties": {
                "method": {"type": "string", "enum": ["newTab", "navigate", "back", "forward", "reload", "getState", "snapshot", "screenshot", "click", "fill", "type", "hover", "select", "check", "press", "scroll", "waitFor", "browserViewportSet", "getConsoleLogs", "close", "closeSession"]},
                "url": {"type": "string", "description": "navigate: the absolute http/https URL to open"},
                "ref": {"type": "string", "description": "click/fill/type/hover/select/check/press/scroll: the element ref from the last snapshot, e.g. e12"},
                "x": {"type": "number", "description": "click/hover/scroll: x coordinate (or scroll delta when no ref)"},
                "y": {"type": "number", "description": "click/hover/scroll: y coordinate (or scroll delta when no ref)"},
                "text": {"type": "string", "description": "type: the text to type; waitFor: wait until this text appears"},
                "textGone": {"type": "string", "description": "waitFor: wait until this text disappears"},
                "selector": {"type": "string", "description": "waitFor: CSS selector to wait for"},
                "value": {"type": "string", "description": "fill: the value to set"},
                "values": {"type": "array", "items": {"type": "string"}, "description": "select: the option values to select"},
                "checked": {"type": "boolean", "description": "check: target state, default true"},
                "key": {"type": "string", "description": "press: Enter | Backspace | Escape | Tab | ArrowUp | ArrowDown | ArrowLeft | ArrowRight"},
                "button": {"type": "string", "enum": ["left", "right", "middle"], "description": "click: mouse button, default left"},
                "doubleClick": {"type": "boolean", "description": "click: double click"},
                "modifiers": {"type": "array", "items": {"type": "string", "enum": ["Alt", "Control", "Meta", "Shift"]}},
                "maxElements": {"type": "number", "description": "snapshot: cap on the element refs assigned"},
                "timeoutMs": {"type": "number", "description": "waitFor: how long to wait"},
                "width": {"type": "number", "description": "browserViewportSet: viewport width, 320-3840"},
                "height": {"type": "number", "description": "browserViewportSet: viewport height, 320-2160"}
            },
            "required": ["method"]}}, "required": ["command"]})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Network
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.pointer("/command/url").and_then(Value::as_str).map(str::to_string)
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let command = input.get("command").cloned().ok_or_else(|| ToolError::InvalidInput("command is required".into()))?;
        validate::command(&command).map_err(|v| ToolError::InvalidInput(v.iter().take(3).map(|x| x.to_string()).collect::<Vec<_>>().join("; ")))?;
        // The shared schema accepts these, but the Android host draws the viewport and ignores them:
        // silently returning a viewport shot for `fullPage: true` is a wrong answer, so refuse it here
        // with the action to take instead.
        if command.get("method").and_then(Value::as_str) == Some("screenshot") {
            for k in ["ref", "fullPage", "clip"] {
                if command.get(k).is_some() {
                    return Err(ToolError::InvalidInput(format!(
                        "screenshot does not support `{k}` on Android: the capture is the visible viewport. Omit `{k}`, take the screenshot, scroll, and take another."
                    )));
                }
            }
        }
        let sid = crate::lock_recover(&ctx.call).session_id.clone();
        let cwd = ctx.cwd().to_string_lossy().into_owned();
        let rc = MobileBrowserRequestContext {
            request_id: reev_agent_tools::browser::uuid_v4(),
            session_id: if sid.is_empty() { "session".into() } else { sid },
            workspace_key: cwd.clone(),
            workspace_path: cwd,
            client_mode: "desktop-continuous".into(),
            session_context: "live".into(),
            ..Default::default()
        };
        let method = command.get("method").and_then(Value::as_str).unwrap_or("?").to_string();
        let mut result = match self.exec.execute(command, &rc) {
            Ok(r) => r,
            Err(e) => {
                // Device-debug marker: the REAL error (backend unavailable / timeout / bridge)
                // reaches logcat; without this the model only saw a generic failure card (29d3c22).
                log::info!(target: "REEV", "REEV_BROWSER error method={method} err={e}");
                return Err(ToolError::Failed(e));
            }
        };
        let is_err = !result.get("ok").and_then(Value::as_bool).unwrap_or(false);
        if is_err {
            let err = result.get("error").cloned().unwrap_or(Value::Null);
            log::info!(target: "REEV", "REEV_BROWSER error method={method} result_err={err}");
        }
        // Device diagnostic (3a0d21b follow-up): ground truth on what the model actually gets
        // from a snapshot - the dom tag sequence, in order, plus truncation flags.
        if method == "snapshot" && !is_err {
            let dom = result.pointer("/snapshot/dom").and_then(Value::as_array);
            let tags = dom.map(|d| {
                let mut t: Vec<&str> = d.iter().filter_map(|n| n.get("tag").and_then(Value::as_str)).take(60).collect();
                if d.len() > 60 {
                    t.push("...");
                }
                t.join(",")
            });
            let elems = result.pointer("/snapshot/elements").and_then(Value::as_array).map_or(0, Vec::len);
            log::info!(target: "REEV", "REEV_BROWSER snapshot domNodes={} elems={elems} domTruncated={} truncated={} tags=[{}]",
                dom.map_or(0, Vec::len),
                result.pointer("/snapshot/domTruncated").and_then(Value::as_bool).unwrap_or(false),
                result.pointer("/snapshot/truncated").and_then(Value::as_bool).unwrap_or(false),
                tags.unwrap_or_else(|| "<no-dom>".into()));
        }
        let image_blocks = self.save_image(&ctx.cwd(), &mut result);
        let text = serde_json::to_string(&result).unwrap_or_default();
        // `meta.images` is pulled by the engine's output_media hook and projected into the reply; it is
        // added after the text is rendered so the base64 never reaches the model.
        if let Some(blocks) = image_blocks {
            result["images"] = blocks;
        }
        Ok(ToolOutput { text, is_error: is_err, meta: result })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser_bridge::CallbackBridge;

    #[test]
    fn strict_validation_and_screenshot_saved_to_file() {
        let t = tempfile::tempdir().unwrap();
        let bridge = CallbackBridge::new();
        let b2 = bridge.clone();
        bridge.set_request_sink(Some(Arc::new(move |line: &str| {
            let v: Value = serde_json::from_str(line.trim().strip_prefix("REEV_BROWSER_REQ ").unwrap()).unwrap();
            let png = "iVBORw0KGgo="; // 8 bytes, content irrelevant
            let res = json!({"id": v["id"], "result": {"ok": true, "image": {"base64": png, "mimeType": "image/png"}, "elapsedMs": 2}});
            let b3 = b2.clone();
            std::thread::spawn(move || b3.deliver_response(&format!("REEV_BROWSER_RES {res}")));
        })));
        let tool = BrowserTool::new(MobileBrowserExecutor::new(Arc::new(bridge), Some(3000), None), t.path());
        let ctx = ToolCtx::new(t.path(), reev_agent_tools::perm::Permissions::new(reev_agent_tools::perm::Mode::Yolo, vec![]), Arc::new(reev_agent_tools::perm::DenyAsker));
        let out = tool.call(&ctx, json!({"command": {"method": "screenshot"}})).unwrap();
        let p = out.meta["image"]["path"].as_str().unwrap();
        assert!(std::path::Path::new(p).is_file() && !out.text.contains("iVBOR"));
        // the capture lands inside the session workspace, where the app's file explorer can read it
        assert_eq!(std::path::Path::new(p), t.path().join("screenshots").join(std::path::Path::new(p).file_name().unwrap()));
        // and the bytes ride in meta.images so the reply can show the picture
        assert_eq!(out.meta["images"][0]["base64"], "iVBORw0KGgo=");
        assert_eq!(out.meta["images"][0]["mimeType"], "image/png");
        // fields the Android host cannot honour are refused, not silently ignored
        for (k, v) in [
            ("ref", json!("e1")),
            ("fullPage", json!(true)),
            ("clip", json!({"x": 0, "y": 0, "width": 10, "height": 10})),
        ] {
            let mut cmd = json!({"method": "screenshot"});
            cmd[k] = v;
            let e = tool.call(&ctx, json!({"command": cmd})).unwrap_err();
            assert!(format!("{e}").contains(k), "{e}");
        }
        // unknown keys / unknown methods are rejected before anything is sent
        assert!(matches!(tool.call(&ctx, json!({"command": {"method": "navigate", "url": "https://x.y", "bogus": 1}})), Err(ToolError::InvalidInput(_))));
        assert!(matches!(tool.call(&ctx, json!({"command": {"method": "nope"}})), Err(ToolError::InvalidInput(_))));
        assert!(matches!(tool.call(&ctx, json!({})), Err(ToolError::InvalidInput(_))));
    }

    #[test]
    fn ref_actions_reach_the_host_unchanged() {
        let t = tempfile::tempdir().unwrap();
        let bridge = CallbackBridge::new();
        let b2 = bridge.clone();
        let seen: Arc<std::sync::Mutex<Vec<Value>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        bridge.set_request_sink(Some(Arc::new(move |line: &str| {
            let v: Value = serde_json::from_str(line.trim().strip_prefix("REEV_BROWSER_REQ ").unwrap()).unwrap();
            seen2.lock().unwrap().push(v["command"].clone());
            let res = json!({"id": v["id"], "result": {"ok": true, "elapsedMs": 1}});
            let b3 = b2.clone();
            std::thread::spawn(move || b3.deliver_response(&format!("REEV_BROWSER_RES {res}")));
        })));
        let tool = BrowserTool::new(MobileBrowserExecutor::new(Arc::new(bridge), Some(3000), None), t.path());
        let ctx = ToolCtx::new(t.path(), reev_agent_tools::perm::Permissions::new(reev_agent_tools::perm::Mode::Yolo, vec![]), Arc::new(reev_agent_tools::perm::DenyAsker));
        // Every ref action goes to the host exactly as the model sent it: the host resolves the ref
        // against the last snapshot, so nothing here may rewrite, drop or add a field.
        let cmds = [
            json!({"method": "click", "ref": "e1"}),
            json!({"method": "click", "ref": "e1", "button": "right", "doubleClick": true, "modifiers": ["Shift"]}),
            json!({"method": "fill", "ref": "e1", "value": "v"}),
            json!({"method": "type", "ref": "e1", "text": "hi"}),
            json!({"method": "hover", "ref": "e1"}),
            json!({"method": "select", "ref": "e1", "values": ["a"]}),
            json!({"method": "check", "ref": "e1", "checked": true}),
        ];
        for c in &cmds {
            tool.call(&ctx, json!({"command": c})).unwrap();
        }
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), cmds.len());
        for (got, want) in seen.iter().zip(cmds.iter()) {
            assert_eq!(got, want, "the tool forwards the command verbatim");
        }
    }

    /// A browsing-heavy session writes one PNG per screenshot step and nothing else reclaims them.
    /// The tool keeps the newest KEEP_SCREENSHOTS and deletes only files it named itself.
    #[test]
    fn screenshots_are_pruned_to_the_newest_kept() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("screenshots");
        std::fs::create_dir_all(&dir).unwrap();
        // files this tool never wrote must survive the prune
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();
        std::fs::write(dir.join("diagram.png"), "mine").unwrap();
        let mut written: Vec<std::path::PathBuf> = Vec::new();
        for i in 0..(KEEP_SCREENSHOTS + 5) {
            let p = dir.join(format!("shot-{i:04}.png"));
            std::fs::write(&p, "png").unwrap();
            written.push(p);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        BrowserTool::prune_screenshots(&dir);
        let left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("shot-"))
            .collect();
        assert_eq!(left.len(), KEEP_SCREENSHOTS, "kept exactly the cap: {left:?}");
        // the newest survive, the oldest are the ones that went
        for p in written.iter().skip(5) {
            assert!(p.is_file(), "newest shot dropped: {}", p.display());
        }
        assert!(!written[0].is_file(), "oldest shot must be the first to go");
        assert!(dir.join("notes.txt").is_file() && dir.join("diagram.png").is_file(), "user files are untouched");
    }

    /// End to end through the real save path: 25 captures leave the cap, not 25 files.
    #[test]
    fn saving_many_captures_keeps_the_directory_bounded() {
        let t = tempfile::tempdir().unwrap();
        let cache = t.path().join("cache");
        let tool = BrowserTool::new(MobileBrowserExecutor::new(Arc::new(CallbackBridge::new()), Some(3000), None), &cache);
        let cwd = t.path().join("ws");
        std::fs::create_dir_all(&cwd).unwrap();
        for _ in 0..(KEEP_SCREENSHOTS + 5) {
            let mut result = json!({"image": {"base64": "iVBORw0KGgo=", "mimeType": "image/png"}});
            assert!(tool.save_image(&cwd, &mut result).is_some(), "save must succeed");
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let n = std::fs::read_dir(cwd.join("screenshots")).unwrap().flatten().count();
        assert_eq!(n, KEEP_SCREENSHOTS, "the workspace screenshot dir must stay bounded");
    }
}
