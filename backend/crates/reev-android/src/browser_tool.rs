//! `Browser` tool: the agent's way into the Android WebView host. One tool, one strict `BrowserCommand` per call
//! (spec: browser-host-bridge), relayed through `MobileBrowserExecutor` over the in-process `CallbackBridge`.
//! Screenshots are written under `<cache>/browser-shots/` and the result carries the path, never base64.
use reev_agent_tools::browser::executor::{MobileBrowserExecutor, MobileBrowserRequestContext};
use reev_agent_tools::browser::validate;
use reev_agent_tools::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub struct BrowserTool {
    pub exec: Arc<MobileBrowserExecutor>,
    pub shots_dir: PathBuf,
}

impl BrowserTool {
    pub fn new(exec: Arc<MobileBrowserExecutor>, cache_dir: &std::path::Path) -> Self {
        Self { exec, shots_dir: cache_dir.join("browser-shots") }
    }

    fn save_image(&self, result: &mut Value) {
        let Some(img) = result.get("image").cloned() else { return };
        let (Some(b64), Some(_)) = (img["base64"].as_str(), img["mimeType"].as_str()) else { return };
        use base64::Engine as _;
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else { return };
        let _ = std::fs::create_dir_all(&self.shots_dir);
        let name = format!("shot-{}.png", reev_agent_tools::browser::uuid_v4());
        let path = self.shots_dir.join(name);
        if std::fs::write(&path, &bytes).is_ok() {
            result["image"] = json!({"path": path.to_string_lossy(), "mimeType": "image/png", "bytes": bytes.len()});
        } else {
            result["image"] = json!({"omitted": "could not save screenshot"});
        }
    }
}

impl Tool for BrowserTool {
    fn name(&self) -> &str {
        "Browser"
    }
    fn description(&self) -> String {
        "Control the in-app browser (Android WebView). Input: {\"command\": {\"method\": ...}}. Supported methods: newTab, navigate {url}, back, forward, reload, getState (tab url/title/history/viewport only, no page text), snapshot {maxElements?} (reads the page text; use this for questions about page content), screenshot (saved to a PNG file, the path is returned), click {x,y}, type {text}, press {key: Enter|Backspace|Escape|Tab|Arrow*}, scroll {scrollX,scrollY}, waitFor {selector|text|textGone, timeoutMs?}, browserViewportSet {width,height}, getConsoleLogs, close, closeSession. Element refs, evaluate and playwright locators are not supported. Only http/https to public hosts.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type": "object", "properties": {"command": {"type": "object", "description": "A BrowserCommand: an object with a `method` and that method's fields", "properties": {"method": {"type": "string"}}, "required": ["method"]}}, "required": ["command"]})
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
        self.save_image(&mut result);
        let text = serde_json::to_string(&result).unwrap_or_default();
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
        // unknown keys / unknown methods are rejected before anything is sent
        assert!(matches!(tool.call(&ctx, json!({"command": {"method": "navigate", "url": "https://x.y", "bogus": 1}})), Err(ToolError::InvalidInput(_))));
        assert!(matches!(tool.call(&ctx, json!({"command": {"method": "nope"}})), Err(ToolError::InvalidInput(_))));
        assert!(matches!(tool.call(&ctx, json!({})), Err(ToolError::InvalidInput(_))));
    }
}
