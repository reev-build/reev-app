//! `editUserQuery` (pv4 command contract): stop-then-wait-then-edit on a running turn, attachment and quote
//! intent metadata, per-execution model selection with fallback, highspeed-card validity.
use super::*;

pub const EDIT_QUEUE_FALLBACK_REASON: &str = "EDIT_QUEUE_FALLBACK_REASON";
const MAX_QUOTES: usize = 8;
const MAX_QUOTE_TEXT: usize = 8000;
const MAX_QUOTES_TOTAL: usize = 16000;
const INLINE_MAX: u64 = 64 * 1024;

/// Per-execution model constraints. Credentials live here (memory only) and never reach session config.
#[derive(Debug)]
pub struct ExecCfg {
    pub selection: Value,
    pub auth: Option<Value>,
    pub fb_provider: Option<String>,
    pub rules: Vec<(String, Option<String>)>,
    pub target: Option<Value>,
    pub memory_skip: bool,
    pub subagents: Option<Value>,
    /// `{executionId, ticketId, providerErrorCode}`, echoed on the turn's end event
    pub off_peak: Option<Value>,
    pub fell_back: AtomicBool,
}

/// The rules a per-execution selection has to meet, in one place because two paths carry it now:
/// `editUserQuery` and `session/send`. The reference states the same rules on the send payload
/// (zcode-protocol `zcodeSessionSendParamsSchema`, "modelExecution requires modelSelection").
pub fn check_model_selection_and_execution(selection: Option<&Value>, execution: Option<&Value>) -> Result<(), RpcError> {
    let bad = |m: &str| Err(RpcError::invalid(m));
    if execution.is_some() && selection.is_none() {
        return bad("modelExecution requires modelSelection");
    }
    if let Some(s) = selection {
        if !(s["providerId"].as_str().map_or(false, |x| !x.is_empty()) && s["modelId"].as_str().map_or(false, |x| !x.is_empty())) {
            return bad("modelSelection needs providerId and modelId");
        }
    }
    if let Some(x) = execution {
        if x["selectionScope"] != "execution" {
            return bad("modelExecution.selectionScope must be execution");
        }
        if let Some(a) = x.get("requestAuth").and_then(|a| a.get("accountScope")).and_then(Value::as_str) {
            if a.len() != 64 || !a.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                return bad("requestAuth.accountScope must be 64 hex chars");
            }
        }
        if let Some(f) = x.get("selectionFallback") {
            if !f["rules"].as_array().map_or(false, |r| !r.is_empty()) || f["providerId"].as_str().map_or(true, str::is_empty) {
                return bad("selectionFallback needs providerId and rules");
            }
        }
    }
    Ok(())
}

impl ExecCfg {
    /// Child sessions use the submitted (execution) model only when `subagents.foregroundModel == "submission"`.
    /// Subagents here always run in the foreground, so `background: deny|allow` has nothing to gate.
    pub fn subagents_inherit(&self) -> bool {
        self.subagents.as_ref().map_or(false, |s| s["foregroundModel"] == "submission")
    }

    /// Selection for the next model step (never persisted). `requestAuth` rides on the in-memory request only.
    pub fn effective(&self, session_sel: &Option<Value>) -> Option<Value> {
        let mut sel = if self.fell_back.load(Ordering::SeqCst) { self.target.clone().or_else(|| session_sel.clone())? } else { self.selection.clone() };
        if !self.fell_back.load(Ordering::SeqCst) {
            if let (Some(a), Some(o)) = (&self.auth, sel.as_object_mut()) {
                o.insert("requestAuth".into(), a.clone());
            }
        }
        Some(sel)
    }

    /// First matching rule decides the reason. User cancel and context overflow never fall back.
    pub fn fallback_for(&self, e: &ModelError, session_sel: &Option<Value>) -> Option<(String, Value)> {
        if self.fell_back.load(Ordering::SeqCst) || e.kind == "context_overflow" || e.kind.contains("cancel") || e.kind.contains("abort") {
            return None;
        }
        if self.fb_provider.as_deref()? != self.selection["providerId"].as_str().unwrap_or("") {
            return None;
        }
        let (reason, _) = self.rules.iter().find(|(_, code)| code.as_ref().map_or(true, |c| *c == e.kind || e.message.contains(c.as_str())))?;
        let target = self.target.clone().or_else(|| session_sel.clone())?;
        Some((reason.clone(), target))
    }
}

