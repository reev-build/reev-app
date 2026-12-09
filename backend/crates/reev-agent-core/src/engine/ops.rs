//! Session operations beyond send/stop: rename, held/queued messages, follow-up mode, retry / edit of a
//! user turn, goals, assistant feedback, shared-context discard. Semantics follow the reference's v4
//! command handlers (queue.ts, goal-compact.ts, retry/edit rewind) on top of this engine's queue.
use super::*;

const GOAL_MAX_ITERATIONS: u32 = 25;
const GOAL_DONE_MARKER: &str = "GOAL_COMPLETE";

fn not_found(what: &str, id: &str) -> RpcError {
    RpcError::new(RpcError::NOT_FOUND, format!("{what} not found: {id}"))
}

impl Engine {
    pub(crate) fn emit_queue(&self, s: &Arc<Session>) {
        let items: Vec<Value> = s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.iter().map(queue_item_json).collect();
        // autoDrain is part of the queue as a client reads it - the paused banner with its Resume action is shown
        // exactly when it is false - so the event carries it instead of leaving the client to infer it from a
        // command ack it may never have seen. One field, one source: queueList, this event and the seed all report
        // `!meta.auto_drain_off`. Both locks are released before emit: the sink re-enters the host's own locks.
        let auto = !s.meta.lock().unwrap_or_else(|e| e.into_inner()).auto_drain_off;
        self.emit(s, "queue.updated", json!({"length": items.len(), "items": items, "autoDrain": auto}));
    }

    pub fn queue_list(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let (items, running) = {
            let q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            (q.items.iter().map(queue_item_json).collect::<Vec<_>>(), q.running)
        };
        let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
        Ok(json!({"items": items, "running": running, "followupMode": if m.followup_mode == "queue" { "queue" } else { "guide" }, "autoDrain": !m.auto_drain_off}))
    }

    // ---------- rename ----------

