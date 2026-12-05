//! Project instructions: the budgeted block in the system prompt (frozen per session) and lazily injected nested files.
use super::*;

/// Tools whose path argument means "the agent is now working in this directory".
fn touched_path(call: &ToolCall) -> Option<String> {
    let n = call.name.to_ascii_lowercase();
    if !matches!(n.as_str(), "read" | "edit" | "write" | "multiedit" | "notebookedit" | "glob") {
        return None;
    }
    for k in ["file_path", "path", "notebook_path"] {
        if let Some(p) = call.input.get(k).and_then(Value::as_str).filter(|p| !p.is_empty()) {
            return Some(p.to_string());
        }
    }
    // Glob without a path: the literal directory prefix of the pattern
    let pat = call.input.get("pattern").and_then(Value::as_str)?;
    let cut = pat.find(|c| matches!(c, '*' | '?' | '[' | '{')).unwrap_or(pat.len());
    let pre = &pat[..cut];
    let dir = match pre.rfind('/') {
        Some(i) => &pre[..i],
        None => return None,
    };
    (!dir.is_empty()).then(|| dir.to_string())
}

impl Engine {
    /// The session's system prompt: the configured prompt plus the project instructions block, frozen at first use.
    pub(crate) fn system_for(&self, s: &Arc<Session>) -> Option<String> {
        let base = self.system_base(s);
        let base = self.with_twop_section(s, base);
        let base = match s.meta.lock().unwrap_or_else(|e| e.into_inner()).system_suffix.clone().filter(|x| !x.trim().is_empty()) {
            Some(sfx) => Some(match base {
                Some(b) => format!("{b}\n\n{sfx}"),
                None => sfx,
            }),
            None => base,
        };
        if !self.0.cfg.reply_language_rule {
            return base;
        }
        Some(match base {
            Some(b) => format!("{b}\n\n{}", crate::text::REPLY_LANGUAGE_RULE),
            None => crate::text::REPLY_LANGUAGE_RULE.to_string(),
        })
    }

    /// 2P mode: append the "Database Analysis Mode (2P)" section after the base prompt and project instructions, only
    /// for a twop session that is not a workflow actor and has no session-level system override (the reference builds
    /// the section inside the default-system-prompt path, so a custom prompt skips it). Any other mode: unchanged.
    fn with_twop_section(&self, s: &Arc<Session>, base: Option<String>) -> Option<String> {
        let Some(src) = self.0.cfg.twop_context.clone() else { return base };
        let (twop, actor, overridden) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.mode == Mode::Twop, m.kind() == SessionKind::WorkflowActor, m.system_override.as_deref().is_some_and(|x| !x.trim().is_empty()))
        };
        if !twop || actor || overridden {
            return base;
        }
        let Some(section) = src().and_then(|c| crate::twop::build_section(&c)) else { return base };
        Some(match base {
            Some(b) if !b.is_empty() => format!("{b}\n\n{section}"),
            _ => section,
        })
    }

    fn system_base(&self, s: &Arc<Session>) -> Option<String> {
        // A session-level override replaces the CONFIGURED base prompt only: the project instructions block
        // still appends below, and the suffix still follows in `system_for`, so the order is
        // override -> project instructions -> suffix -> reply-language rule.
        let base_prompt = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            m.system_override.clone().filter(|x| !x.trim().is_empty()).or_else(|| self.0.cfg.system_prompt.clone())
        };
        let Some(f) = self.0.cfg.project_instructions.clone() else { return base_prompt };
        let have = s.instr_block.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let block = match have {
            Some(b) => b,
            None => {
                let cwd = s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd.clone();
                let b = f(&cwd); // never under a lock
                *s.instr_block.lock().unwrap_or_else(|e| e.into_inner()) = Some(b.clone());
                b
            }
        };
        if block.trim().is_empty() {
            return base_prompt;
        }
        Some(match &base_prompt {
            Some(p) => format!("{p}\n\n{block}"),
            None => block,
        })
    }

    /// After a successful path tool: queue any not-yet-loaded nested instruction files as a reminder.
    pub(crate) fn queue_nested_instructions(&self, s: &Arc<Session>, call: &ToolCall) {
        let Some(f) = self.0.cfg.nested_instructions.clone() else { return };
        let Some(path) = touched_path(call) else { return };
        let (cwd, loaded) = (s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd.clone(), s.loaded_instr.lock().unwrap_or_else(|e| e.into_inner()).clone());
        let found = f(&cwd, &path, &loaded);
        if found.is_empty() {
            return;
        }
        let mut text = String::new();
        {
            let mut l = s.loaded_instr.lock().unwrap_or_else(|e| e.into_inner());
            for (p, c) in &found {
                if l.insert(p.clone()) {
                    text.push_str(&format!("Instructions from {p}:\n{c}\n\n"));
                }
            }
        }
        if !text.is_empty() {
            s.pending_reminders.lock().unwrap_or_else(|e| e.into_inner()).push(text);
        }
    }

    /// Once per session: tell the model which agent types the Agent tool can launch. The tool's own
    /// description points at a `<system-reminder>` listing; without this the pointer names nothing.
    /// Frozen like the instruction block - emitted once and never recomputed or withdrawn (the profile
    /// set is fixed for the session; no deltas, no removals). A resumed session that already carries the
    /// block skips it: the transcript is the record, not the in-memory flag.
    pub(crate) fn announce_agent_listing(&self, s: &Arc<Session>, turn_id: &str) {
        let Some(f) = self.0.cfg.agent_listing.clone() else { return };
        if s.agent_listing_done.load(Ordering::SeqCst) {
            return;
        }
        if s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m.kind.as_deref() == Some("agentListing")) {
            s.agent_listing_done.store(true, Ordering::SeqCst);
            return;
        }
        let cwd = s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd.clone();
        let text = f(&cwd).unwrap_or_default();
        // one attempt per session either way: a failure must not re-scan the agent dirs every step
        s.agent_listing_done.store(true, Ordering::SeqCst);
        if text.trim().is_empty() {
            log::info!(target: "REEV", "REEV_AGENT_LISTING skipped reason=empty cwd={cwd}");
            return;
        }
        let mut m = Message::user(&format!("<system-reminder>\n{text}\n</system-reminder>"), Some(turn_id.to_string()));
        m.kind = Some("agentListing".into());
        self.append_message_hidden(s, m);
    }

    /// Step boundary (all tool results of the previous step are in): append queued reminders as ONE message.
    pub(crate) fn flush_reminders(&self, s: &Arc<Session>, turn_id: &str) {
        let r: Vec<String> = std::mem::take(&mut *s.pending_reminders.lock().unwrap_or_else(|e| e.into_inner()));
        if r.is_empty() {
            return;
        }
        let mut m = Message::user(&format!("<system-reminder>\n{}</system-reminder>", r.join("")), Some(turn_id.to_string()));
        m.kind = Some("instructionsNested".into());
        self.append_message_hidden(s, m);
    }
}