#[derive(Default, Debug)]
pub struct EditArgs {
    pub new_text: Option<String>,
    pub quotes: Option<Value>,
    pub attachments: Option<Value>,
    pub selection: Option<Value>,
    pub execution: Option<Value>,
    pub highspeed: Option<Value>,
    pub rewind_files: bool,
}

impl EditArgs {
    pub fn from_params(p: &Value) -> Result<Self, RpcError> {
        let g = |k: &str| p.get(k).filter(|v| !v.is_null()).cloned();
        let a = EditArgs {
            new_text: p.get("newText").or_else(|| p.get("text")).and_then(Value::as_str).map(String::from),
            quotes: g("conversationQuotes"),
            attachments: g("attachments"),
            selection: g("modelSelection"),
            execution: g("modelExecution"),
            highspeed: g("highspeedMeta"),
            rewind_files: p.get("workspaceMode").and_then(Value::as_str) == Some("rewind"),
        };
        if let Some(m) = p.get("workspaceMode").and_then(Value::as_str) {
            if m != "preserve" && m != "rewind" {
                return Err(RpcError::invalid("workspaceMode must be preserve or rewind"));
            }
        }
        a.validate()?;
        Ok(a)
    }

    fn validate(&self) -> Result<(), RpcError> {
        check_model_selection_and_execution(self.selection.as_ref(), self.execution.as_ref())?;
        let bad = |m: &str| Err(RpcError::invalid(m));
        if let Some(q) = &self.quotes {
            let Some(a) = q.as_array() else { return bad("conversationQuotes must be an array") };
            let mut total = 0;
            if a.len() > MAX_QUOTES {
                return bad("too many conversationQuotes");
            }
            for x in a {
                let t = x["text"].as_str().ok_or_else(|| RpcError::invalid("quote text required"))?;
                if t.chars().count() > MAX_QUOTE_TEXT {
                    return bad("quote text too long");
                }
                total += t.chars().count();
            }
            if total > MAX_QUOTES_TOTAL {
                return bad("conversationQuotes too long");
            }
        }
        if let Some(a) = &self.attachments {
            let Some(a) = a.as_array() else { return bad("attachments must be an array") };
            for x in a {
                if x.get("ref").and_then(Value::as_str).is_none() || x.get("fileName").and_then(Value::as_str).is_none() || x.get("mime").and_then(Value::as_str).is_none() || x.get("bytes").and_then(Value::as_u64).is_none() {
                    return bad("attachment needs ref, fileName, mime, bytes");
                }
                // strict: attachments carry references, never inline content
                if x.get("content").is_some() || x.get("data").is_some() {
                    return bad("attachments must not carry inline content");
                }
            }
        }
        Ok(())
    }
}

pub fn is_uri(r: &str) -> bool {
    r.starts_with("data:") || r.split_once("://").map_or(false, |(s, _)| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.'))
}

fn kind_of(mime: &str) -> &'static str {
    if mime.starts_with("video/") { "video" } else if mime.starts_with("image/") { "image" } else if mime == "application/pdf" { "pdf" } else { "file" }
}

fn b64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut n) = (vec![], 0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=' && !c.is_ascii_whitespace()) {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => return None } as u32;
        acc = (acc << 6) | v;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
            acc &= (1 << n) - 1;
        }
    }
    Some(out)
}

fn decode_data_url(u: &str) -> Option<String> {
    let rest = u.strip_prefix("data:")?;
    let (head, body) = rest.split_once(',')?;
    let bytes = if head.ends_with(";base64") { b64(body)? } else { body.as_bytes().to_vec() };
    String::from_utf8(bytes).ok()
}

/// Attachment refs -> model-input attachments (cmd/attachment-refs.ts). `read` resolves an artifact ref to a data URL.
pub fn map_attachments(refs: &[Value], read: Option<&dyn Fn(&str) -> Option<String>>) -> Vec<Value> {
    refs.iter()
        .map(|a| {
            let (r, name, mime, bytes) = (a["ref"].as_str().unwrap_or(""), a["fileName"].as_str().unwrap_or(""), a["mime"].as_str().unwrap_or(""), a["bytes"].as_u64().unwrap_or(0));
            let ty = kind_of(mime);
            let sk = a.get("sourceKind").and_then(Value::as_str);
            if !is_uri(r) {
                return json!({"path": r, "type": ty, "filename": name, "mimeType": mime, "sizeBytes": bytes});
            }
            if matches!(sk, Some("topic-history") | Some("clipboard-text")) {
                return json!({"content": r, "type": "file"});
            }
            if ty != "file" {
                return json!({"content": r, "path": name, "type": ty});
            }
            let meta = json!({"path": name, "type": "file", "filename": name, "mimeType": mime, "sizeBytes": bytes});
            if bytes > INLINE_MAX {
                return meta;
            }
            match read.and_then(|f| f(r)).and_then(|u| decode_data_url(&u)) {
                Some(t) => json!({"content": t, "path": name, "type": "file"}),
                None => meta, // stale ref: metadata only, never a failure
            }
        })
        .collect()
}