    pub fn rename_session(&self, id: &str, title: &str) -> Result<Value, RpcError> {
        let t = title.trim();
        if t.is_empty() {
            return Err(RpcError::invalid("title must not be empty"));
        }
        let s = self.get(id)?;
        let prev = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            let prev = std::mem::replace(&mut m.title, t.to_string());
            m.title_is_auto = false;
            m.updated_at = now_ms();
            prev
        };
        self.persist_meta(&s);
        self.emit(&s, "title.updated", json!({"previousTitle": prev, "source": "custom", "title": t}));
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Ok(json!({"sessionId": id, "title": t, "session": crate::rpc::info(&meta, *s.status.lock().unwrap_or_else(|e| e.into_inner()))}))
    }

    /// Sidebar pin / archive flag (`pinned` | `archived`), persisted with the meta.
    pub fn set_session_flag(&self, id: &str, flag: &str, value: bool) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            match flag {
                "pinned" => m.pinned = value,
                _ => m.archived = value,
            }
        }
        self.persist_meta(&s);
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Ok(json!({"sessionId": id, flag: value, "session": crate::rpc::info(&meta, *s.status.lock().unwrap_or_else(|e| e.into_inner()))}))
    }

    // ---------- queued messages ----------

    pub fn set_followup_mode(&self, id: &str, mode: &str) -> Result<Value, RpcError> {
        if mode != "queue" && mode != "guide" {
            return Err(RpcError::invalid("mode must be queue or guide"));
        }
        let s = self.get(id)?;
        s.meta.lock().unwrap_or_else(|e| e.into_inner()).followup_mode = mode.to_string();
        self.persist_meta(&s);
        Ok(json!({"mode": mode}))
    }

    pub fn set_auto_drain(&self, id: &str, auto: bool) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        s.meta.lock().unwrap_or_else(|e| e.into_inner()).auto_drain_off = !auto;
        self.persist_meta(&s);
        // A toggle changes no item and no length, so this event carries the queue exactly as it stands: a consumer
        // must not read every queue.updated as a drain (the bridge says a shrinking queue is not a dropped guide;
        // this is the same rule from the other side). emit_queue persists nothing, so persisting and then emitting
        // cannot re-enter this function.
        self.emit_queue(&s);
        if auto {
            self.start_held(&s);
        }
        Ok(json!({"autoDrain": auto}))
    }

    /// Idle session with held items: start the head item as a new turn.
    fn start_held(&self, s: &Arc<Session>) {
        let start = {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            if !q.running && !q.items.is_empty() && *s.status.lock().unwrap_or_else(|e| e.into_inner()) != Status::Closed {
                q.running = true;
                true
            } else {
                false
            }
        };
        if start {
            let _ = self.spawn_turn(s);
        }
    }

    pub fn edit_queue_item(&self, id: &str, item: &str, new_text: &str) -> Result<Value, RpcError> {
        if new_text.trim().is_empty() {
            return Err(RpcError::invalid("empty input"));
        }
        let s = self.get(id)?;
        {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            let it = q.items.iter_mut().find(|i| i.id == item).ok_or_else(|| not_found("Queue item", item))?;
            it.text = new_text.to_string();
        }
        self.emit_queue(&s);
        Ok(json!({"queueItemId": item}))
    }

    /// `before = None` moves the item to the end.
    pub fn reorder_queue_item(&self, id: &str, item: &str, before: Option<&str>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            let from = q.items.iter().position(|i| i.id == item).ok_or_else(|| not_found("Queue item", item))?;
            if let Some(b) = before {
                if b != item && !q.items.iter().any(|i| i.id == b) {
                    return Err(not_found("Queue item", b));
                }
            }
            let it = q.items.remove(from).unwrap();
            match before.and_then(|b| q.items.iter().position(|i| i.id == b)) {
                Some(to) => q.items.insert(to, it),
                None => q.items.push_back(it),
            }
        }
        self.emit_queue(&s);
        Ok(json!({"queueItemId": item}))
    }

    pub fn delete_queue_item(&self, id: &str, item: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            let from = q.items.iter().position(|i| i.id == item).ok_or_else(|| not_found("Queue item", item))?;
            q.items.remove(from);
        }
        self.emit_queue(&s);
        Ok(json!({"queueItemId": item}))
    }

    /// Promote a queued item: idle -> start it now; running + guide -> it leads the next injection;
    /// running + queue mode -> interrupt the turn and run it next.
    pub fn send_queued_now(&self, id: &str, item: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let guide = guide_now(&s);
        let running = {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            if !q.promote(item) {
                return Err(not_found("Queue item", item));
            }
            if q.running && !guide {
                q.chain = true;
            }
            if !q.running {
                q.running = true;
                drop(q);
                self.emit_queue(&s);
                let tid = self.spawn_turn(&s)?;
                return Ok(json!({"queueItemId": item, "delivery": "startNow", "turnId": tid}));
            }
            true
        };
        if running && !guide {
            s.cancel.lock().unwrap_or_else(|e| e.into_inner()).store(true, Ordering::SeqCst);
        }
        self.emit_queue(&s);
        Ok(json!({"queueItemId": item, "delivery": if guide { "guide" } else { "queue" }}))
    }

    // ---------- continue a cut-off answer ----------

    /// `session/continue`: run the turn again from the conversation exactly as it stands, keeping the
    /// partial assistant message the cut-off turn already appended.
    ///
    /// This is what the `max_tokens` banner's action calls, and it is neither a rewind nor a resend: the
    /// text the user already saw is in the history, stays there, and is what the model is asked to go on
    /// from. Nothing in the engine starts one of these by itself - not an event, a notice, a hook or the
    /// queue - so a continued turn that is cut off again ends with the button again instead of continuing
    /// on its own.
    ///
    /// A continue that produces nothing (the request fails before any text) leaves the history untouched:
    /// the turn appends a message only when the model actually streamed one, so the partial answer cannot
    /// be lost in exchange for the offer of more.
    pub fn continue_turn(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if *s.status.lock().unwrap_or_else(|e| e.into_inner()) == Status::Closed {
            return Err(RpcError::new(RpcError::BUSY, "session is closed"));
        }
        // Nothing to continue unless the conversation ends on an answer: a continue after a question would
        // be a silent resend of that question, which is the one thing this must never become.
        let ends_on_answer = {
            let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            msgs.last().map_or(false, |m| m.role == Role::Assistant && !m.text().trim().is_empty())
        };
        if !ends_on_answer {
            return Err(RpcError::invalid("nothing to continue"));
        }
        let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.running {
            // The turn in flight has not been cut off yet, so a continue queued behind it would run against
            // whatever it leaves. Refuse; the banner is still there when it ends.
            return Err(RpcError::new(RpcError::BUSY, "a turn is already running"));
        }
        q.running = true;
        let admission_seq = q.admit();
        q.items.push_back(QItem { id: new_id("q"), text: String::new(), forced: false, intent: None, exec: None, delivery: None, requested: None, admission_seq, command: None, continue_turn: true });
        drop(q);
        s.continue_next.store(true, Ordering::SeqCst);
        let turn_id = self.spawn_turn(&s)?;
        Ok(json!({"sessionId": id, "turnId": turn_id, "continued": true}))
    }

    // ---------- retry / edit a user turn ----------

    /// Index of the user message a row target refers to (a user message, or an assistant message whose
    /// turn started at the previous user message). `None` target = the last user message.
    pub(super) fn user_index(msgs: &[Message], target: Option<&str>) -> Result<usize, RpcError> {
        let real_user = |m: &Message| m.role == Role::User && m.kind.is_none();
        match target {
            None => msgs.iter().rposition(real_user).ok_or_else(|| RpcError::invalid("no user message to retry")),
            Some(t) => {
                let i = msgs.iter().position(|m| m.id == t).ok_or_else(|| not_found("Message", t))?;
                if real_user(&msgs[i]) {
                    Ok(i)
                } else {
                    msgs[..i].iter().rposition(real_user).ok_or_else(|| RpcError::invalid("message has no user turn"))
                }
            }
        }
    }

    /// `retryTurn`: drop the turn that started at `target` and run its user text again.
    pub fn retry_turn(&self, id: &str, target: Option<&str>) -> Result<Value, RpcError> {
        self.edit_user_query_ex(id, target, EditArgs::default())
    }

    /// `editUserQuery`: rewind the conversation to just before the target user message (files are not
    /// touched) and send `new_text` (or the original text) as a new turn. A running turn blocks it.
    pub fn edit_user_query(&self, id: &str, target: Option<&str>, new_text: Option<&str>) -> Result<Value, RpcError> {
        self.edit_user_query_ex(id, target, EditArgs { new_text: new_text.map(String::from), ..Default::default() })
    }

    pub fn set_turn_observer(&self, o: Arc<dyn TurnObserver>) {
        *self.0.turn_observer.lock().unwrap_or_else(|e| e.into_inner()) = Some(o);
    }

    pub fn set_file_rewinder(&self, r: Arc<dyn FileRewinder>) {
        *self.0.rewinder.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
    }

    /// `applyFileRewind` / the `workspaceMode: rewind` step of `editUserQuery`: restore the files
    /// edited from `turn_id` on. A running turn is refused so edits cannot race the restore.
    pub fn apply_file_rewind(&self, id: &str, turn_id: Option<&str>, dry_run: bool) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let turn = turn_id.ok_or_else(|| RpcError::invalid("turnId required"))?;
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "Cannot rewind files while a prompt is running"));
        }
        let r = self.0.rewinder.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(r) = r else {
            return Ok(json!({"applied": false, "preview": {"canApply": false, "ignoredFiles": [], "safeFiles": [], "unsafeFiles": []},
                "response": "File rewind was not applied because the file-system adapter is unavailable."}));
        };
        r.rewind(id, turn, dry_run).map_err(|e| RpcError::new(RpcError::INTERNAL, e))
    }

    /// `previewFileRewind`: what a rewind would do. Read-only by construction - it calls the
    /// rewinder's `preview`, which has no restore loop to reach - so no caller can apply by accident.
    pub fn preview_file_rewind(&self, id: &str, turn_id: Option<&str>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let turn = turn_id.ok_or_else(|| RpcError::invalid("turnId required"))?;
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "Cannot preview a file rewind while a prompt is running"));
        }
        let r = self.0.rewinder.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(r) = r else {
            return Ok(json!({"applied": false, "preview": {"canApply": false, "ignoredFiles": [], "safeFiles": [], "unsafeFiles": []},
                "response": "File rewind was not applied because the file-system adapter is unavailable."}));
        };
        r.preview(id, turn).map_err(|e| RpcError::new(RpcError::INTERNAL, e))
    }

    /// `setHighspeedMetrics`: attach the client-measured highspeed numbers to a user message.
    pub fn set_highspeed_metrics(&self, id: &str, message_id: Option<&str>, metrics: Value) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let mid = message_id.ok_or_else(|| RpcError::invalid("target required"))?;
        if !self.any_message(&s, |m| m.id == mid && m.role == Role::User) {
            return Err(not_found("User message", mid));
        }
        let num = |k: &str| metrics.get(k).and_then(Value::as_f64);
        let ok = num("regularTps").map_or(false, |v| v > 0.0)
            && num("highspeedTps").map_or(false, |v| v > 0.0)
            && num("durationMs").map_or(false, |v| v >= 0.0)
            && num("savedDurationMs").map_or(false, |v| v >= 0.0)
            && metrics.get("outputTokens").and_then(Value::as_u64).is_some();
        if !ok {
            return Err(RpcError::invalid("invalid highspeed metrics"));
        }
        for k in ["modelDurationMs", "toolDurationMs", "otherDurationMs"] {
            if metrics.get(k).map_or(false, |v| !v.as_f64().map_or(false, |n| n >= 0.0)) {
                return Err(RpcError::invalid("invalid highspeed metrics"));
            }
        }
        s.meta.lock().unwrap_or_else(|e| e.into_inner()).highspeed_metrics.insert(mid.to_string(), metrics);
        self.persist_meta(&s);
        Ok(json!({"messageId": mid}))
    }

    // ---------- feedback / shared context ----------

    pub fn set_assistant_feedback(&self, id: &str, message_id: &str, feedback: Option<&str>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if !self.any_message(&s, |m| m.id == message_id && m.role == Role::Assistant) {
            return Err(not_found("Assistant message", message_id));
        }
        match feedback {
            Some(f) if f == "like" || f == "dislike" => {
                s.meta.lock().unwrap_or_else(|e| e.into_inner()).feedback.insert(message_id.to_string(), f.to_string());
            }
            None => {
                s.meta.lock().unwrap_or_else(|e| e.into_inner()).feedback.remove(message_id);
            }
            Some(_) => return Err(RpcError::invalid("feedback must be like, dislike or null")),
        }
        self.persist_meta(&s);
        Ok(json!({"messageId": message_id, "feedback": feedback}))
    }

    /// Remove a shared-context attachment (messages tagged `sharedContext:<id>`) from the conversation.
    pub fn discard_shared_context(&self, id: &str, context_id: &str) -> Result<Value, RpcError> {
        let cid = context_id.trim();
        if cid.is_empty() {
            return Err(RpcError::invalid("contextId required"));
        }
        let s = self.get(id)?;
        let tag = format!("sharedContext:{cid}");
        self.unspill(&s);
        let removed = {
            let mut msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            let before = msgs.len();
            msgs.retain(|m| m.kind.as_deref() != Some(tag.as_str()));
            s.view_dirty();
            let removed = before - msgs.len();
            if removed > 0 {
                self.0.cfg.store.replace_messages(id, &msgs).map_err(io_err)?;
                s.meta.lock().unwrap_or_else(|e| e.into_inner()).message_count = msgs.len();
            }
            removed
        };
        {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if !m.discarded_contexts.iter().any(|c| c == cid) {
                m.discarded_contexts.push(cid.to_string());
            }
        }
        self.persist_meta(&s);
        Ok(json!({"contextId": cid, "removedMessages": removed}))
    }

    // ---------- goals ----------

    fn goal_prompt(objective: &str) -> String {
        format!("Goal: {objective}\n\nWork toward this goal. When it is fully achieved, reply with {GOAL_DONE_MARKER} on its own line followed by a short summary.")
    }

    /// Every `goal.updated` carries the whole goal, not just the status word: the client renders the
    /// objective, the status and the iteration from one object, and a patch that replaces `goal` with a
    /// lone status would blank the rest of the row.
    fn emit_goal(&self, s: &Arc<Session>, extra: Value) {
        let mut payload = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            match &m.goal { Some(g) => g.clone(), None => json!({}) }
        };
        if let Some(e) = extra.as_object() {
            for (k, v) in e { payload[k] = v.clone(); }
        }
        self.emit(s, "goal.updated", payload);
    }

    fn set_goal_status(&self, s: &Arc<Session>, status: &str) {
        let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(g) = m.goal.as_mut() {
            g["status"] = json!(status);
            g["updatedAt"] = json!(now_ms());
            g["activeRunStartedAtMs"] = Value::Null;
        }
    }

    /// Write the active goal record (replacing any existing one) without starting a turn.
    pub fn set_goal_record(&self, s: &Arc<Session>, id: &str, objective: &str) {
        let now = now_ms();
        {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            let created = m.goal.as_ref().and_then(|g| g["createdAt"].as_u64()).unwrap_or(now);
            m.goal = Some(json!({"sessionId": id, "targetId": new_id("goal"), "objective": objective, "summaryTitle": Value::Null, "status": "active", "iteration": 0,
                "tokenBudget": Value::Null, "tokensUsed": 0, "timeUsedSeconds": 0, "activeInputId": Value::Null, "activeRunStartedAtMs": now, "activeRunLastSeenAtMs": now,
                "createdAt": created, "updatedAt": now}));
            if let Some(g) = m.goal.as_mut() { g["iteration"] = json!(0); }
        }
        self.persist_meta(s);
        self.emit_goal(s, json!({"status": "active", "objective": objective}));
    }

    /// Record an active goal by session id without starting a turn (hosts that drive continuation themselves).
    pub fn set_goal(&self, id: &str, objective: &str) -> Result<(), RpcError> {
        let s = self.get(id)?;
        self.set_goal_record(&s, id, objective);
        Ok(())
    }

    /// Drop the goal; false when there was none.
    pub fn clear_goal(&self, id: &str) -> Result<bool, RpcError> {
        let s = self.get(id)?;
        let had = s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.take().is_some();
        if had {
            s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.retain(|i| !i.forced);
            self.persist_meta(&s);
            self.emit_goal(&s, json!({"status": "cleared"}));
        }
        Ok(had)
    }

    /// Start the goal-continuation turn (the prompt `resumeGoal` uses).
    pub fn continue_goal_turn(&self, id: &str, objective: &str) -> Result<Value, RpcError> {
        self.send(id, &format!("Continue working toward the goal: {objective}. When it is fully achieved, reply with {GOAL_DONE_MARKER} on its own line followed by a short summary."))
    }

    /// Mark the goal active again without checking the previous status; true when a goal exists.
    pub fn activate_goal(&self, id: &str) -> Result<Option<Value>, RpcError> {
        let s = self.get(id)?;
        if s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.is_none() {
            return Ok(None);
        }
        self.set_goal_status(&s, "active");
        if let Some(g) = s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.as_mut() { g["iteration"] = json!(0); }
        self.persist_meta(&s);
        self.emit_goal(&s, json!({"status": "active"}));
        let g = s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.clone();
        Ok(g)
    }

    pub fn turn_running(&self, id: &str) -> bool {
        self.get(id).map(|s| s.queue.lock().unwrap_or_else(|e| e.into_inner()).running).unwrap_or(false)
    }

    /// `sendGoalCommand`: set (or replace) the goal and start working on it. Plan mode and a running
    /// turn reject it, like the reference.
    pub fn send_goal(&self, id: &str, text: &str, display: Option<&str>) -> Result<Value, RpcError> {
        let objective = text.trim();
        if objective.is_empty() {
            return Err(RpcError::invalid("emptyObjective: goal objective must not be empty"));
        }
        let s = self.get(id)?;
        {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if m.mode == Mode::Plan || m.plan_enabled {
                return Err(RpcError::invalid("guard.planGoalMutuallyExclusive: goals cannot run in plan mode"));
            }
        }
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "activeTurn: a turn is running"));
        }
        self.set_goal_record(&s, id, objective);
        let shown = display.filter(|d| !d.trim().is_empty()).unwrap_or(objective);
        let _ = shown; // the model gets the full goal prompt; hosts show `displayText` themselves
        self.send(id, &Self::goal_prompt(objective))
    }

    pub fn pause_goal(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.is_none() {
            return Err(RpcError::invalid("no goal"));
        }
        self.set_goal_status(&s, "paused");
        // drop a pending continuation and stop the current goal turn
        s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.retain(|i| !i.forced);
        s.cancel.lock().unwrap_or_else(|e| e.into_inner()).store(true, Ordering::SeqCst);
        self.persist_meta(&s);
        self.emit_goal(&s, json!({"status": "paused"}));
        Ok(json!({"status": "paused"}))
    }

    pub fn resume_goal(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let objective = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            match &m.goal {
                Some(g) if g["status"] == "paused" || g["status"] == "budget_limited" => g["objective"].as_str().unwrap_or("").to_string(),
                Some(_) => return Err(RpcError::invalid("goal is not paused")),
                None => return Err(RpcError::invalid("no goal")),
            }
        };
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "activeTurn: a turn is running"));
        }
        self.set_goal_status(&s, "active");
        if let Some(g) = s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.as_mut() { g["iteration"] = json!(0); }
        self.persist_meta(&s);
        self.emit_goal(&s, json!({"status": "active"}));
        self.send(id, &format!("Continue working toward the goal: {objective}. When it is fully achieved, reply with {GOAL_DONE_MARKER} on its own line followed by a short summary."))
    }

    /// Called at the end of every turn: account usage, then complete / pause / continue the goal.
    /// `produced` is false when no step of the turn carried text or a tool call.
    pub(crate) fn goal_after_turn(&self, s: &Arc<Session>, outcome: &str, usage: &Usage, produced: bool) {
        let (objective, status, started) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            let Some(g) = &m.goal else { return };
            (g["objective"].as_str().unwrap_or("").to_string(), g["status"].as_str().unwrap_or("").to_string(), g["activeRunStartedAtMs"].as_u64())
        };
        if status != "active" {
            return;
        }
        let now = now_ms();
        {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(g) = m.goal.as_mut() {
                g["tokensUsed"] = json!(g["tokensUsed"].as_u64().unwrap_or(0) + usage.input_tokens + usage.output_tokens);
                if let Some(st) = started {
                    g["timeUsedSeconds"] = json!(g["timeUsedSeconds"].as_u64().unwrap_or(0) + now.saturating_sub(st) / 1000);
                }
                g["activeRunStartedAtMs"] = json!(now);
                g["updatedAt"] = json!(now);
            }
            if let Some(g) = m.goal.as_mut() {
                g["iteration"] = json!(g["iteration"].as_u64().unwrap_or(0) + 1);
            }
        }
        if outcome != "completed" {
            // user interrupt / error: park the goal instead of looping
            self.set_goal_status(s, "paused");
            self.emit_goal(s, json!({"status": "paused"}));
            self.persist_meta(s);
            return;
        }
        if !produced {
            // A turn that showed nothing and ran nothing made no progress, and re-queueing it is what
            // turned a silent model into minutes of model calls the user paid for while the app sat
            // there doing nothing: 25 empty steps ran to GOAL_MAX_ITERATIONS before anything noticed.
            // The step is the signal, so the goal parks on it and stays resumable - not an error, a pause.
            self.set_goal_status(s, "paused");
            self.emit_goal(s, json!({"status": "paused", "reason": "noProgress"}));
            self.persist_meta(s);
            return;
        }
        let last = s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|m| m.role == Role::Assistant).map(|m| m.text()).unwrap_or_default();
        let iterations = s.meta.lock().unwrap_or_else(|e| e.into_inner()).goal.as_ref().and_then(|g| g["iteration"].as_u64()).unwrap_or(0) as u32;
        if last.contains(GOAL_DONE_MARKER) {
            self.set_goal_status(s, "complete");
            self.emit_goal(s, json!({"status": "complete"}));
        } else if iterations >= GOAL_MAX_ITERATIONS {
            self.set_goal_status(s, "budget_limited");
            self.emit_goal(s, json!({"status": "budget_limited"}));
        } else {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            if q.items.is_empty() {
                let admission_seq = q.admit();
                q.items.push_back(QItem {
                    id: new_id("q"),
                    admission_seq,
                    text: format!("Continue working toward the goal: {objective}. When it is fully achieved, reply with {GOAL_DONE_MARKER} on its own line followed by a short summary."),
                    forced: true,
                    intent: None,
                    exec: None,
                    delivery: None,
                    requested: None,
                    command: None,
                    continue_turn: false,
                });
            }
        }
        self.persist_meta(s);
    }
}