/// Extra text parts that show the mapped attachments to the model.
pub fn attachment_parts(mapped: &[Value]) -> Vec<Part> {
    mapped
        .iter()
        .map(|m| {
            let ty = m["type"].as_str().unwrap_or("file");
            let path = m["path"].as_str().or_else(|| m["filename"].as_str()).unwrap_or("");
            let text = match (m["content"].as_str(), ty) {
                (Some(c), "file") if !is_uri(c) => format!("[Attachment: {path}]\n{c}"),
                (Some(c), _) => format!("[Attachment ({ty}): {path} ref={c}]"),
                (None, _) => format!("[Attachment ({ty}): {path}]"),
            };
            Part::Text { text }
        })
        .collect()
}

impl Engine {
    fn highspeed_valid(&self, id: &str, a: &EditArgs, target_kind_ok: bool) -> Option<Value> {
        let h = a.highspeed.as_ref()?;
        let sel = a.selection.as_ref()?;
        a.execution.as_ref()?;
        if !target_kind_ok || h["taskId"].as_str() != Some(id) || h["expiresAt"].as_u64().map_or(true, |e| e <= now_ms()) || h["schemaVersion"] != 1 {
            return None;
        }
        let p = sel["providerId"].as_str()?;
        (p == "account:zai-highspeed-card" || p == "account:bigmodel-highspeed-card").then(|| h.clone())
    }

    pub(crate) fn exec_from(&self, x: &Value, sel: &Value) -> ExecCfg {
        let fb = x.get("selectionFallback");
        ExecCfg {
            selection: sel.clone(),
            auth: x.get("requestAuth").cloned(),
            fb_provider: fb.and_then(|f| f["providerId"].as_str()).map(String::from),
            rules: fb.and_then(|f| f["rules"].as_array()).map(|r| r.iter().map(|r| (r["reason"].as_str().unwrap_or("").to_string(), r["providerErrorCode"].as_str().map(String::from))).collect()).unwrap_or_default(),
            target: fb.and_then(|f| f.get("target")).filter(|t| t.is_object()).cloned(),
            memory_skip: x["memoryExtraction"] == "skip",
            subagents: x.get("subagents").cloned(),
            off_peak: x.get("offPeak").cloned(),
            fell_back: AtomicBool::new(false),
        }
    }

    /// Full `editUserQuery`. `None` target = the last user message.
    pub fn edit_user_query_ex(&self, id: &str, target: Option<&str>, a: EditArgs) -> Result<Value, RpcError> {
        a.validate()?;
        let s = self.get(id)?;
        // a target that already left the resident window brings the spilled rows back first
        if let Some(t) = target {
            if self.spilled(&s) > 0 && !s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m.id == t) {
                self.unspill(&s);
            }
        }
        let (idx, own_text, from_id, prior) = {
            let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            let idx = Self::user_index(&msgs, target)?;
            let own = msgs[idx].parts.iter().find_map(|p| if let Part::Text { text } = p { Some(text.clone()) } else { None }).unwrap_or_default();
            let prior = s.meta.lock().unwrap_or_else(|e| e.into_inner()).intents.get(&msgs[idx].id).cloned().unwrap_or(Value::Null);
            (idx, own, msgs[idx].id.clone(), prior)
        };
        let text = a.new_text.clone().unwrap_or(own_text);
        let atts = a.attachments.clone().or_else(|| prior.get("attachments").cloned()).unwrap_or(json!([]));
        let quotes = a.quotes.clone().or_else(|| prior.get("conversationQuotes").cloned()).unwrap_or(json!([]));
        let empty = |v: &Value| v.as_array().map_or(true, |x| x.is_empty());
        if text.trim().is_empty() && empty(&atts) && empty(&quotes) {
            return Err(RpcError::invalid("input must not be empty"));
        }
        let hs = self.highspeed_valid(id, &a, prior.get("kind").and_then(Value::as_str).map_or(true, |k| k == "sendText"));
        let hs_provider_sel = a.selection.as_ref().map_or(false, |x| x["providerId"].as_str().map_or(false, |p| p.contains("highspeed-card")));
        // selection precedence: non-highspeed selection overrides; a highspeed one needs a valid card
        let (session_sel, exec): (Option<Value>, Option<ExecCfg>) = match (&a.selection, &a.execution) {
            (Some(sel), Some(x)) if hs.is_some() || !hs_provider_sel => (None, Some(self.exec_from(x, sel))),
            (Some(sel), None) if !hs_provider_sel => (Some(sel.clone()), None),
            _ => (None, None),
        };
        // a model that cannot run fails before anything is rewound
        if let Some(sel) = session_sel.as_ref().or(exec.as_ref().map(|e| &e.selection)) {
            if sel["modelId"].as_str().map_or(true, str::is_empty) {
                return Err(RpcError::invalid("model unavailable"));
            }
        }

        // running turn: stop foreground work, pause the active goal, abort, wait for idle, then edit
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            if s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.as_ref().map_or(false, |g| g["status"] == "active") {
                let _ = self.pause_goal(id);
            }
            self.stop(id, true)?;
            if !self.wait_idle(id, Duration::from_secs(30)) {
                return Ok(json!({"disposition": "blocked", "sessionId": id, "reasonCode": "stopTimeout"}));
            }
        }
        // finishing work may have appended rows (and spilled) while we waited: pin the target again by id
        if self.spilled(&s) > 0 && !s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m.id == from_id) {
            self.unspill(&s);
        }
        if a.rewind_files {
            let turn = s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|m| m.id == from_id).and_then(|m| m.turn_id.clone());
            if let Some(t) = turn {
                let v = self.apply_file_rewind(id, Some(&t), false)?;
                let none = v["preview"]["safeFiles"].as_array().map_or(false, |x| x.is_empty()) && v["preview"]["unsafeFiles"].as_array().map_or(false, |x| x.is_empty()) && v["preview"]["canApply"] != false;
                if v["applied"] != true && !none {
                    return Ok(json!({"disposition": "blocked", "sessionId": id, "reasonCode": "workspaceRewindUnsafe", "preview": v["preview"], "response": v["response"]}));
                }
            }
        }
        if let Some(sel) = session_sel {
            self.set_config_ex(id, sel["modelId"].as_str().map(String::from), Some(sel), None, None)?;
        }
        if let Some(sel) = exec.as_ref().map(|e| &e.selection) {
            // fallback target defaults to the session's own selection, captured before the turn runs
            let _ = sel;
        }
        {
            let mut msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            // the user may have sent something while we waited: re-find the target by id
            let idx = msgs.iter().position(|m| m.id == from_id).unwrap_or(idx);
            let gone: HashSet<String> = msgs[idx..].iter().map(|x| x.id.clone()).collect();
            msgs.truncate(idx);
            s.view_dirty();
            self.0.cfg.store.replace_messages_from(id, self.spilled(&s), &msgs).map_err(io_err)?;
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            m.message_count = msgs.len() + self.spilled(&s);
            m.intents.retain(|k, _| !gone.contains(k));
        }
        s.pending_perms.lock().unwrap_or_else(|e| e.into_inner()).clear();
        if let Some(c) = &self.0.cfg.compactor {
            c.reset();
        }
        self.emit(&s, "conversation.rewound", json!({"fromMessageId": from_id}));
        self.persist_meta(&s);
        let mut intent = json!({"kind": "sendText", "attachments": atts, "conversationQuotes": quotes});
        if let Some(h) = hs {
            intent["highspeed"] = h;
        }
        let exec = exec.map(Arc::new);
        let sent = self.send_item(id, &text, Some(intent), exec)?;
        let queued = sent["queued"] == true;
        let mut out = json!({"disposition": "rewind", "sessionId": id, "fromMessageId": from_id});
        if queued {
            out["delivery"] = json!("queue");
            out["fallbackReasonCode"] = json!(EDIT_QUEUE_FALLBACK_REASON);
            out["queueItemId"] = sent["queueItemId"].clone();
        } else {
            out["turnId"] = sent["turnId"].clone();
        }
        Ok(out)
    }
}
