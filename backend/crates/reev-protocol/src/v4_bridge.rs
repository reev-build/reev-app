//! Engine event -> v4 conversation delta mapper. Hub-side publisher feed.
//!
//! The engine pushes `session/event {sessionId, event:{seq,ts,type,data}}` notifications on the
//! `zcode-session` channel. [`V4Bridge::map`] turns each into the deltas the
//! [`crate::publisher::ConversationPublisher`] ingests, so v4 subscribers see streaming text,
//! reasoning, tool rows, pending interactions and the control phase.
use crate::frame::{Delta, Row, StreamPath};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;

/// Where a turn is, as far as this bridge saw it. A bridge that attaches mid-turn - a resumed
/// session, a reconnect that begins after turn.started - never sees the start, and the close it
/// then sees must not be read as a clean finish: absence of a start is not evidence of success.
/// Per turn, not per session: a second interrupted turn is a second turn.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum TurnPhase {
    #[default]
    NotStarted,
    Started,
    Closed,
}

/// `snapshot.subagents`: the v4 child projection. A client reads `running` to draw the subagent
/// strip and `childSessionIds` to keep a finished child reachable, and nothing on the server wrote
/// the key, so on a real session the strip was empty while the app's fixtures kept it looking alive.
#[derive(Default)]
struct Subagents {
    revision: u64,
    /// Every child this session ever mounted, in mount order, running or ended.
    child_ids: Vec<Value>,
    /// Live children, oldest first.
    running: Vec<Value>,
    ended: u64,
}
impl Subagents {
    fn block(&self) -> Value {
        json!({"revision": self.revision, "childSessionIds": self.child_ids, "running": self.running, "endedTotal": self.ended})
    }
    /// `subagent.started`: a child exists. False when the event names no child or repeats one.
    fn started(&mut self, d: &Value, ts: u64) -> bool {
        let Some(cid) = d["childSessionId"].as_str().filter(|c| !c.is_empty()) else { return false };
        if self.running.iter().any(|r| r["childSessionId"].as_str() == Some(cid)) {
            return false;
        }
        if !self.child_ids.iter().any(|x| x.as_str() == Some(cid)) {
            self.child_ids.push(json!(cid));
        }
        let agent = d["agentType"].as_str().unwrap_or("");
        let title = d["description"].as_str().filter(|t| !t.is_empty()).unwrap_or(agent);
        // No stop target: a subagent has no background work id (only bash tasks enter
        // projection.backgroundJobs), so the client must not draw a Stop control for it. The
        // consumer reads an absent `cancellable` as true, so it is said out loud instead of left out.
        // `parentToolCallId` is always present so the client has one shape to read: it pairs an Agent
        // tool-call row with a running child by matching this against the row's toolCallId, and an empty
        // id pairs with nothing, which is the right answer for a top-level spawn. Note what this does NOT
        // do: an event that arrives without the field becomes "", so a producer that drops it upstream is
        // indistinguishable here from a top-level spawn. The engine side has to keep emitting it; the
        // bridge cannot tell the difference.
        let parent_call = d["parentToolCallId"].as_str().unwrap_or("");
        self.running.push(json!({
            "childSessionId": cid,
            "title": title,
            "subagentType": agent,
            "parentToolCallId": parent_call,
            "startedAt": ts,
            "cancellable": false,
        }));
        true
    }
    /// `subagent.progress`: the tool the child is on. False when nothing moved.
    fn progress(&mut self, d: &Value) -> bool {
        let Some(cid) = d["childSessionId"].as_str() else { return false };
        let Some(tool) = d["tool"].as_str().filter(|t| !t.is_empty()) else { return false };
        let Some(r) = self.running.iter_mut().find(|r| r["childSessionId"].as_str() == Some(cid)) else { return false };
        if r["lastTool"]["name"].as_str() == Some(tool) {
            return false;
        }
        r["lastTool"] = json!({"name": tool});
        true
    }
    /// `subagent.finished`: the child leaves the live set. False when it was not running here.
    fn finished(&mut self, d: &Value) -> bool {
        let Some(cid) = d["childSessionId"].as_str() else { return false };
        let before = self.running.len();
        self.running.retain(|r| r["childSessionId"].as_str() != Some(cid));
        if self.running.len() == before {
            return false;
        }
        self.ended += 1;
        true
    }
}

#[derive(Default)]
struct Sess {
    next: u64,
    turn: String,
    open_text: Option<u64>,
    open_reasoning: Option<u64>,
    tools: HashMap<String, Row>,
    pending: Vec<Value>,
    last_user: Option<String>,
    open: HashMap<u64, Row>,
    bg: Vec<Value>,
    /// `snapshot.subagents`, per session: the block only moves when a child starts, moves to
    /// another tool, or ends.
    sub: Subagents,
    /// The last `usage` object this bridge emitted for the session. Kept so an update that moves only
    /// part of it - the post-compaction estimate moves the fill and nothing else - can merge instead of
    /// replacing the whole key, which would drop the cumulative and the cache rate.
    usage: Option<Value>,
    /// `sendText` payload.source values handed over by the engine executor before the turn
    /// starts, FIFO per session. Matched onto the `userInput` row by input text on
    /// `turn.started`, mirroring TS where admission projects the intent's source onto the row.
    pending_sources: Vec<(String, Value)>,
    /// `sendText` payload.inputOrigin ("desktop" | "mobile") handed over the same way, matched onto the
    /// `userInput` row by input text. The reference projects the intent's inputOrigin onto the row
    /// (packages/shared/src/zcode-protocol-v4/rows.ts:119) and the task-run events carry it from there;
    /// nothing in the engine depends on it.
    pending_origins: Vec<(String, String)>,
    /// The admitted v4 `commandId` handed over the same way, matched onto the `userInput` row by input text
    /// and stamped there as `sourceCommandId`. The shell settles an accepted sendText by finding that key on
    /// the row (or by the ACK's inputId); an engine-stamped row used to carry neither, so the composer's
    /// accepted-input watchdog fired on every send.
    pending_commands: Vec<(String, String)>,
    /// control.activeWorks while a foreground execution is live (reference snapshot.ts:
    /// the shell reads `foregroundExecutionId` from here to target its Stop command).
    works: Vec<Value>,
    /// The current turn's turnHeader row: its rowId and the turn's start, so the close can upsert the
    /// same row with an end state and a duration instead of appending a second header.
    turn_header: Option<(u64, u64)>,
    /// How many turns this session has opened; the header row carries it as `turnIndex`.
    turns: u64,
    /// What this bridge saw of the current turn, so a close with no start before it can be told
    /// apart from the second close of a turn it saw begin.
    phase: TurnPhase,
    /// The retry the turn is waiting on, as the control object carries it (`apiRetry`). Null when no
    /// attempt is waiting: set from model.retry before the sleep, cleared by the first content of the
    /// next attempt or by the turn ending, so a stale notice cannot outlive the wait it describes.
    api_retry: Value,
    /// `control.lastError` as the projection holds it. The reference's control object is complete -
    /// `lastError: sessionErrorInfoSchema.nullable()` is a field of every snapshot - so a patch that
    /// carries no error of its own republishes the error the projection still holds, and null there
    /// means "the projection has no error", not "this patch has none". Built fresh at each of the
    /// routine sites instead, a bare null cleared the banner for a failure the user had not read yet.
    /// Cleared only where the failure stops being true: a turn starting, or a turn ending without one.
    last_error: Value,
}

#[derive(Default)]
pub struct V4Bridge {
    s: Mutex<HashMap<String, Sess>>,
    /// Host source for a turn's change summary, the same hook the hub's `turnChanges` method answers
    /// from. None = rows carry no `fileChanges`, as before.
    turn_changes: Option<crate::hub::TurnChangesFn>,
    /// Host answer to "can this build rewind files": the snapshot store opened. None = no rewinder,
    /// and a header then carries no `actions.canRewindFiles`.
    can_rewind_files: Option<crate::hub::CanRewindFilesFn>,
}

/// The turn's change summary in the reference's own shape (`transport.ts:632`: `files`, `additions`,
/// `deletions`, `state`, and `items[]` of `path`/`additions`/`deletions`), or None when there is
/// nothing to say.
///
/// Absent, never zeros. A turn that edited nothing, and a turn the recorder never observed, both
/// carry no field at all: a zero would be a claim ("0 files changed") that a client renders, and
/// drawing nothing is the honest picture of a turn with no changes.
fn turn_file_changes(f: Option<&crate::hub::TurnChangesFn>, sid: &str, turn: &str) -> Option<Value> {
    let f = f?;
    if turn.is_empty() {
        return None;
    }
    let v = f(sid, Some(turn)).ok()?;
    if v.get("known").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let items: Vec<Value> = v
        .get("files")?
        .as_array()?
        .iter()
        .map(|x| {
            json!({
                "path": x.get("path").cloned().unwrap_or(Value::Null),
                "additions": x.get("added").and_then(Value::as_u64).unwrap_or(0),
                "deletions": x.get("removed").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(json!({
        "files": v.get("fileCount").and_then(Value::as_u64).unwrap_or(items.len() as u64),
        "additions": v.get("added").and_then(Value::as_u64).unwrap_or(0),
        "deletions": v.get("removed").and_then(Value::as_u64).unwrap_or(0),
        "state": v.get("state").cloned().unwrap_or(json!("applied")),
        "items": items,
    }))
}

fn row(v: Value) -> Row {
    serde_json::from_value(v).expect("bridge row")
}
/// What a background task is called, in the reference's own order (`background-tasks.ts:840-846`:
/// `description || command || toolCall.name || taskId`). The first three are the caller's own words and
/// the id is the last resort, so a row is never blank while something about it is known. `||` skips an
/// empty string, so an empty description falls through to the command rather than naming the row nothing.
fn bg_task_title(j: &Value) -> String {
    // The `taskId` candidate is dead for every job this tree emits, and it stays.
    // The only producer of a background job is engine.rs:2960, which sets
    // `"toolName": "Bash"` and a command unconditionally, so `description` or
    // `command` always answers first. The other `taskKind` hits under
    // backend/crates are this file's own reader and two test fixtures - readers
    // and fixtures, not producers.
    //
    // It is kept because the order above is the reference's, not one engine's
    // habits: background-tasks.ts:840-846 falls back to the task id in the same
    // place, so a producer outside this tree that reaches it gets the row named
    // by its id, which is what the reference does in that case too. Do not
    // "fix" this for our own producer - there is nothing to fix, and a producer
    // built on the assumption that this line is exercised would land on it.
    ["description", "command", "toolName", "taskId"]
        .iter()
        .find_map(|k| j.get(*k).and_then(Value::as_str).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string()
}

fn patch(k: &str, v: Value) -> Delta {
    let mut m = Map::new();
    m.insert(k.into(), v);
    Delta::StateUpdated { patch: m }
}
fn control(phase: &str, can_stop: bool, err: Value, works: &[Value], api_retry: &Value, turn: &str) -> Delta {
    let mut c = json!({"phase": phase, "sessionEnded": false, "canStop": can_stop, "stopState": "none",
               "stopTargetKind": null, "activeWorks": works, "lastError": err, "apiRetry": api_retry});
    // The turn this control state belongs to. A client holding a retry notice compares it against the
    // turn it is drawing, so a notice that outlived its turn goes; without the id there is nothing to
    // compare and the guard is aspirational. Absent when the bridge has not seen a turn, never null.
    if !turn.is_empty() {
        c["turnId"] = json!(turn);
    }
    patch("control", c)
}

/// `control.lastError` as the banner reads it (the app's PaneUiError{code, message, detail, traceId}):
/// the code the pane words its line from, one line for the banner, the raw provider body behind the
/// Details sheet, and the flags the retry affordance reads. Both paths that publish a failure build it
/// here - a turn that ended in one, and one raised between attempts - because they are the same banner
/// and a shape built twice drifts: the mid-turn path had the whole multi-line body in the one line and
/// carried neither the flags nor the turn marker the engine sends with it.
fn error_info(code: &str, retryable: bool, permanent: bool, turn: &str, msg: &str) -> Value {
    let mut e = json!({"kind": code, "retryable": retryable, "permanent": permanent, "turnId": turn});
    if msg.is_empty() {
        e["message"] = Value::Null;
        return e;
    }
    // The first line is the banner; the rest is the body the user opens. Details stays hidden for a
    // one-liner rather than repeating the same sentence in both places.
    e["message"] = json!(msg.lines().next().unwrap_or(""));
    if msg.lines().count() > 1 {
        e["detail"] = json!(msg);
    }
    e
}

/// o125: closing a streaming reasoning row stamps the Thought-block duration (reference
/// ReasoningRow.durationMs, packages/shared/src/zcode-protocol-v4/rows.ts): close ts minus
/// the first-delta createdAt. While streaming the client ticks from createdAt.
fn close_open(st: &mut Sess, state: &str, ts: u64, out: &mut Vec<Delta>) {
    st.open_text = None;
    st.open_reasoning = None;
    for (_, mut r) in std::mem::take(&mut st.open) {
        r.rest.insert("state".into(), json!(state));
        if r.kind == crate::frame::RowKind::Reasoning {
            let created = r.rest.get("createdAt").and_then(as_ms).unwrap_or(ts);
            r.rest.insert("durationMs".into(), json!(ts.saturating_sub(created)));
        }
        out.push(Delta::RowUpserted { row: r });
    }
}

/// o127: a turn that ends settles the tool rows it leaves behind. `close_open` covers the
/// text and reasoning rows; tool rows live in `st.tools`, and a `tool.result` that never
/// arrives - an interrupt, a kill, a provider error mid-call - left that row reporting
/// `running` on the wire for the rest of the session. The pane can fold a group on the turn
/// alone, but every other reader inherits the lie: the host row view, an export, any future
/// consumer. So the row is settled here, once, where the turn ends.
///
/// One kind of row is deliberately left alone: a row the user still has to act on. An
/// unresolved interaction anchored to the row is actionable, and settling it would present
/// the prompt as finished. That is the one case where a row that looks stale is correct.
fn settle_tool_rows(st: &mut Sess, ts: u64, out: &mut Vec<Delta>) {
    let anchored: Vec<u64> = st
        .pending
        .iter()
        .filter_map(|p| p.get("anchorRowId").and_then(Value::as_u64))
        .collect();
    for r in st.tools.values_mut() {
        let status = r.rest.get("status").and_then(Value::as_str).unwrap_or("");
        // Terminal, or waiting on a person: not ours to settle.
        if matches!(status, "success" | "error" | "cancelled" | "pendingApproval" | "awaitingApproval") {
            continue;
        }
        if anchored.contains(&r.row_id) {
            continue;
        }
        r.rest.insert("status".into(), json!("cancelled"));
        r.rest.insert("endedAt".into(), json!(ts));
        out.push(Delta::RowUpserted { row: r.clone() });
    }
}

/// o125: wire timestamps/durations arrive as ints or floats depending on the producer.
fn as_ms(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
}

/// o125: human one-liner for the tool-call row (contract field `subLabel`). Derived hub-side
/// from the tool name + input so the client needs no per-tool logic. Only an allowlist of
/// short, display-safe scalar keys is ever read — never a raw dump of the input, so a file
/// body or a secret inside a large input object cannot reach the UI. First line, 120 chars.
fn sub_label(tool: &str, input: &Value) -> String {
    let key = match tool {
        "Bash" => "command",
        "Read" | "Edit" | "Write" | "NotebookEdit" => "file_path",
        "Glob" | "Grep" => "pattern",
        "WebFetch" => "url",
        "WebSearch" => "query",
        "Task" | "Agent" => "description",
        "CreateWorkflow" | "AmendWorkflow" => "name",
        _ => "",
    };
    let raw = if !key.is_empty() {
        input.get(key).and_then(Value::as_str).unwrap_or("")
    } else {
        // Unknown tool: probe the same display-safe key set; no key, no sub-label at all.
        ["command", "file_path", "path", "pattern", "query", "url", "description", "name"]
            .iter()
            .find_map(|k| input.get(k).and_then(Value::as_str))
            .unwrap_or("")
    };
    raw.lines().next().unwrap_or("").trim().chars().take(120).collect()
}

impl V4Bridge {
    /// Attach the host's per-turn change source. Called by `Hub::new` with the config's
    /// `turn_changes`, so a row and the `turnChanges` method answer from one recorder.
    pub fn with_turn_changes(mut self, f: Option<crate::hub::TurnChangesFn>) -> Self {
        self.turn_changes = f;
        self
    }

    pub fn with_can_rewind_files(mut self, f: Option<crate::hub::CanRewindFilesFn>) -> Self {
        self.can_rewind_files = f;
        self
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Record the validated `source` of an admitted `sendText` before the engine emits
    /// `turn.started` for it. Consumed (once) by the matching userInput row.
    pub fn note_input_source(&self, session_id: &str, text: &str, source: Value) {
        let mut g = crate::lock_recover(&self.s);
        g.entry(session_id.to_string())
            .or_default()
            .pending_sources
            .push((text.to_string(), source));
    }

    /// Record the `inputOrigin` of an admitted `sendText` before the engine emits `turn.started`.
    /// Consumed (once) by the matching userInput row.
    pub fn note_input_origin(&self, session_id: &str, text: &str, origin: &str) {
        let mut g = crate::lock_recover(&self.s);
        g.entry(session_id.to_string())
            .or_default()
            .pending_origins
            .push((text.to_string(), origin.to_string()));
    }

    /// Record the admitted `commandId` of a `sendText` before the engine emits `turn.started`, so the row the
    /// shell gets back can be matched to the command it is waiting on. Consumed (once) by that row.
    pub fn note_input_command(&self, session_id: &str, text: &str, command_id: &str) {
        if command_id.is_empty() {
            return;
        }
        let mut g = crate::lock_recover(&self.s);
        g.entry(session_id.to_string())
            .or_default()
            .pending_commands
            .push((text.to_string(), command_id.to_string()));
    }

    /// Drop a pending command whose prompt failed to reach the engine.
    pub fn drop_input_command(&self, session_id: &str, text: &str) {
        let mut g = crate::lock_recover(&self.s);
        if let Some(st) = g.get_mut(session_id) {
            if let Some(i) = st.pending_commands.iter().rposition(|(t, _)| t == text) {
                st.pending_commands.remove(i);
            }
        }
    }

    /// Drop a pending origin whose prompt failed to reach the engine.
    pub fn drop_input_origin(&self, session_id: &str, text: &str) {
        let mut g = crate::lock_recover(&self.s);
        if let Some(st) = g.get_mut(session_id) {
            if let Some(i) = st.pending_origins.iter().rposition(|(t, _)| t == text) {
                st.pending_origins.remove(i);
            }
        }
    }

    /// Drop a pending source whose prompt failed to reach the engine.
    pub fn drop_input_source(&self, session_id: &str, text: &str) {
        let mut g = crate::lock_recover(&self.s);
        if let Some(st) = g.get_mut(session_id) {
            if let Some(i) = st.pending_sources.iter().rposition(|(t, _)| t == text) {
                st.pending_sources.remove(i);
            }
        }
    }

    /// Map one `session/event` notification payload. `publisher_next_row` is the publisher's
    /// next free row id and `publisher_last_user` its newest userInput text (to skip the echo of
    /// a v4 `sendText` row that was already appended). Returns delta batches, one per event.
    pub fn map(
        &self,
        params: &Value,
        publisher_next_row: u64,
        publisher_last_user: Option<&str>,
    ) -> Option<(String, Vec<Vec<Delta>>)> {
        let sid = params.get("sessionId")?.as_str()?.to_string();
        let ev = params.get("event")?;
        let ty = ev.get("type")?.as_str()?;
        let mut d = ev.get("payload").cloned().unwrap_or(Value::Null);
        let seq = ev.get("seq").and_then(Value::as_u64).unwrap_or(0);
        let ts = ev.get("timestamp").and_then(Value::as_u64).unwrap_or(0);
        // CLI envelope type (+ streaming/tool sub-kind) -> internal kind names used below
        // ONE UNFOLD, HERE, and the reason it is one place rather than a translation per arm.
        //
        // The live path feeds this map wire events: the engine's notify loop forwards what
        // `feed_auto` produced (engine.rs:3886-3902), the services layer wraps each one
        // (services/mod.rs:344), and the hub hands that inner event straight to `map`
        // (hub.rs:1114). The wire folds the engine's non-row events into `session.updated`, carrying
        // the engine's own name with its first `.` replaced by `_` under `payload.kind` and the
        // engine's payload under `payload.detail` (wire.rs:719-722). The seed path replays the same
        // events under their engine names. So an arm keyed on an engine name fired on a restored
        // session and never on a live turn: the producers for `plan`, `queue` items and the subagent
        // strip were all in that position, green in tests that fed engine-shaped events and
        // invisible on a device. Unfolding once, before the match, makes the arms reachable from
        // both paths without a second set of arms for the wire spelling.
        //
        // Only a folded event is unfolded: `session.updated` also carries the turn's usage
        // (wire.rs:652), which has no `kind`/`detail` and has to pass through untouched.
        let folded = match (ty, d.get("kind").and_then(Value::as_str).map(str::to_string), d.get("detail").cloned()) {
            ("session.updated", Some(kind), Some(detail)) => Some((kind, detail)),
            _ => None,
        };
        let unfolded: String;
        let ty = match folded {
            Some((kind, detail)) => {
                d = detail;
                unfolded = match kind.split_once('_') {
                    Some((family, rest)) => format!("{family}.{rest}"),
                    None => kind,
                };
                unfolded.as_str()
            }
            None => ty,
        };
        let sub = d.get("kind").and_then(Value::as_str).unwrap_or("");
        let kind: &str = match (ty, sub) {
            ("model.streaming", "text_delta") => "text.delta",
            ("model.streaming", "reasoning_delta") => "reasoning.delta",
            ("model.streaming", "tool_call") => "tool.call",
            ("model.streaming", "tool_input_start") => "tool_input_start",
            ("model.streaming", "tool_input_delta") => "tool_input_delta",
            ("model.streaming", "tool_input_end") => "tool_input_end",
            ("tool.updated", "started") => "tool.started",
            ("tool.updated", "result") => "tool.result",
            ("turn.failed", _) => "turn.error",
            ("turn.interrupted" | "turn.cancelled", _) => "turn.interrupted",
            // the CLI wire reports a stopped turn as turn.completed with resultType "cancelled"
            ("turn.completed", _) if d.get("resultType").and_then(Value::as_str) == Some("cancelled") => "turn.interrupted",
            ("session.titleUpdated", _) => "title.updated",
            (t, _) => t,
        };
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.clone()).or_default();
        if st.next < publisher_next_row {
            st.next = publisher_next_row;
        }
        // the CLI wire carries the turn id on the event envelope; engine-shaped events carry it in the payload
        let turn = d.get("turnId").or_else(|| ev.get("turnId")).and_then(Value::as_str).map(str::to_string);
        if let Some(t) = &turn {
            st.turn = t.clone();
        }
        let tid = st.turn.clone();
        let base = |rid: u64, extra: Value| {
            // productTurnId names the product turn a row belongs to. It is the turn id: one product
            // turn per engine turn on this wire. Share selection resolves only through it - a turn
            // header is selectable because of this field, and an anchored row is resolved back to
            // its turn through it (conversation_share service.rs, select_rows) - so every row of the
            // turn carries the same value, derived from the turn, never regenerated from the row.
            let mut o = json!({"rowId": rid, "entityId": format!("e{rid}"), "turnId": tid,
                               "productTurnId": tid, "createdAt": ts, "createdAtSeq": seq});
            for (k, v) in extra.as_object().unwrap() {
                o[k] = v.clone();
            }
            row(o)
        };
        let mut out: Vec<Delta> = vec![];
        match kind {
            "turn.started" => {
                close_open(st, "complete", ts, &mut out);
                // activeWorks carries the live execution id so a Stop can be aimed at it
                // (reference: foregroundExecutionId = the runtime command's id; ours is the turn id).
                st.works = vec![json!({"kind": "primaryTurn", "foregroundExecutionId": st.turn, "startedAt": ts})];
                // turnHeader is one of the nine row kinds in the reference (rows.ts, a closed union) and the
                // pane reads it for a turn's end state; nothing in Rust produced one, so a finished turn's
                // header never learned how it ended. Appended here, upserted by rowId on close.
                let rid = st.next;
                st.next += 1;
                st.turns += 1;
                st.turn_header = Some((rid, ts));
                st.phase = TurnPhase::Started;
                // A new turn is the one moment a failure stops being current: the user asked again, so
                // the banner that explained the last turn must not follow them into this one.
                st.last_error = Value::Null;
                out.push(Delta::RowAppended { row: base(rid, json!({"kind": "turnHeader", "origin": "userInput", "state": "running", "startedAt": ts, "turnIndex": st.turns})) });
                out.push(control("running", true, st.last_error.clone(), &st.works, &st.api_retry, st.turn.as_str()));
                let text = d["input"].as_str().map(str::to_string)
                    .or_else(|| d["input"]["text"].as_str().map(str::to_string)).unwrap_or_default();
                if !text.is_empty() && publisher_last_user != Some(text.as_str()) {
                    let rid = st.next;
                    st.next += 1;
                    let mut extra = json!({"kind": "userInput", "origin": "realUser", "text": text});
                    // o127: attachments/conversationQuotes ride turn.started (engine o127); the app
                    // round-trips them into editUserQuery. Keys absent when the send had none.
                    for k in ["attachments", "conversationQuotes"] {
                        if let Some(v) = d.get(k) { extra[k] = v.clone(); }
                    }
                    if let Some(i) = st.pending_sources.iter().position(|(t, _)| *t == text) {
                        let (_, src) = st.pending_sources.remove(i);
                        extra["source"] = src;
                    }
                    if let Some(i) = st.pending_origins.iter().position(|(t, _)| *t == text) {
                        let (_, origin) = st.pending_origins.remove(i);
                        extra["inputOrigin"] = json!(origin);
                    }
                    if let Some(i) = st.pending_commands.iter().position(|(t, _)| *t == text) {
                        let (_, cmd) = st.pending_commands.remove(i);
                        extra["sourceCommandId"] = json!(cmd);
                    }
                    out.push(Delta::RowAppended { row: base(rid, extra) });
                }
            }
            "message.added" if false => {
                let text = String::new();
                if publisher_last_user != Some(text.as_str()) && st.last_user.as_deref() != Some(&text) {
                    let rid = st.next;
                    st.next += 1;
                    out.push(Delta::RowAppended {
                        row: base(rid, json!({"kind": "userInput", "origin": "realUser", "text": text})),
                    });
                }
                st.last_user = None;
            }
            // The retry the turn is waiting on. Published as part of the control object, which is the first
            // path the reference reads for it (payload.apiRetry, packages/services/src/zcode-session/zcodeSessionApiRetry.ts:111), and sent
            // before the sleep: an announcement that arrives when the retry fires tells the user nothing.
            "model.retry" => {
                let mut m = Map::new();
                m.insert("delayMs".into(), d["delayMs"].clone());
                m.insert("nextAttempt".into(), d["nextAttempt"].clone());
                m.insert("reason".into(), d["reason"].clone());
                if let Some(c) = d.get("statusCode").filter(|v| !v.is_null()) { m.insert("statusCode".into(), c.clone()); }
                if let Some(r) = d.get("retryAfterMs").filter(|v| !v.is_null()) { m.insert("retryAfterMs".into(), r.clone()); }
                // The map above is rebuilt key by key, so a field the event carries and this list does not
                // is dropped here with no error: the denominator the line divides by has to be named.
                if let Some(a) = d.get("maxAttempts").filter(|v| !v.is_null()) { m.insert("maxAttempts".into(), a.clone()); }
                // The attempt that failed, beside the one the wait leads to: the line names both and
                // deriving one from the other is how it ends up stuck on the first pair it ever saw.
                if let Some(a) = d.get("attempt").filter(|v| !v.is_null()) { m.insert("attempt".into(), a.clone()); }
                if let Some(t) = d.get("turnId").filter(|v| !v.is_null()) { m.insert("turnId".into(), t.clone()); }
                st.api_retry = Value::Object(m);
                // The event names the turn it belongs to; the bridge's own turn is the fallback for an
                // engine that sends none, and an empty one leaves the key off rather than writing null.
                let turn = d.get("turnId").and_then(|v| v.as_str()).filter(|t| !t.is_empty()).unwrap_or(st.turn.as_str());
                out.push(control("running", true, st.last_error.clone(), &st.works, &st.api_retry, turn));
            }
            "message.discarded" => {
                // Stream recovery dropped a partial answer before re-issuing the step (engine.rs): the rows
                // it was drawn in leave with it, so the recovered answer is the only one on screen.
                let from = [st.open_text.take(), st.open_reasoning.take()].into_iter().flatten().min();
                if let Some(from_row_id) = from {
                    out.push(Delta::RowRemoved { from_row_id });
                }
            }
            "text.delta" | "reasoning.delta" => {
                // Content from the next attempt: the wait it described is over, and a notice left behind
                // would keep showing a retry that already happened.
                if !st.api_retry.is_null() {
                    st.api_retry = Value::Null;
                    out.push(control("running", true, st.last_error.clone(), &st.works, &st.api_retry, st.turn.as_str()));
                }
                let reasoning = kind == "reasoning.delta";
                // One open row per stream: opening or continuing one kind closes the other kind's
                // row first, or reasoning -> text -> reasoning folds the second reasoning into the
                // FIRST reasoning row and the transcript reads out of order.
                let other = if reasoning { st.open_text.take() } else { st.open_reasoning.take() };
                if let Some(o) = other {
                    if let Some(mut r) = st.open.remove(&o) {
                        r.rest.insert("state".into(), json!("complete"));
                        if r.kind == crate::frame::RowKind::Reasoning {
                            let created = r.rest.get("createdAt").and_then(as_ms).unwrap_or(ts);
                            r.rest.insert("durationMs".into(), json!(ts.saturating_sub(created)));
                        }
                        out.push(Delta::RowUpserted { row: r });
                    }
                }
                let slot = if reasoning { st.open_reasoning } else { st.open_text };
                let rid = match slot {
                    Some(r) => r,
                    None => {
                        let rid = st.next;
                        st.next += 1;
                        let r = if reasoning {
                            base(rid, json!({"kind": "reasoning", "text": "", "state": "streaming"}))
                        } else {
                            base(rid, json!({"kind": "assistantText", "text": "", "state": "streaming"}))
                        };
                        st.open.insert(rid, r.clone());
                        out.push(Delta::RowAppended { row: r });
                        if reasoning {
                            st.open_reasoning = Some(rid);
                        } else {
                            st.open_text = Some(rid);
                        }
                        rid
                    }
                };
                if let Some(r) = st.open.get_mut(&rid) {
                    let cur = r.rest.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                    r.rest.insert("text".into(), json!(format!("{cur}{}", d["delta"].as_str().unwrap_or(""))));
                }
                out.push(Delta::RowDelta {
                    row_id: rid,
                    path: StreamPath::Text,
                    append: d["delta"].as_str().unwrap_or("").into(),
                });
            }
            // The call is forming: append its row as soon as the arguments start arriving, so the UI can show them
            // being written instead of waiting for the whole call. `tool.call` below already upserts a known id, so the
            // parsed input lands on this same row - one row per call, never two.
            "tool_input_start" => {
                close_open(st, "complete", ts, &mut out);
                let call = d["toolCallId"].as_str().unwrap_or("").to_string();
                if !st.tools.contains_key(&call) {
                    let rid = st.next;
                    st.next += 1;
                    let r = base(rid, json!({"kind": "toolCall", "toolCallId": call, "toolName": d["toolName"],
                        "status": "running", "inputText": ""}));
                    st.tools.insert(call, r.clone());
                    out.push(Delta::RowAppended { row: r });
                }
            }
            "tool_input_delta" => {
                let call = d["toolCallId"].as_str().unwrap_or("").to_string();
                let frag = d["delta"].as_str().unwrap_or("");
                if !frag.is_empty() {
                    if let Some(r) = st.tools.get_mut(&call) {
                        let cur = r.rest.get("inputText").and_then(Value::as_str).unwrap_or("").to_string();
                        r.rest.insert("inputText".into(), json!(format!("{cur}{frag}")));
                        let rid = r.row_id;
                        out.push(Delta::RowDelta { row_id: rid, path: StreamPath::InputText, append: frag.into() });
                    }
                }
            }
            "tool.call" => {
                close_open(st, "complete", ts, &mut out);
                let call = d["toolCallId"].as_str().unwrap_or("").to_string();
                if let Some(r) = st.tools.get_mut(&call) {
                    // a replayed or repeated tool.call for a known id upserts the existing row:
                    // one call is one row on screen. Status is left alone - a completed call stays
                    // completed.
                    r.rest.insert("toolName".into(), d["toolName"].clone());
                    r.rest.insert("inputText".into(), json!(d["input"].to_string()));
                    r.rest.insert("subLabel".into(), json!(sub_label(d["toolName"].as_str().unwrap_or(""), &d["input"])));
                    out.push(Delta::RowUpserted { row: r.clone() });
                } else {
                    let rid = st.next;
                    st.next += 1;
                    let r = base(rid, json!({"kind": "toolCall", "toolCallId": call, "toolName": d["toolName"],
                        "status": "running", "inputText": d["input"].to_string(),
                        "subLabel": sub_label(d["toolName"].as_str().unwrap_or(""), &d["input"])}));
                    st.tools.insert(call, r.clone());
                    out.push(Delta::RowAppended { row: r });
                }
            }
            "tool.started" | "tool.result" => {
                let call = d["toolCallId"].as_str().unwrap_or("").to_string();
                if let Some(r) = st.tools.get_mut(&call) {
                    if kind == "tool.result" {
                        // A command that ran and exited non-zero is not the tool failing: the
                        // model keeps its own isError, and the row presents "Exit code N" from the
                        // exit code the result carries. timed_out and cancelled are the tool
                        // failing rather than the command, so they stay errors.
                        let meta = &d["result"]["meta"];
                        let exited_non_zero = meta["exitCode"].is_number()
                            && !matches!(meta["status"].as_str(), Some("timed_out") | Some("cancelled"));
                        let failed = d["result"]["success"] == false && !exited_non_zero;
                        // A result that says nothing changed yet is not a success. The flag is
                        // structured (ToolOutput.meta.pending_approval), never read out of the text:
                        // a body sniff is untranslatable and breaks on any wording change. The status
                        // is derived here, once, so the pane's needs-action check, the host row view
                        // and any export all read the same answer as the card.
                        let pending = d["result"]["meta"]["pending_approval"] == true;
                        r.rest.insert("status".into(), json!(if failed { "error" } else if pending { "pendingApproval" } else { "success" }));
                        if let Some(m) = d["result"].get("meta").filter(|m| !m.is_null()) {
                            r.rest.insert("meta".into(), m.clone());
                        }
                        if failed {
                            // The engine stamps a code on refusals it produced (permission.timeout,
                            // permission.denied, permission.cancelled). Everything else keeps the
                            // generic tool.failed an older client already understands.
                            let code = d["result"]["errorCode"].as_str().unwrap_or("tool.failed");
                            r.rest.insert("error".into(), json!({"code": code, "message": d["result"]["content"].as_str().unwrap_or("tool failed")}));
                        }
                        r.rest.insert("output".into(), json!({"text": d["result"]["content"].as_str().unwrap_or("")}));
                        // o125: terminal timing for the tool card; the wire already carries
                        // duration/perf.totalMs (wire.rs), else endedAt - startedAt.
                        r.rest.insert("endedAt".into(), json!(ts));
                        let dur = d.get("duration").and_then(as_ms)
                            .or_else(|| d["result"]["perf"].get("totalMs").and_then(as_ms))
                            .or_else(|| r.rest.get("startedAt").and_then(as_ms).map(|s| ts.saturating_sub(s)));
                        if let Some(ms) = dur {
                            r.rest.insert("durationMs".into(), json!(ms));
                        }
                    } else {
                        r.rest.insert("status".into(), json!("running"));
                        // o125: wire tool.updated started carries startedAt; fall back to the event ts.
                        let started = d.get("startedAt").and_then(as_ms).unwrap_or(ts);
                        r.rest.insert("startedAt".into(), json!(started));
                    }
                    out.push(Delta::RowUpserted { row: r.clone() });
                }
            }
            "permission.requested" | "userInput.requested" => {
                let perm = kind == "permission.requested";
                let rid = d["requestId"].clone();
                let payload = if perm {
                    let opts: Vec<Value> = if let Some(a) = d["options"].as_array() {
                        a.iter().map(|o| json!({"optionId": o["optionId"], "label": o["name"], "kind":
                            match o["kind"].as_str() { Some("allow_once") => "allowOnce", Some("allow_always") => "allowAlways", _ => "deny" }})).collect()
                    } else {
                        vec![json!({"optionId": "allow_once", "label": "Allow once", "kind": "allowOnce"}),
                             json!({"optionId": "allow_session", "label": "Always allow in this session", "kind": "allowAlways"}),
                             json!({"optionId": "deny", "label": "Deny", "kind": "deny"})]
                    };
                    // `detail`: the tool input when the engine sends one, else its human detail string.
                    // `reason` is "title: detail" (engine convention); readers use it only when `summary` is absent.
                    let title = d["title"].as_str().unwrap_or("");
                    let reason = match d["detail"].as_str() {
                        Some(x) if !x.is_empty() => format!("{title}: {x}"),
                        _ => title.to_string(),
                    };
                    let detail = if d["input"].is_null() { d["detail"].clone() } else { d["input"].clone() };
                    let mut pl = json!({"kind": "permission", "toolCallId": d["toolCallId"], "toolName": d["toolName"],
                        "summary": d["reason"].as_str().or(d["title"].as_str()).unwrap_or(""), "detail": detail,
                        "riskLevel": d["riskLevel"].as_str().unwrap_or("medium"), "reason": reason, "options": opts});
                    // The engine's approval-preview `display` rides the permission event
                    // (engine.rs); forward it untouched so the pane can render the rich
                    // confirmation card (the CLI wire does the same, wire.rs).
                    if let Some(disp) = d.get("display").filter(|x| !x.is_null()) {
                        pl["display"] = disp.clone();
                    }
                    pl
                } else {
                    json!({"kind": "userInput", "prompt": d["prompt"].as_str().unwrap_or(""), "freeText": true})
                };
                let anchor = d["toolCallId"].as_str().and_then(|c| st.tools.get(c)).map(|r| json!(r.row_id)).unwrap_or(Value::Null);
                st.pending.push(json!({"interactionId": rid, "kind": if perm {"permission"} else {"userInput"},
                    "anchorRowId": anchor, "createdAt": ts, "payload": payload,
                    // The countdown, as the client reads it: a sibling of payload, not inside it
                    // (interactions.dart:46-50 reads raw['autoResolution'], and isSnoozed is its state).
                    // Null for a permission, which never has a clock, and for a build of the engine that
                    // does not send one - a null here is a badge with no ring, not a wrong one.
                    "autoResolution": d.get("autoResolution").cloned().unwrap_or(Value::Null)}));
                out.push(patch("pendingInteractions", Value::Array(st.pending.clone())));
            }
            "userInput.autoResolution" => {
                // A question that is already pending moved: the grace ended, it was snoozed, or the
                // workspace toggle silenced it. The item is the only place the client reads the clock
                // from, so the array is re-pushed with the refreshed map on the item that changed.
                let rid = d["requestId"].clone();
                let ar = d.get("autoResolution").cloned().unwrap_or(Value::Null);
                for item in st.pending.iter_mut().filter(|p| p["interactionId"] == rid) {
                    item["autoResolution"] = ar.clone();
                }
                out.push(patch("pendingInteractions", Value::Array(st.pending.clone())));
            }
            "permission.resolved" | "userInput.resolved" => {
                st.pending.retain(|p| p["interactionId"] != d["requestId"]);
                out.push(patch("pendingInteractions", Value::Array(st.pending.clone())));
                // Why a question ended, when the engine said so: an unanswered question is answered by its
                // own countdown (engine.rs:3633) and a client that only sees the prompt disappear cannot
                // tell that from a person submitting nothing. Null for a real answer, so a reason left
                // behind can never describe the next resolution.
                if kind == "userInput.resolved" {
                    let resolved = match d.get("reason").and_then(|r| r.as_str()) {
                        Some(reason) => json!({"interactionId": d["requestId"], "reason": reason}),
                        None => Value::Null,
                    };
                    out.push(patch("resolvedInteraction", resolved));
                }
            }
            "model.error" => {
                // The engine sends all four fields (engine.rs:1945: turnId, kind, message, retryable,
                // permanent), so nothing here is inferred. A payload without the two flags keeps the
                // retry affordance live rather than claiming the failure is final.
                let code = d["kind"].as_str().unwrap_or("failed");
                let retryable = d["retryable"].as_bool().unwrap_or(true);
                let permanent = d["permanent"].as_bool().unwrap_or(false);
                let msg = d["message"].as_str().unwrap_or("");
                let turn = d["turnId"].as_str().filter(|t| !t.is_empty()).unwrap_or(st.turn.as_str());
                // Recorded, not just published: the retry notice that follows this failure rebuilds the
                // control object, and a banner that only survives when nothing else follows is not a banner.
                st.last_error = error_info(code, retryable, permanent, turn, msg);
                out.push(control("running", true, st.last_error.clone(), &st.works, &st.api_retry, st.turn.as_str()));
            }
            "turn.completed" | "turn.interrupted" | "turn.error" => {
                // A failed turn's open text is not "complete": the partial answer is what the model
                // managed before it died, and the row says so. The banner explains why; the row must
                // not contradict it by claiming the answer finished.
                close_open(
                    st,
                    match kind {
                        "turn.interrupted" => "interrupted",
                        "turn.error" => "failed",
                        _ => "complete",
                    },
                    ts,
                    &mut out,
                );
                // A turn that ends cannot leave a tool call it never settled reporting running.
                settle_tool_rows(st, ts, &mut out);
                // engine-shaped events carry `error` as a string, CLI-wire ones as {message}
                let err_msg = d["error"].as_str().or_else(|| d["error"]["message"].as_str()).unwrap_or("").to_string();
                // A failed turn is surfaced as a banner above the input, driven by control.lastError - not as a
                // transcript row (reference: ChatErrorBanner; there is no assistant text row for a failure). `kind`
                // is the code the pane words the line from, `detail` is the raw provider body behind its Details
                // sheet, and the two flags tell it whether a retry could help. No human-facing text is built here.
                let code = d["errorKind"].as_str().unwrap_or("failed").to_string();
                let retryable = d["errorRetryable"].as_bool().unwrap_or(false);
                let permanent = d["errorPermanent"].as_bool().unwrap_or(true);
                let (phase, err) = match kind {
                    "turn.interrupted" => ("completedInterrupted", Value::Null),
                    // o126: the banner reads lastError as PaneUiError{code, message, detail, traceId}: one
                    // truncated line plus Details/Copy. message = the first line; detail = the full body only
                    // when it has more than one line (Details stays hidden for one-liners, as designed).
                    // turnId lets the pane mark the failed turn's user row and show a trace id.
                    "turn.error" => ("error", error_info(&code, retryable, permanent, &tid, &err_msg)),
                    _ => ("completedSuccess", Value::Null),
                };
                // The header learns how the turn ended and how long it took. `take()` makes this idempotent:
                // a second close for the same turn finds nothing and cannot append a duplicate row, and the
                // controller keys the end state by turnId, where a duplicate would quietly win by last write.
                // A close that arrives with no turn.started before it is a turn this bridge never
                // saw begin: a resumed session, a reconnect mid-turn. Rendering nothing leaves the
                // turn with no header at all, which the pane reads as completed - a claim of success
                // about a turn nobody watched finish. So the header is synthesized here instead, and
                // its state is the honest reading: an error code makes it failed, and with no code it
                // is completedInterrupted, because "it ended and we did not see it start" means it was
                // cut off, not that it finished cleanly. Its start is unknown, so startedAt and
                // durationMs are null - not zero, which a user would read as a fast turn, and not
                // now-minus-something, because there is no start to subtract from.
                let started = match st.turn_header.take() {
                    Some((rid, started)) => Some((rid, Some(started))),
                    None if st.phase == TurnPhase::NotStarted => {
                        let rid = st.next;
                        st.next += 1;
                        st.turns += 1;
                        Some((rid, None))
                    }
                    None => None,
                };
                st.phase = TurnPhase::Closed;
                let synthesized = matches!(started, Some((_, None)));
                // The row's own vocabulary, not the control's: the pane maps 'failed' /
                // 'completedInterrupted' / anything else, so the control's "error" phase would read
                // as a completed turn. A turn with no start cannot have completed cleanly.
                let row_state = if phase == "error" {
                    "failed"
                } else if synthesized {
                    "completedInterrupted"
                } else {
                    phase
                };
                if let Some((rid, started)) = started {
                    let dur = match started {
                        Some(s) => Some(d.get("duration").and_then(as_ms).unwrap_or_else(|| ts.saturating_sub(s))),
                        None => None,
                    };
                    let mut hdr = json!({"kind": "turnHeader", "origin": "userInput", "state": row_state, "startedAt": started, "endedAt": ts, "durationMs": dur, "turnIndex": st.turns});
                    // The turn's own changes, from the recorder that watched it write. Absent when the
                    // turn changed nothing or was never observed - see turn_file_changes.
                    if let Some(fc) = turn_file_changes(self.turn_changes.as_ref(), &sid, st.turn.as_str()) {
                        hdr["fileChanges"] = fc;
                    }
                    // A finished turn can be rewound when it changed files that are still changed and
                    // the host's snapshot store opened. The reference computes the same field from
                    // `row.fileChanges?.state === "active"` and deletes it otherwise
                    // (product-projection.ts:1332-1338); our recorder's word for "still in effect" is
                    // "applied", `FileState::Reverted` being the other. Absent rather than false: the
                    // client's guard reads `=== true`, and a false is a value to draw.
                    let in_effect = hdr["fileChanges"]["state"].as_str() == Some("applied");
                    if in_effect && self.can_rewind_files.as_ref().is_some_and(|f| f()) {
                        hdr["actions"] = json!({"canRewindFiles": true});
                    }
                    out.push(Delta::RowUpserted { row: base(rid, hdr) });
                }
                // One claim, not two: the control phase follows the header through its own
                // vocabulary ('failed' is the row's word, 'error' the control's). A turn whose
                // header says it was cut off must not leave a control phase saying it succeeded -
                // every consumer of the control phase would read that as a clean finish.
                let control_phase = if row_state == "failed" { "error" } else { row_state };
                st.works = vec![];
                st.api_retry = Value::Null;
                // The turn end is authoritative about whether a failure is current: an error end stores
                // the banner, a clean or interrupted end stores none, so nothing stale outlives it.
                st.last_error = err;
                out.push(control(control_phase, false, st.last_error.clone(), &st.works, &st.api_retry, st.turn.as_str()));
            }
            "title.updated" => {
                out.push(patch("meta", json!({"title": d["title"], "titleSource": "generated"})));
            }
            "queue.updated" => {
                // The items ARE the pending inputs: `queueItemId`, `text`, `delivery` and `order`. The
                // client's queue pane and its pending-guide list are both built from them, so sending
                // `items: []` and only the length left both permanently empty - the state existed in the
                // engine and was thrown away here.
                //
                // `delivery` is the engine's own object, `{"requested": <asked>, "admitted": <did>}`, and it is handed through
                // exactly as it arrives: the engine mints the shape and the client reads `delivery.admitted`,
                // so a bridge that flattened it to a string (or dropped `order.admissionSeq`, the only stable
                // sort key) would be a second shape for a fact that already has one. An item nothing admitted
                // carries no `delivery` key at all, and that stays absent rather than becoming null.
                //
                // Two things this deliberately does not do. It does not filter to guides: the pane shows every
                // queued input, and a caller that wants the pending guides filters on `delivery.admitted`. And
                // it does not treat a shrinking queue as "the guide was dropped" - the engine emits this event
                // when it DRAINS a guide into the turn, a few milliseconds before the guide's own row appears,
                // so the card disappearing first is expected and is not evidence of a drop. A guide that is
                // demoted rather than consumed (it carries attachments, or the turn is already being stopped)
                // stays in this list with `delivery.admitted: "queue"`, which is how the demotion is reported.
                out.push(patch("queue", json!({
                    "items": d.get("items").cloned().unwrap_or_else(|| json!([])),
                    // autoDrain comes from the engine (`!meta.auto_drain_off`) and is passed through, not invented:
                    // the client's paused banner is shown exactly when it is false, so a hardcoded true would keep
                    // a held queue looking like a draining one. The fallback keeps the previous value for an engine
                    // that does not send the key yet, rather than dropping a key the banner reads.
                    "autoDrain": d.get("autoDrain").cloned().unwrap_or_else(|| json!(true)),
                    "length": d["length"].clone(),
                })));
            }
            "todos.updated" => {
                // The plan section at the top of the pane reads `snapshot.plan.items`, and nothing wrote
                // that key: it is declared required-but-nullable in the state contract, seeded null, and
                // no state patch ever set it. The list existed the whole time - `SessionMeta.todos`,
                // emitted here as `todos.updated` - so the section was always empty on a device, and
                // every test that showed rows there was supplying a fixture.
                //
                // The shape is the client's (`_planTasks`): `content`, a status of pending / inProgress /
                // completed, and an id so a row keeps its identity when the list is re-sent. The engine
                // already speaks pending / in_progress / completed, so `in_progress` is normalised here
                // rather than making every consumer know both spellings.
                let items: Vec<Value> = d["todos"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .enumerate()
                            .filter_map(|(i, t)| {
                                let content = t["content"].as_str().map(str::trim).filter(|c| !c.is_empty())?;
                                let status = match t["status"].as_str().unwrap_or("pending") {
                                    "completed" => "completed",
                                    "in_progress" | "inProgress" => "inProgress",
                                    _ => "pending",
                                };
                                Some(json!({"id": format!("todo-{i}"), "content": content, "status": status}))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                out.push(patch("plan", json!({"items": items})));
            }
            "goal.updated" => {
                // The goal row reads `snapshot.goal` (app/lib/screens/state_session_controller.dart:1269,
                // :1305-1319): objective, status and iteration. That key is declared required-but-nullable in the
                // contract, seeded null in publisher.rs, and until now nothing ever wrote it - the goal
                // existed in SessionMeta and in the projection's `target`, and never in the key the app
                // reads. So the row drew no status for ANY goal, active ones included, from the day the
                // feature existed; every test that showed one was supplying a fixture. Same shape as the
                // plan list twenty lines above, and as session.persistError and memory.proposed.
                let status = d["status"].as_str().unwrap_or("");
                if status == "cleared" {
                    out.push(patch("goal", Value::Null));
                } else {
                    out.push(patch("goal", json!({
                        "objective": d.get("objective").cloned().unwrap_or(Value::Null),
                        "status": d.get("status").cloned().unwrap_or(Value::Null),
                        "iteration": d.get("iteration").cloned().unwrap_or(json!(0)),
                    })));
                }
            }
            "usage" => {
                // o125: the engine's per-step usage event carries the context-window fill the composer
                // ring reads (snapshot.usage.contextWindow). state.updated replaces the whole `usage`
                // key, so write the full object: window plus the session cumulative. The breakdown and
                // cache rows ride the same patch when the engine reported them; a usage event without
                // them stays without them (no zero rows, no placeholder - absent renders nothing).
                if let Some(cw) = d.get("contextWindow").filter(|v| v.is_object()) {
                    let mut u = json!({"contextWindow": cw, "cumulative": d.get("cumulative").cloned().unwrap_or_else(|| json!({}))});
                    if let Some(b) = d.get("breakdown") {
                        u["breakdown"] = b.clone();
                    }
                    if let Some(c) = d.get("cache") {
                        u["cache"] = c.clone();
                    }
                    st.usage = Some(u.clone());
                    out.push(patch("usage", u));
                }
            }
            "context.estimate" => {
                // A compaction rewrote the view, so the fill the provider last billed no longer describes
                // it. Replace the count and keep everything else the usage object carried, and say where
                // the number came from: an estimate must never be readable as a provider count.
                let used = d.get("usedTokens").and_then(Value::as_u64).unwrap_or(0);
                let max = d.get("maxTokens").and_then(Value::as_u64).unwrap_or(0);
                let mut u = st.usage.clone().unwrap_or_else(|| json!({"contextWindow": Value::Null, "cumulative": json!({})}));
                u["contextWindow"] = json!({"usedTokens": used, "maxTokens": max, "autoCompactThresholdTokens": Value::Null, "source": "estimate"});
                st.usage = Some(u.clone());
                out.push(patch("usage", u));
            }
            // `snapshot.subagents` (see `Subagents`). Each arm moves the block at most once per
            // event and only when the projection actually changed, so a repeated progress poll
            // cannot bump a revision a client would read as movement.
            "subagent.started" => {
                if st.sub.started(&d, ts) {
                    st.sub.revision += 1;
                    out.push(patch("subagents", st.sub.block()));
                }
            }
            "subagent.progress" => {
                if st.sub.progress(&d) {
                    st.sub.revision += 1;
                    out.push(patch("subagents", st.sub.block()));
                }
            }
            "subagent.finished" => {
                if st.sub.finished(&d) {
                    st.sub.revision += 1;
                    out.push(patch("subagents", st.sub.block()));
                }
            }
            _ => {}
        }
        if out.is_empty() {
            None
        } else {
            Some((sid, vec![out]))
        }
    }

    /// Map a `session/telemetry` fact. `hookInvocation` becomes a conversation row; `model.request.status`
    /// stays a host push for the debug panel and additionally feeds the retry line, which is the one piece
    /// of it the user sees (see `map_request_status`).
    pub fn map_fact(&self, sid: &str, fact: &Value, publisher_next_row: u64) -> Option<Vec<Vec<Delta>>> {
        if fact["kind"] == "model.request.status" {
            return self.map_request_status(sid, fact);
        }
        if fact["kind"] != "hookInvocation" {
            return None;
        }
        let name = fact["hookEventName"].as_str()?;
        let lane = match name {
            "PreToolUse" => "toolBefore",
            "PostToolUse" | "PostToolUseFailure" => "toolAfter",
            "SessionStart" | "UserPromptSubmit" | "PermissionRequest" | "Stop" => "assistantWork",
            _ => return None,
        };
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.to_string()).or_default();
        if st.next < publisher_next_row {
            st.next = publisher_next_row;
        }
        let rid = st.next;
        st.next += 1;
        let mut o = json!({"rowId": rid, "entityId": format!("e{rid}"), "turnId": if st.turn.is_empty() { "t0" } else { st.turn.as_str() },
            "createdAt": fact["startedAt"], "createdAtSeq": rid, "kind": "hookInvocation",
            "hookInvocationId": fact["hookInvocationId"], "hookEventName": name, "hookCount": 1,
            "state": fact["state"], "startedAt": fact["startedAt"], "endedAt": fact["endedAt"],
            "durationMs": fact["durationMs"], "lane": lane, "executions": []});
        if let Some(a) = fact["anchorToolCallId"].as_str() {
            o["anchorToolCallId"] = json!(a);
        }
        Some(vec![vec![Delta::RowAppended { row: row(o) }]])
    }

    /// `model.request.status` -> the retry line, following the reference's rule
    /// (`zcodeApiRetryFromModelNetworkStatusPayload`, packages/shared/src/zcode-api-retry-status.ts:39):
    /// a first attempt and a finished or non-retryable-failed request clear the notice, while a later attempt
    /// starting and a retryable failure leave it up. A notice that is cleared by the request that follows it
    /// is the defect this rule exists for: the line says "retrying" and disappears the moment the retry runs.
    fn map_request_status(&self, sid: &str, fact: &Value) -> Option<Vec<Vec<Delta>>> {
        let status = fact["status"].as_str()?;
        // Absent attempt reads as the first one: a fact that cannot say is not evidence of a retry.
        let attempt = fact["attempt"].as_u64().unwrap_or(1);
        let clears = match status {
            "model_request_started" => attempt <= 1,
            "model_request_completed" => true,
            "model_request_failed" => fact["retryable"].as_bool() != Some(true),
            _ => return None,
        };
        if !clears {
            return None;
        }
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.to_string()).or_default();
        if st.api_retry.is_null() {
            return None;
        }
        st.api_retry = Value::Null;
        let turn = st.turn.clone();
        Some(vec![vec![control("running", true, st.last_error.clone(), &st.works, &Value::Null, turn.as_str())]])
    }

    /// Engine `projection.backgroundJobs` -> v4 `backgroundWorks` state patch.
    pub fn background_patch(&self, sid: &str, jobs: &Value) -> Option<Vec<Vec<Delta>>> {
        let list: Vec<Value> = jobs
            .as_array()?
            .iter()
            .filter_map(|j| {
                let status = match j["status"].as_str()? {
                    "running" => "running",
                    "completed" => "resultPending",
                    "cancelled" | "canceled" => "cancelled",
                    _ => "failed",
                };
                let kind = match j["taskKind"].as_str().unwrap_or("bash") {
                    "subagent" => "subagent",
                    "workflow" => "workflow",
                    _ => "bash",
                };
                let mut w = json!({"workId": j["taskId"], "kind": kind,
                    "title": bg_task_title(&j),
                    "status": status, "startedAt": j["startedAt"], "cancellable": j["cancellable"] == true && status == "running",
                    "anchorRowId": Value::Null});
                // The engine stamps a finished background job with `completedAt` (engine.rs: TaskOutput
                // result, TaskStop, and the lost-on-restart sweep). Reading only `endedAt` left every
                // finished work rendering with no end time; `endedAt` stays as the fallback name.
                if let Some(e) = j.get("completedAt").or_else(|| j.get("endedAt")).filter(|v| v.is_number()) {
                    w["endedAt"] = e.clone();
                }
                Some(w)
            })
            .collect();
        let mut g = crate::lock_recover(&self.s);
        let st = g.entry(sid.to_string()).or_default();
        if st.bg == list {
            return None;
        }
        st.bg = list.clone();
        Some(vec![vec![patch("backgroundWorks", Value::Array(list))]])
    }

    /// Forget a closed session's bookkeeping.
    pub fn forget(&self, sid: &str) {
        crate::lock_recover(&self.s).remove(sid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(t: &str, seq: u64, p: Value) -> Value {
        json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": 5, "type": t, "payload": p}})
    }
    fn run(b: &V4Bridge, v: Value) -> Vec<Delta> {
        b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default()
    }
    fn delta(t: &str) -> Value {
        json!({"kind": "text_delta", "delta": t, "done": false})
    }

    fn control_of(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x {
            Delta::StateUpdated { patch } => patch.get("control").cloned(),
            _ => None,
        })
    }

    /// A retry that waits five minutes must be visible while it waits, and gone once the next attempt
    /// answers: the announcement rides the control object, the first path the reference reads for it.
    #[test]
    fn a_retry_is_published_in_control_and_cleared_by_the_next_content() {
        let b = V4Bridge::default();
        let d = run(&b, ev("model.retry", 1, json!({"turnId": "t1", "delayMs": 180000, "nextAttempt": 2, "reason": "rate limited: {}", "statusCode": null, "retryAfterMs": 180000, "maxAttempts": 11})));
        let c = control_of(&d).expect("a control patch carries the retry");
        assert_eq!(c["apiRetry"]["delayMs"], json!(180000), "{c}");
        assert_eq!(c["apiRetry"]["nextAttempt"], json!(2), "{c}");
        assert_eq!(c["apiRetry"]["retryAfterMs"], json!(180000), "{c}");
        assert!(c["apiRetry"].get("statusCode").is_none(), "absent, not null: {c}");
        assert_eq!(c["apiRetry"]["maxAttempts"], json!(11), "the denominator the line divides by survives the bridge's key list: {c}");
        assert_eq!(c["turnId"], json!("t1"), "the control object names the turn the retry belongs to: {c}");
        assert_eq!(c["apiRetry"]["turnId"], json!("t1"), "and the notice itself carries it: {c}");
        let d = run(&b, ev("model.streaming", 2, json!({"kind": "text_delta", "delta": "hi", "done": false})));
        let c = control_of(&d).expect("content clears the notice");
        assert!(c["apiRetry"].is_null(), "the wait is over, the notice goes: {c}");
    }
    #[test]
    fn a_retry_notice_names_both_attempts_and_survives_the_retry_it_announced() {
        let b = V4Bridge::default();
        let d = run(&b, ev("model.retry", 1, json!({"turnId": "t1", "attempt": 1, "delayMs": 2000, "nextAttempt": 2, "reason": "503", "statusCode": 503, "retryAfterMs": null, "maxAttempts": 11})));
        let c = control_of(&d).expect("the retry rides the control object");
        assert_eq!((c["apiRetry"]["attempt"].clone(), c["apiRetry"]["nextAttempt"].clone()), (json!(1), json!(2)), "the attempt that failed beside the one the wait leads to: {c}");
        assert_eq!(c["apiRetry"]["maxAttempts"], json!(11), "{c}");
        // The retry starting is not the retry finishing: the notice stays up until the model makes progress.
        assert!(b.map_fact("s1", &json!({"kind": "model.request.status", "status": "model_request_started", "attempt": 2}), 3).is_none(), "a second attempt starting leaves the line up");
        let d = b.map_fact("s1", &json!({"kind": "model.request.status", "status": "model_request_completed", "attempt": 2}), 3).expect("the finished request clears it");
        let flat: Vec<Delta> = d.into_iter().flatten().collect();
        assert!(control_of(&flat).expect("a control patch")["apiRetry"].is_null(), "the wait is over");
    }

    #[test]
    fn a_first_attempt_and_a_final_failure_clear_the_notice_but_a_retryable_one_keeps_it() {
        let b = V4Bridge::default();
        run(&b, ev("model.retry", 1, json!({"turnId": "t1", "attempt": 1, "delayMs": 2000, "nextAttempt": 2, "reason": "503", "statusCode": 503, "maxAttempts": 11})));
        assert!(b.map_fact("s1", &json!({"kind": "model.request.status", "status": "model_request_failed", "attempt": 2, "retryable": true}), 3).is_none(), "a retryable failure is the retry continuing, not its end");
        let d = b.map_fact("s1", &json!({"kind": "model.request.status", "status": "model_request_started", "attempt": 1}), 3).expect("a fresh first attempt clears a stale notice");
        let flat: Vec<Delta> = d.into_iter().flatten().collect();
        assert!(control_of(&flat).expect("a control patch")["apiRetry"].is_null(), "a first attempt has no wait to show");
        // and a non-retryable failure ends it too, from a notice set again
        run(&b, ev("model.retry", 4, json!({"turnId": "t2", "attempt": 1, "delayMs": 2000, "nextAttempt": 2, "reason": "503", "statusCode": 503, "maxAttempts": 11})));
        let d = b.map_fact("s1", &json!({"kind": "model.request.status", "status": "model_request_failed", "attempt": 2, "retryable": false}), 5).expect("a final failure clears it");
        let flat: Vec<Delta> = d.into_iter().flatten().collect();
        assert!(control_of(&flat).expect("a control patch")["apiRetry"].is_null(), "nothing is being retried any more");
    }

    fn failed_tool_row(b: &V4Bridge, result: Value) -> Value {
        run(b, ev("model.streaming", 1, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "bash", "input": {"command": "make"}})));
        let c = run(b, ev("tool.result", 2, json!({"toolCallId": "c1", "result": result})));
        c.iter()
            .find_map(|d| match d {
                Delta::RowUpserted { row } if row.rest.get("toolCallId").and_then(Value::as_str) == Some("c1") => Some(Value::Object(row.rest.clone())),
                _ => None,
            })
            .expect("the tool row is updated by its result")
    }

    #[test]
    fn a_refusal_carries_the_engines_code_onto_the_row() {
        // The engine stamps the code on the refusals it produced; the bridge copies it and never
        // reads it out of the sentence.
        let b = V4Bridge::new();
        let row = failed_tool_row(&b, json!({"success": false, "content": "Permission denied: no answer", "errorCode": "permission.timeout"}));
        assert_eq!(row["status"], "error");
        assert_eq!(row["error"]["code"], "permission.timeout", "{row:?}");
        assert_eq!(row["error"]["message"], "Permission denied: no answer");
    }

    #[test]
    fn a_command_that_exited_non_zero_is_not_an_error_row() {
        // `mkdir -p /tmp/x && echo ok` on a phone: the command ran, exited 1, and the tool result
        // carries the code in meta. That is a normal row with "Exit code 1" in front of its text,
        // not a red failure - the model is still told the call failed through the engine's own
        // isError, which this layer never sees. timed_out and cancelled are the tool failing.
        let b = V4Bridge::new();
        let row = failed_tool_row(&b, json!({"success": false, "content": "mkdir: /tmp/x: Read-only file system\n[exit code 1]",
            "meta": {"status": "failed", "exitCode": 1, "stdout": ""}}));
        assert_eq!(row["status"], "success", "{row:?}");
        assert!(row.get("error").is_none(), "no error object on a command that ran: {row:?}");
        assert_eq!(row["output"]["text"], "mkdir: /tmp/x: Read-only file system\n[exit code 1]", "{row:?}");

        let timed = failed_tool_row(&b, json!({"success": false, "content": "[command timed out after 120000ms and was killed]",
            "meta": {"status": "timed_out", "exitCode": null}}));
        assert_eq!(timed["status"], "error", "a timeout is the tool failing: {timed:?}");
        assert_eq!(timed["error"]["code"], "tool.failed", "{timed:?}");

        let killed = failed_tool_row(&b, json!({"success": false, "content": "[command cancelled]",
            "meta": {"status": "cancelled", "exitCode": null}}));
        assert_eq!(killed["status"], "error", "a cancel is the tool failing: {killed:?}");
    }

    #[test]
    fn a_failure_without_a_code_keeps_the_generic_one() {
        // The fallback is what every older engine gets: an absent key must produce today's row, not
        // a null code and not a missing error object.
        let b = V4Bridge::new();
        let row = failed_tool_row(&b, json!({"success": false, "content": "boom"}));
        assert_eq!(row["error"]["code"], "tool.failed", "{row:?}");
        assert_eq!(row["error"]["message"], "boom");
    }

    #[test]
    fn streams_text_into_one_row() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        let a = run(&b, ev("model.streaming", 2, delta("he")));
        // turn.started already appended the turnHeader and the userInput row, so the ids below
        // it shifted; assert the delta targets the row this event appended rather than a literal.
        let opened = match &a[0] {
            Delta::RowAppended { row } => row.row_id,
            other => panic!("first delta is not the row append: {other:?}"),
        };
        assert_eq!(a.len(), 2, "{a:?}");
        assert!(matches!(a[1], Delta::RowDelta { row_id, .. } if row_id == opened), "{a:?}");
        let c = run(&b, ev("model.streaming", 3, delta("llo")));
        assert_eq!(c.len(), 1);
    }
    #[test]
    fn repeated_tool_call_upserts_instead_of_appending() {
        let b = V4Bridge::new();
        let a = run(&b, ev("model.streaming", 1, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "write", "input": {"a": 1}})));
        assert!(a.iter().any(|d| matches!(d, Delta::RowAppended { .. })), "first call appends: {a:?}");
        let r = run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "write", "input": {"a": 1}})));
        assert!(r.iter().all(|d| !matches!(d, Delta::RowAppended { .. })), "no second row for one call: {r:?}");
        assert!(r.iter().any(|d| matches!(d, Delta::RowUpserted { row } if row.rest["toolCallId"] == "c1")), "known id upserts: {r:?}");
    }

    #[test]
    fn a_turn_that_ends_settles_the_tool_rows_it_leaves_running() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "go"})));
        run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "bash", "input": {"command": "make"}})));
        // no tool.result ever arrives: the turn is cut off mid-call.
        let c = run(&b, ev("turn.interrupted", 3, json!({})));
        let row = c
            .iter()
            .find_map(|d| match d {
                Delta::RowUpserted { row } if row.rest.get("toolCallId").and_then(Value::as_str) == Some("c1") => Some(row.clone()),
                _ => None,
            })
            .expect("the unsettled tool row is settled on close");
        assert_eq!(row.rest.get("status").and_then(Value::as_str), Some("cancelled"),
            "a turn that ended cannot leave a row running: {c:?}");
        assert_eq!(row.rest.get("endedAt").and_then(Value::as_u64), Some(5),
            "the close timestamp is the row's end: {c:?}");
    }

    #[test]
    fn a_turn_that_ends_leaves_a_row_waiting_on_the_user_alone() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "go"})));
        run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "bash", "input": {"command": "rm -rf build"}})));
        let p = run(&b, ev("permission.requested", 3, json!({"requestId": "r1", "toolCallId": "c1", "toolName": "bash",
            "title": "Run a command", "reason": "writes outside the workspace", "riskLevel": "high"})));
        assert!(
            p.iter().any(|d| matches!(d, Delta::StateUpdated { patch }
                if patch.get("pendingInteractions").and_then(|v| v.get(0)).map(|i| &i["interactionId"]) == Some(&json!("r1")))),
            "the prompt is on the wire: {p:?}"
        );
        let c = run(&b, ev("turn.interrupted", 4, json!({})));
        let settled = c.iter().any(|d| matches!(d, Delta::RowUpserted { row }
            if row.rest.get("toolCallId").and_then(Value::as_str) == Some("c1")
                && row.rest.get("status").and_then(Value::as_str) == Some("cancelled")));
        assert!(!settled, "a row the user still has to act on is not settled: {c:?}");
    }

    fn header_rows(ds: &[Delta]) -> Vec<Row> {
        ds.iter()
            .filter_map(|d| match d {
                Delta::RowUpserted { row } if row.kind == crate::frame::RowKind::TurnHeader => Some(row.clone()),
                _ => None,
            })
            .collect()
    }
    fn force_phase(b: &V4Bridge, phase: TurnPhase, drop_header: bool) {
        let mut g = b.s.lock().unwrap_or_else(|e| e.into_inner());
        let st = g.get_mut("s1").expect("session");
        st.phase = phase;
        if drop_header {
            st.turn_header = None;
        }
    }

    // Case 1: the ordinary turn. Start, close, one header row upserted with both ends.
    #[test]
    fn a_normal_turn_upserts_the_header_it_opened() {
        let b = V4Bridge::new();
        let opened = run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        assert!(opened.iter().any(|d| matches!(d, Delta::RowAppended { row } if row.kind == crate::frame::RowKind::TurnHeader)));
        let c = run(&b, ev("turn.completed", 2, json!({})));
        let h = header_rows(&c);
        assert_eq!(h.len(), 1, "one header, upserted: {c:?}");
        assert_eq!(h[0].rest["state"], "completedSuccess");
        assert_eq!(h[0].rest["startedAt"], 5);
        assert_eq!(h[0].rest["endedAt"], 5);
    }

    // Case 2: a close that finds a header takes it, even if the bridge did not record the start.
    // The header is evidence; it is neither discarded nor synthesized over.
    #[test]
    fn a_close_with_a_header_upserts_it_even_when_the_start_was_not_recorded() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        force_phase(&b, TurnPhase::NotStarted, false);
        let c = run(&b, ev("turn.completed", 2, json!({})));
        let h = header_rows(&c);
        assert_eq!(h.len(), 1, "the header it holds is the one it writes: {c:?}");
        assert_eq!(h[0].rest["state"], "completedSuccess", "a recorded start is a clean turn: {c:?}");
        assert_eq!(h[0].rest["startedAt"], 5, "the recorded start is kept: {c:?}");
        assert_eq!(h[0].rest["durationMs"], 0, "and its duration is measured from it: {c:?}");
    }

    // Case 3: a start with no header is unreachable by construction, and the test that it invents
    // nothing is the point of the case.
    #[test]
    fn a_close_with_a_start_but_no_header_invents_no_row() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        force_phase(&b, TurnPhase::Started, true);
        let c = run(&b, ev("turn.completed", 2, json!({})));
        assert!(header_rows(&c).is_empty(), "no header is invented: {c:?}");
    }

    // Case 4: no start, and the close carries an error code -> failed, and the timing is unknown
    // rather than zero.
    #[test]
    fn a_close_with_no_start_and_an_error_is_failed_with_unknown_timing() {
        let b = V4Bridge::new();
        let c = run(&b, ev("turn.error", 1, json!({"errorKind": "provider_error", "error": "boom"})));
        let h = header_rows(&c);
        assert_eq!(h.len(), 1, "a header is synthesized: {c:?}");
        assert_eq!(h[0].rest["state"], "failed");
        assert!(h[0].rest["startedAt"].is_null(), "no start to report: {c:?}");
        assert!(h[0].rest["durationMs"].is_null(), "unknown is null, never zero: {c:?}");
        assert_eq!(h[0].rest["endedAt"], 5, "the end is known: {c:?}");
    }

    // Case 5: no start and no error -> interrupted, because "it ended and we did not see it start"
    // is not a clean finish.
    #[test]
    fn a_close_with_no_start_and_no_error_is_interrupted_with_unknown_timing() {
        let b = V4Bridge::new();
        let c = run(&b, ev("turn.completed", 1, json!({"resultType": "success"})));
        let h = header_rows(&c);
        assert_eq!(h.len(), 1, "a header is synthesized: {c:?}");
        assert_eq!(h[0].rest["state"], "completedInterrupted", "a success claim needs a start: {c:?}");
        assert!(h[0].rest["startedAt"].is_null(), "{c:?}");
        assert!(h[0].rest["durationMs"].is_null(), "{c:?}");
    }

    // The two surfaces say the same thing, for every terminal case. A test per surface would let
    // them drift apart again; this one compares them.
    #[test]
    fn the_header_and_the_control_phase_agree_on_how_a_turn_ended() {
        fn pair(ds: &[Delta]) -> (String, String) {
            let h = header_rows(ds).first().map(|r| r.rest["state"].as_str().unwrap_or("").to_string())
                .unwrap_or_default();
            let c = ds.iter().find_map(|d| match d {
                Delta::StateUpdated { patch } if patch.get("control").is_some() => {
                    patch["control"]["phase"].as_str().map(str::to_string)
                }
                _ => None,
            }).unwrap_or_default();
            (h, c)
        }
        // normal success
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        assert_eq!(pair(&run(&b, ev("turn.completed", 2, json!({})))), ("completedSuccess".into(), "completedSuccess".into()));
        // normal error
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        assert_eq!(pair(&run(&b, ev("turn.error", 2, json!({"error": "boom"})))), ("failed".into(), "error".into()));
        // no start, error
        let b = V4Bridge::new();
        assert_eq!(pair(&run(&b, ev("turn.error", 1, json!({"error": "boom"})))), ("failed".into(), "error".into()));
        // no start, no error: the close kind says success, both surfaces say it was cut off
        let b = V4Bridge::new();
        assert_eq!(pair(&run(&b, ev("turn.completed", 1, json!({})))), ("completedInterrupted".into(), "completedInterrupted".into()));
    }

    // Case 6: the second close of a turn that did start appends nothing - the per-turn phase is
    // what keeps the synthesis from firing again.
    #[test]
    fn a_second_close_of_a_normal_turn_appends_nothing() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        let first = run(&b, ev("turn.completed", 2, json!({})));
        assert_eq!(header_rows(&first).len(), 1, "{first:?}");
        let second = run(&b, ev("turn.completed", 3, json!({})));
        assert!(header_rows(&second).is_empty(), "a repeated close adds no row: {second:?}");
    }

    #[test]
    fn interleaved_reasoning_and_text_get_separate_ordered_rows() {
        let b = V4Bridge::new();
        run(&b, ev("model.streaming", 1, json!({"kind": "reasoning_delta", "delta": "think"})));
        let t = run(&b, ev("model.streaming", 2, delta("answer")));
        assert!(t.iter().any(|d| matches!(d, Delta::RowUpserted { row } if row.kind == crate::frame::RowKind::Reasoning && row.rest["state"] == "complete")),
            "text closes the open reasoning row: {t:?}");
        assert!(t.iter().any(|d| matches!(d, Delta::RowAppended { row } if row.kind == crate::frame::RowKind::AssistantText)), "text row appended: {t:?}");
        let r2 = run(&b, ev("model.streaming", 3, json!({"kind": "reasoning_delta", "delta": "more"})));
        assert!(r2.iter().any(|d| matches!(d, Delta::RowUpserted { row } if row.kind == crate::frame::RowKind::AssistantText && row.rest["state"] == "complete")),
            "resumed reasoning closes the text row: {r2:?}");
        assert!(r2.iter().any(|d| matches!(d, Delta::RowAppended { row } if row.kind == crate::frame::RowKind::Reasoning)),
            "second reasoning opens a NEW row below the text: {r2:?}");
        assert!(r2.iter().all(|d| !matches!(d, Delta::RowDelta { row_id: 1, .. })),
            "nothing folds back into the first reasoning row: {r2:?}");
    }

    #[test]
    fn a_different_tool_call_id_still_appends() {
        let b = V4Bridge::new();
        run(&b, ev("model.streaming", 1, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "write", "input": {"a": 1}})));
        let r = run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c2", "toolName": "write", "input": {"a": 2}})));
        assert!(r.iter().any(|d| matches!(d, Delta::RowAppended { row } if row.rest["toolCallId"] == "c2")),
            "a distinct call is its own row: {r:?}");
    }

    #[test]
    fn text_then_reasoning_then_text_also_gets_ordered_rows() {
        let b = V4Bridge::new();
        run(&b, ev("model.streaming", 1, delta("answer")));
        let r = run(&b, ev("model.streaming", 2, json!({"kind": "reasoning_delta", "delta": "think"})));
        assert!(r.iter().any(|d| matches!(d, Delta::RowUpserted { row } if row.kind == crate::frame::RowKind::AssistantText && row.rest["state"] == "complete")),
            "reasoning closes the open text row: {r:?}");
        let t2 = run(&b, ev("model.streaming", 3, delta("more")));
        assert!(t2.iter().any(|d| matches!(d, Delta::RowAppended { row } if row.kind == crate::frame::RowKind::AssistantText)),
            "second text opens a NEW row: {t2:?}");
        assert!(t2.iter().all(|d| !matches!(d, Delta::RowDelta { row_id: 1, .. })),
            "nothing folds back into the first text row: {t2:?}");
    }

    #[test]
    fn tool_arguments_stream_into_one_call_row() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        let s = run(&b, ev("model.streaming", 2, json!({"kind": "tool_input_start", "toolCallId": "c1", "toolName": "write"})));
        let rid = match &s[0] {
            Delta::RowAppended { row } => {
                assert_eq!(row.kind, crate::frame::RowKind::ToolCall);
                assert_eq!(row.rest.get("inputText").and_then(Value::as_str), Some(""), "nothing streamed yet");
                assert_eq!(row.rest.get("status").and_then(Value::as_str), Some("running"));
                row.row_id
            }
            x => panic!("{x:?}"),
        };
        let d1 = run(&b, ev("model.streaming", 3, json!({"kind": "tool_input_delta", "toolCallId": "c1", "delta": "{\"a\":"})));
        assert!(matches!(&d1[0], Delta::RowDelta { row_id, path: StreamPath::InputText, append } if *row_id == rid && append == "{\"a\":"), "{d1:?}");
        run(&b, ev("model.streaming", 4, json!({"kind": "tool_input_delta", "toolCallId": "c1", "delta": "1}"})));
        let c = run(&b, ev("model.streaming", 5, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "write", "input": {"a": 1}})));
        assert_eq!(c.len(), 1);
        match &c[0] {
            Delta::RowUpserted { row } => {
                assert_eq!(row.row_id, rid, "the streamed row, not a new one");
                assert_eq!(row.rest["inputText"], "{\"a\":1}", "the parsed input replaces the preview");
            }
            x => panic!("{x:?}"),
        }
    }

    fn tool_row_status(ds: &[Delta]) -> Option<String> {
        ds.iter().find_map(|d| match d {
            Delta::RowUpserted { row } if row.kind == crate::frame::RowKind::ToolCall => {
                row.rest.get("status").and_then(Value::as_str).map(str::to_string)
            }
            _ => None,
        })
    }

    // A tool that reports "nothing changed yet" must not render as a success: the user would read
    // that the change was made. The flag is structured and the status is derived from it here.
    #[test]
    fn a_result_that_changed_nothing_yet_comes_out_pending() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "go"})));
        run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "ManageProviders", "input": {}})));
        let r = run(&b, ev("tool.updated", 3, json!({"kind": "result", "toolCallId": "c1",
            "result": {"success": true, "content": "saved", "meta": {"pending_approval": true}}})));
        assert_eq!(tool_row_status(&r).as_deref(), Some("pendingApproval"), "{r:?}");
    }

    // The same sentence in the body, with no flag, is a success. This is the case that fails if
    // anyone ever derives the status by sniffing the text instead of reading meta.
    #[test]
    fn a_plain_ok_result_is_not_pending_even_when_its_text_says_pending() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "go"})));
        run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "ManageProviders", "input": {}})));
        let r = run(&b, ev("tool.updated", 3, json!({"kind": "result", "toolCallId": "c1",
            "result": {"success": true, "content": "PENDING: nothing changed yet; tell the user to approve it in the app."}})));
        assert_eq!(tool_row_status(&r).as_deref(), Some("success"), "{r:?}");
    }

    #[test]
    fn a_call_that_never_streamed_still_appends_one_row() {
        let b = V4Bridge::new();
        run(&b, ev("turn.started", 1, json!({"input": "hi"})));
        let c = run(&b, ev("model.streaming", 2, json!({"kind": "tool_call", "toolCallId": "c2", "toolName": "read", "input": {"p": 1}})));
        assert!(matches!(&c[0], Delta::RowAppended { row } if row.rest["inputText"] == "{\"p\":1}"), "{c:?}");
    }

    #[test]
    fn tool_lifecycle_and_interaction() {
        let b = V4Bridge::new();
        run(&b, ev("model.streaming", 1, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "write", "input": {"a": 1}})));
        let r = run(&b, ev("tool.updated", 2, json!({"kind": "result", "toolCallId": "c1", "result": {"success": false, "content": "boom"}})));
        match &r[0] {
            Delta::RowUpserted { row } => {
                assert_eq!(row.rest["status"], "error");
                assert_eq!(row.rest["output"]["text"], "boom");
            }
            x => panic!("{x:?}"),
        }
        let p = run(&b, ev("permission.requested", 3, json!({"requestId": "perm-1", "toolName": "write"})));
        assert_eq!(p.len(), 1);
        // the engine's approval-preview display reaches the pane payload untouched
        let disp = json!({"title": "Write file", "diff": {"path": "/w/a.txt"}});
        let p2 = run(&b, ev("permission.requested", 4, json!({"requestId": "perm-2", "toolName": "write", "display": disp})));
        let p2_pending = match &p2[0] { Delta::StateUpdated { patch } => patch["pendingInteractions"].clone(), x => panic!("{x:?}") };
        assert_eq!(p2_pending[1]["payload"]["display"], disp);
        let p3 = run(&b, ev("permission.requested", 5, json!({"requestId": "perm-3", "toolName": "write", "display": Value::Null})));
        let p3_pending = match &p3[0] { Delta::StateUpdated { patch } => patch["pendingInteractions"].clone(), x => panic!("{x:?}") };
        assert!(p3_pending[2]["payload"].get("display").is_none());
        run(&b, ev("permission.resolved", 6, json!({"requestId": "perm-2"})));
        run(&b, ev("permission.resolved", 7, json!({"requestId": "perm-3"})));
        let q = run(&b, ev("permission.resolved", 4, json!({"requestId": "perm-1"})));
        assert!(matches!(&q[0], Delta::StateUpdated { patch } if patch["pendingInteractions"] == json!([])));
        let e = run(&b, ev("turn.completed", 5, json!({})));
        // This session never saw a turn.started, so the close now also synthesizes a turnHeader
        // (a turn nobody watched begin cannot be reported as a clean finish); the claim here is
        // about the control phase, so it is found rather than assumed first.
        // This session never saw a turn.started, so the close is a turn nobody watched begin and
        // both surfaces say so: the control phase is completedInterrupted, not completedSuccess.
        assert!(e.iter().any(|d| matches!(d, Delta::StateUpdated { patch } if patch["control"]["phase"] == "completedInterrupted")), "{e:?}");
    }
    #[test]
    fn running_control_carries_active_works_and_stop_flips_phase() {
        let b = V4Bridge::new();
        // wire-shaped turn.started (turnId on the envelope, as wire.rs emits it)
        let v = json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 5, "turnId": "turn-1", "type": "turn.started", "payload": {"input": "hi"}}});
        let d = run(&b, v);
        let works = d.iter().find_map(|x| match x {
            Delta::StateUpdated { patch } if patch["control"]["phase"] == "running" => Some(patch["control"]["activeWorks"].clone()),
            _ => None,
        });
        assert_eq!(works.as_ref().and_then(|w| w[0].get("foregroundExecutionId").cloned()), Some(json!("turn-1")), "{works:?}");
        // a stop lands as turn.completed with resultType "cancelled": phase must leave "running"
        let e = run(&b, ev("turn.completed", 2, json!({"resultType": "cancelled"})));
        let (phase, works) = e.iter().find_map(|x| match x {
            Delta::StateUpdated { patch } if patch["control"].is_object() => Some((patch["control"]["phase"].clone(), patch["control"]["activeWorks"].clone())),
            _ => None,
        }).expect("control delta");
        assert_eq!(phase, json!("completedInterrupted"));
        assert_eq!(works, json!([]));
        // plain completion still maps to completedSuccess
        let b2 = V4Bridge::new();
        run(&b2, json!({"sessionId": "s1", "event": {"seq": 1, "timestamp": 5, "turnId": "turn-9", "type": "turn.started", "payload": {"input": "hi"}}}));
        let e2 = run(&b2, ev("turn.completed", 2, json!({"resultType": "success"})));
        assert!(e2.iter().any(|x| matches!(x, Delta::StateUpdated { patch } if patch["control"]["phase"] == "completedSuccess")));
    }
    #[test]
    fn skips_echo_of_v4_send_text() {
        let b = V4Bridge::new();
        let v = ev("turn.started", 1, json!({"input": "hi"}));
        // turn.started appends the turnHeader and patches control whether or not the input
        // echoes back, so the echo only decides whether the userInput row is there as well.
        assert_eq!(b.map(&v, 2, Some("hi")).unwrap().1[0].len(), 2);
        assert_eq!(b.map(&v, 2, Some("other")).unwrap().1[0].len(), 3);
    }
    #[test]
    fn hook_fact_and_background_patch() {
        let b = V4Bridge::new();
        let f = json!({"kind": "hookInvocation", "hookInvocationId": "h1", "hookEventName": "PreToolUse", "state": "completed", "startedAt": 1, "endedAt": 2, "durationMs": 1, "anchorToolCallId": "c1"});
        let d = b.map_fact("s1", &f, 3).unwrap();
        assert!(matches!(&d[0][0], Delta::RowAppended { row } if row.row_id == 3 && row.rest["lane"] == "toolBefore"));
        assert!(b.map_fact("s1", &json!({"kind": "model.request.status"}), 1).is_none());
        let jobs = json!([{"taskId": "b1", "taskKind": "bash", "command": "sleep", "status": "running", "cancellable": true, "startedAt": 5}]);
        let p = b.background_patch("s1", &jobs).unwrap();
        assert!(matches!(&p[0][0], Delta::StateUpdated { patch } if patch["backgroundWorks"][0]["workId"] == "b1" && patch["backgroundWorks"][0]["status"] == "running"));
        assert!(b.background_patch("s1", &jobs).is_none());
    }

    #[test]
    fn background_patch_reaches_the_end_time_the_engine_writes() {
        let b = V4Bridge::new();
        let entry = |p: Vec<Vec<Delta>>| match &p[0][0] {
            Delta::StateUpdated { patch } => patch["backgroundWorks"][0].clone(),
            x => panic!("{x:?}"),
        };
        let job = |extra: Value| {
            let mut j = json!({"taskId": "b1", "taskKind": "bash", "command": "make", "status": "completed",
                "cancellable": false, "startedAt": 5});
            for (k, v) in extra.as_object().unwrap() {
                j[k] = v.clone();
            }
            json!([j])
        };
        // the engine's own key
        let w = entry(b.background_patch("s1", &job(json!({"completedAt": 900}))).unwrap());
        assert_eq!(w["endedAt"], 900, "{w}");
        assert_eq!(w["status"], "resultPending");
        // still accepts the other name, and a fresh bridge sees a change when only the end lands
        let w = entry(b.background_patch("s2", &job(json!({"endedAt": 901}))).unwrap());
        assert_eq!(w["endedAt"], 901, "{w}");
        // a non-numeric stamp is not an end time
        let w = entry(b.background_patch("s3", &job(json!({"completedAt": "later"}))).unwrap());
        assert!(w.get("endedAt").is_none(), "{w}");
        // nothing to stamp: the key stays absent, not null
        let w = entry(b.background_patch("s4", &job(json!({}))).unwrap());
        assert!(w.get("endedAt").is_none(), "{w}");
    }

    #[test]
    fn row_ids_follow_publisher() {
        let b = V4Bridge::new();
        let r = b.map(&ev("model.streaming", 1, delta("x")), 7, None).unwrap();
        assert!(matches!(&r.1[0][0], Delta::RowAppended { row } if row.row_id == 7));
    }

    fn ev_ts(t: &str, seq: u64, ts: u64, p: Value) -> Value {
        json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": ts, "type": t, "payload": p}})
    }

    #[test]
    fn reasoning_close_stamps_duration_ms() {
        let b = V4Bridge::new();
        run(&b, ev_ts("turn.started", 1, 1000, json!({"input": "hi"})));
        let a = run(&b, ev_ts("model.streaming", 2, 1200, json!({"kind": "reasoning_delta", "delta": "thinking"})));
        let rid = match &a[0] {
            Delta::RowAppended { row } => {
                assert_eq!(row.kind, crate::frame::RowKind::Reasoning);
                assert!(row.rest.get("durationMs").is_none());
                row.row_id
            }
            x => panic!("{x:?}"),
        };
        // the next tool call closes the thought block at ts 5000 -> durationMs 5000-1200
        let c = run(&b, ev_ts("model.streaming", 3, 5000, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "Bash", "input": {"command": "ls"}})));
        let closed = c.iter().find_map(|x| match x {
            Delta::RowUpserted { row } if row.row_id == rid => Some(row),
            _ => None,
        }).expect("closing upsert");
        assert_eq!(closed.rest["state"], "complete");
        assert_eq!(closed.rest["durationMs"], 3800);
        // turn end also stamps it (fresh bridge, no tool call this time)
        let b2 = V4Bridge::new();
        run(&b2, ev_ts("turn.started", 1, 1000, json!({"input": "hi"})));
        run(&b2, ev_ts("model.streaming", 2, 2000, json!({"kind": "reasoning_delta", "delta": "t"})));
        let e = run(&b2, ev_ts("turn.completed", 3, 9000, json!({"resultType": "success"})));
        let closed = e.iter().find_map(|x| match x {
            Delta::RowUpserted { row } if row.kind == crate::frame::RowKind::Reasoning => Some(row),
            _ => None,
        }).expect("closing upsert");
        assert_eq!(closed.rest["durationMs"], 7000);
    }

    #[test]
    fn tool_row_carries_sub_label_and_timing() {
        let b = V4Bridge::new();
        let a = run(&b, ev_ts("model.streaming", 1, 100, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "Bash", "input": {"command": "cargo test"}})));
        match &a[0] {
            Delta::RowAppended { row } => {
                assert_eq!(row.rest["subLabel"], "cargo test");
                assert!(row.rest.get("startedAt").is_none());
            }
            x => panic!("{x:?}"),
        }
        let s = run(&b, ev_ts("tool.updated", 2, 150, json!({"kind": "started", "toolCallId": "c1", "startedAt": 140})));
        match &s[0] {
            Delta::RowUpserted { row } => assert_eq!(row.rest["startedAt"], 140),
            x => panic!("{x:?}"),
        }
        let r = run(&b, ev_ts("tool.updated", 3, 900, json!({"kind": "result", "toolCallId": "c1", "duration": 750, "result": {"success": true, "content": "ok", "perf": {"totalMs": 750}}})));
        match &r[0] {
            Delta::RowUpserted { row } => {
                assert_eq!(row.rest["status"], "success");
                assert_eq!(row.rest["endedAt"], 900);
                assert_eq!(row.rest["durationMs"], 750);
            }
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn tool_row_timing_falls_back_to_event_ts() {
        // no startedAt on the wire and no duration on the result: startedAt = start event ts,
        // durationMs = endedAt - startedAt
        let b = V4Bridge::new();
        run(&b, ev_ts("model.streaming", 1, 100, json!({"kind": "tool_call", "toolCallId": "c1", "toolName": "Read", "input": {"file_path": "/w/a.rs"}})));
        run(&b, ev_ts("tool.updated", 2, 200, json!({"kind": "started", "toolCallId": "c1"})));
        let r = run(&b, ev_ts("tool.updated", 3, 500, json!({"kind": "result", "toolCallId": "c1", "result": {"success": true, "content": "x"}})));
        match &r[0] {
            Delta::RowUpserted { row } => {
                assert_eq!(row.rest["startedAt"], 200);
                assert_eq!(row.rest["endedAt"], 500);
                assert_eq!(row.rest["durationMs"], 300);
            }
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn sub_label_never_dumps_input_and_truncates_safely() {
        // Write: the sub-label is the path, never the file body
        assert_eq!(sub_label("Write", &json!({"file_path": "/w/big.rs", "content": "x".repeat(5000)})), "/w/big.rs");
        // unknown tool with no display-safe key: empty, never a JSON dump of a secret-bearing input
        assert_eq!(sub_label("CustomMcp", &json!({"apiKey": "sk-secret", "payload": "y".repeat(5000)})), "");
        // multi-line command: first line only
        assert_eq!(sub_label("Bash", &json!({"command": "head -1\nrm -rf /"})), "head -1");
        // 120-char cap, multibyte-safe
        let long = "\u{645}".repeat(200);
        assert_eq!(sub_label("Bash", &json!({"command": long})).chars().count(), 120);
        // unknown tool with a display-safe key present
        assert_eq!(sub_label("CustomMcp", &json!({"path": "/w/x"})), "/w/x");
        // known keys for the common tools
        assert_eq!(sub_label("Grep", &json!({"pattern": "fn main"})), "fn main");
        assert_eq!(sub_label("Task", &json!({"description": "explore repo"})), "explore repo");
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    use crate::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    use std::time::Instant;

    fn ev(seq: u64, p: Value) -> Value {
        json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": 5, "type": "queue.updated", "payload": p}})
    }
    fn queue_of(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x {
            Delta::StateUpdated { patch } => patch.get("queue").cloned(),
            _ => None,
        })
    }
    fn mapped(b: &V4Bridge, seq: u64, p: Value) -> Vec<Delta> {
        b.map(&ev(seq, p), seq, None).expect("queue.updated maps").1.into_iter().flatten().collect()
    }

    /// Pinned to the reference shape, not to our output: `conversationInputDeliverySchema` in
    /// packages/shared/src/zcode-protocol-v4/input-intent.ts:36-42 - `.strict()`, `requested` and `admitted`
    /// both required, `fallbackReasonCode` optional, and "auto" legal only as `requested`. The fixtures
    /// below carry that whole object so a change on either side shows up here.
    ///
    /// The defect this closes: a queued input - and a pending steer in particular - used to reach the client
    /// as a length with an empty list, so no queue card and no pending-guide block could ever render.
    #[test]
    fn a_queued_guide_reaches_the_client_with_its_text_and_delivery() {
        let b = V4Bridge::new();
        let d = mapped(&b, 1, json!({"length": 1, "items": [{"queueItemId": "q1", "text": "steer me",
            "delivery": {"requested": "guide", "admitted": "guide"}, "order": {"admissionSeq": 7}}]}));
        let q = queue_of(&d).expect("a queue patch");
        assert_eq!(q["items"][0]["queueItemId"], json!("q1"));
        assert_eq!(q["items"][0]["text"], json!("steer me"));
        // the engine's object, unflattened: the client reads `delivery.admitted`, not the string it used to be
        assert_eq!(q["items"][0]["delivery"], json!({"requested": "guide", "admitted": "guide"}));
        // and the admission sequence survives, so a client sorting on it sorts on the engine's number
        assert_eq!(q["items"][0]["order"]["admissionSeq"], json!(7));
        assert_eq!(q["length"], json!(1));
        // an item nothing admitted carries no delivery key - absent, never null and never invented here
        let d = mapped(&b, 2, json!({"length": 1, "items": [{"queueItemId": "q9", "text": "engine made",
            "order": {"admissionSeq": 9}}]}));
        let q = queue_of(&d).expect("a queue patch");
        assert!(q["items"][0].get("delivery").is_none(), "no admitted command, no delivery key: {q}");
        assert_eq!(q["items"][0]["order"]["admissionSeq"], json!(9));
    }

    /// A guide demoted to a queued follow-up is not consumed, and it is not gone: it stays in the list with the
    /// delivery the engine put on it. A filter that assumed every non-guide item had been dropped would show a
    /// guide vanishing for a reason that is not consumption.
    #[test]
    fn a_demoted_guide_keeps_its_new_delivery_rather_than_disappearing() {
        let b = V4Bridge::new();
        let d = mapped(&b, 3, json!({"length": 2, "items": [
            {"queueItemId": "q1", "text": "steer me", "delivery": {"requested": "guide", "admitted": "guide"}, "order": {"admissionSeq": 0}},
            {"queueItemId": "q2", "text": "steer with a file", "delivery": {"requested": "guide", "admitted": "queue"},
             "order": {"admissionSeq": 1}, "sourceCommandId": "cmd-2"}
        ]}));
        let q = queue_of(&d).expect("a queue patch");
        assert_eq!(q["items"].as_array().unwrap().len(), 2);
        assert_eq!(q["items"][1]["queueItemId"], json!("q2"));
        assert_eq!(q["items"][1]["delivery"], json!({"requested": "guide", "admitted": "queue"}));
        assert_eq!(q["items"][1]["order"]["admissionSeq"], json!(1), "the demoted item keeps the number it was admitted with");
        assert_eq!(q["items"][1]["sourceCommandId"], json!("cmd-2"));
    }

    /// autoDrain rides the same event now. A held queue must not read as a draining one: the client's paused
    /// banner with its Resume action is shown exactly when this is false.
    #[test]
    fn the_auto_drain_flag_rides_the_queue_event() {
        let b = V4Bridge::new();
        let d = mapped(&b, 5, json!({"length": 1, "items": [{"queueItemId": "q1", "text": "held",
            "delivery": {"requested": "queue", "admitted": "queue"}, "order": {"admissionSeq": 2}}], "autoDrain": false}));
        let q = queue_of(&d).expect("a queue patch");
        assert_eq!(q["autoDrain"], json!(false));
        assert_eq!(q["items"][0]["text"], json!("held"), "the item is untouched by the flag: {q}");
        assert_eq!(q["length"], json!(1));
        // an engine that does not send the key keeps the previous value rather than dropping a key the banner reads
        let d = mapped(&b, 6, json!({"length": 0, "items": []}));
        assert_eq!(queue_of(&d).unwrap()["autoDrain"], json!(true));
    }

    /// The snapshot a late subscriber receives is the publisher's state, so the item has to survive ingestion -
    /// a client that attaches mid-turn never saw the event that carried it.
    #[test]
    fn the_snapshot_carries_the_queued_item() {
        let b = V4Bridge::new();
        let d = mapped(&b, 4, json!({"length": 1, "items": [{"queueItemId": "q1", "text": "steer me",
            "delivery": {"requested": "guide", "admitted": "guide"}, "order": {"admissionSeq": 4}}]}));
        let mut p = ConversationPublisher::new(SessionSeed::empty("s1"), "epoch-1".into(), PublisherOptions::default());
        p.ingest(d, false, Instant::now()).expect("ingest");
        let snap = p.snapshot();
        assert_eq!(snap.state["queue"]["items"][0]["queueItemId"], json!("q1"));
        assert_eq!(snap.state["queue"]["items"][0]["text"], json!("steer me"));
        // the object survives ingestion into the publisher's state, so a late subscriber reads the same shape
        assert_eq!(snap.state["queue"]["items"][0]["delivery"], json!({"requested": "guide", "admitted": "guide"}));
        assert_eq!(snap.state["queue"]["items"][0]["order"]["admissionSeq"], json!(4));
        // and the drain empties it: the row carries the guide from here, not the queue
        let d = mapped(&b, 5, json!({"length": 0, "items": []}));
        p.ingest(d, false, Instant::now()).expect("ingest");
        assert_eq!(p.snapshot().state["queue"]["items"], json!([]));
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    fn ev(t: &str, seq: u64, p: Value) -> Value {
        json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": 5, "type": t, "payload": p}})
    }
    fn appended_source(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x {
            Delta::RowAppended { row } if row.kind == crate::frame::RowKind::UserInput => {
                row.rest.get("source").cloned().map(Some)
            }
            _ => None,
        }).flatten()
    }
    fn appended_origin(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x {
            Delta::RowAppended { row } if row.kind == crate::frame::RowKind::UserInput => row.rest.get("inputOrigin").cloned(),
            _ => None,
        })
    }
    #[test]
    fn input_origin_attaches_once_by_text_and_is_absent_when_none_was_sent() {
        let b = V4Bridge::new();
        b.note_input_origin("s1", "hi", "mobile");
        let d = b.map(&ev("turn.started", 1, json!({"input": "hi"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_origin(&d), Some(json!("mobile")));
        // consumed once
        let d = b.map(&ev("turn.started", 2, json!({"input": "hi"})), 3, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_origin(&d), None);
        // nothing sent: the key is absent, never invented - so the bots displayName fallback stays Desktop
        let d = b.map(&ev("turn.started", 3, json!({"input": "plain"})), 5, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_origin(&d), None);
        // a dropped note never reaches a later row
        b.note_input_origin("s1", "gone", "mobile");
        b.drop_input_origin("s1", "gone");
        let d = b.map(&ev("turn.started", 4, json!({"input": "gone"})), 7, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_origin(&d), None);
    }

    #[test]
    fn source_attaches_once_by_text() {
        let b = V4Bridge::new();
        b.note_input_source("s1", "hi", json!({"kind": "genUi", "path": "/p"}));
        let d = b.map(&ev("turn.started", 1, json!({"input": "hi"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), Some(json!({"kind": "genUi", "path": "/p"})));
        // consumed: a later same-text turn gets no source
        let d = b.map(&ev("turn.started", 2, json!({"input": "hi"})), 3, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), None);
    }
    #[test]
    fn source_waits_for_matching_text() {
        let b = V4Bridge::new();
        b.note_input_source("s1", "queued prompt", json!({"kind": "pluginUi", "pluginId": "p1", "toolCallId": "t1"}));
        let d = b.map(&ev("turn.started", 1, json!({"input": "other"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), None);
        let d = b.map(&ev("turn.started", 2, json!({"input": "queued prompt"})), 3, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), Some(json!({"kind": "pluginUi", "pluginId": "p1", "toolCallId": "t1"})));
    }
    #[test]
    fn dropped_source_never_attaches() {
        let b = V4Bridge::new();
        b.note_input_source("s1", "hi", json!({"kind": "genUi", "path": "/p"}));
        b.drop_input_source("s1", "hi");
        let d = b.map(&ev("turn.started", 1, json!({"input": "hi"})), 1, None).unwrap().1;
        let d: Vec<Delta> = d.into_iter().flatten().collect();
        assert_eq!(appended_source(&d), None);
    }

    /// The plan key the client reads (`snapshot.plan.items`), written from the engine's own todo
    /// event. Shape only: the status vocabulary is normalised to the client's, a blank item is
    /// dropped rather than rendered as an empty row, and every item gets an id. The proof that this
    /// reaches a real snapshot is `v4_plan::a_session_with_a_todo_list_publishes_plan_items`.
    #[test]
    fn todos_updated_becomes_the_plan_items_the_client_reads() {
        let b = V4Bridge::new();
        let run = |v: Value| -> Vec<Delta> { b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default() };
        let d = run(ev(
                "todos.updated",
                1,
                json!({"todos": [
                    {"content": "wire the plan producer", "status": "in_progress", "priority": "high"},
                    {"content": "   ", "status": "pending", "priority": "low"},
                    {"content": "guard the state keys", "status": "completed", "priority": "medium"},
                    {"content": "unknown status", "status": "weird", "priority": "low"}
                ]}),
            ),
        );
        let plan = d
            .iter()
            .find_map(|x| match x {
                Delta::StateUpdated { patch } => patch.get("plan").cloned(),
                _ => None,
            })
            .expect("todos.updated has to patch plan");
        assert_eq!(
            plan["items"],
            json!([
                {"id": "todo-0", "content": "wire the plan producer", "status": "inProgress"},
                {"id": "todo-2", "content": "guard the state keys", "status": "completed"},
                {"id": "todo-3", "content": "unknown status", "status": "pending"}
            ]),
            "{plan}"
        );
        // An empty list is a real state (every todo cleared), not a missing one: the patch still goes
        // out, with items: [], so the pane clears instead of keeping the last plan it drew.
        let empty = run(ev("todos.updated", 2, json!({"todos": []})));
        let cleared = empty
            .iter()
            .find_map(|x| match x {
                Delta::StateUpdated { patch } => patch.get("plan").cloned(),
                _ => None,
            })
            .expect("a cleared list still patches plan");
        assert_eq!(cleared["items"], json!([]), "{cleared}");
    }

    fn usage_patch(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x { Delta::StateUpdated { patch } if patch.get("usage").is_some() => Some(patch["usage"].clone()), _ => None })
    }
    fn run1(b: &V4Bridge, v: Value) -> Vec<Delta> {
        b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default()
    }
    #[test]
    fn usage_event_becomes_usage_state_patch() {
        let b = V4Bridge::new();
        let d = run1(&b, ev("usage", 1, json!({"turnId": "t1", "messageId": "m1", "usage": {"inputTokens": 5000, "outputTokens": 12, "cacheReadTokens": 2000, "cacheCreation": 500},
            "contextWindow": {"usedTokens": 7500, "maxTokens": 200000, "autoCompactThresholdTokens": null},
            "cumulative": {"inputTokens": 5000, "outputTokens": 12, "cacheReadTokens": 2000, "cacheWriteTokens": 500}})));
        let u = usage_patch(&d).expect("usage patch");
        assert_eq!(u["contextWindow"]["usedTokens"], 7500);
        assert_eq!(u["contextWindow"]["maxTokens"], 200000);
        assert_eq!(u["cumulative"]["inputTokens"], 5000);
        // a model switch changes the window on the next usage event rather than keeping the old one
        let d = run1(&b, ev("usage", 2, json!({"turnId": "t2", "messageId": "m2", "usage": {"inputTokens": 900},
            "contextWindow": {"usedTokens": 900, "maxTokens": 8000, "autoCompactThresholdTokens": null},
            "cumulative": {"inputTokens": 5900, "outputTokens": 12, "cacheReadTokens": 2000, "cacheWriteTokens": 500}})));
        let u = usage_patch(&d).expect("usage patch after switch");
        assert_eq!(u["contextWindow"]["maxTokens"], 8000);
        assert_eq!(u["contextWindow"]["usedTokens"], 900);
    }
    #[test]
    fn usage_breakdown_and_cache_ride_the_same_patch() {
        let b = V4Bridge::new();
        let breakdown = json!([{"source": "messages", "tokens": 120}, {"source": "system_prompt", "tokens": 40}]);
        let d = run1(&b, ev("usage", 1, json!({"turnId": "t1", "messageId": "m1", "usage": {"inputTokens": 5000},
            "contextWindow": {"usedTokens": 7500, "maxTokens": 200000, "autoCompactThresholdTokens": null},
            "cumulative": {"inputTokens": 5000, "outputTokens": 12, "cacheReadTokens": 2000, "cacheWriteTokens": 500},
            "breakdown": breakdown, "cache": {"hitRate": 0.25}})));
        let u = usage_patch(&d).expect("usage patch");
        assert_eq!(u["breakdown"], breakdown, "breakdown verbatim in the same usage patch");
        assert_eq!(u["cache"]["hitRate"], json!(0.25));
        // a usage event without them stays without them: absent renders nothing, no zero rows
        let d = run1(&b, ev("usage", 2, json!({"turnId": "t2", "messageId": "m2", "usage": {"inputTokens": 900},
            "contextWindow": {"usedTokens": 900, "maxTokens": 8000, "autoCompactThresholdTokens": null},
            "cumulative": {"inputTokens": 5900, "outputTokens": 12, "cacheReadTokens": 2000, "cacheWriteTokens": 500}})));
        let u = usage_patch(&d).expect("usage patch");
        assert!(u.get("breakdown").is_none() && u.get("cache").is_none(), "{u}");
    }
    #[test]
    fn a_compaction_estimate_replaces_the_fill_and_keeps_the_rest_of_the_usage() {
        // What this breaks to fail: the behaviour before the fix, where a compaction rewrote the view and
        // the badge kept asserting the pre-compaction fill until the next provider request.
        let b = V4Bridge::new();
        let d = run1(&b, ev("usage", 1, json!({"turnId": "t1", "messageId": "m1", "usage": {"inputTokens": 5000},
            "contextWindow": {"usedTokens": 7500, "maxTokens": 200000, "autoCompactThresholdTokens": null, "source": "provider"},
            "cumulative": {"inputTokens": 5000, "outputTokens": 12, "cacheReadTokens": 2000, "cacheWriteTokens": 500},
            "cache": {"hitRate": 0.25}})));
        assert_eq!(usage_patch(&d).unwrap()["contextWindow"]["usedTokens"], 7500);
        let d = run1(&b, ev("context.estimate", 2, json!({"usedTokens": 900, "maxTokens": 200000, "source": "estimate"})));
        let u = usage_patch(&d).expect("a usage patch after the compaction");
        assert_eq!(u["contextWindow"]["usedTokens"], 900, "the fill is the rewritten view's: {u}");
        assert_eq!(u["contextWindow"]["source"], json!("estimate"), "and it says so: {u}");
        assert_eq!(u["cumulative"]["inputTokens"], 5000, "the cumulative survives the estimate: {u}");
        assert_eq!(u["cache"]["hitRate"], json!(0.25), "so does the cache rate: {u}");
        let d = run1(&b, ev("usage", 3, json!({"turnId": "t3", "messageId": "m3", "usage": {"inputTokens": 1200},
            "contextWindow": {"usedTokens": 1200, "maxTokens": 200000, "autoCompactThresholdTokens": null, "source": "provider"},
            "cumulative": {"inputTokens": 6200, "outputTokens": 12, "cacheReadTokens": 2000, "cacheWriteTokens": 500}})));
        let u = usage_patch(&d).unwrap();
        assert_eq!(u["contextWindow"]["usedTokens"], 1200);
        assert_eq!(u["contextWindow"]["source"], json!("provider"));
    }

    #[test]
    fn a_background_task_is_named_the_way_the_reference_names_it() {
        // background-tasks.ts:840-846: description || command || toolCall.name || taskId.
        let job = |d: Value| json!({"taskId": "t1", "toolName": "Bash", "command": "npm test", "description": d});
        assert_eq!(bg_task_title(&job(json!("run the suite"))), "run the suite", "the caller's own name wins");
        assert_eq!(bg_task_title(&job(Value::Null)), "npm test", "no description falls to the command");
        assert_eq!(bg_task_title(&job(json!(""))), "npm test", "an empty description is not a name");
        assert_eq!(bg_task_title(&json!({"taskId": "t1", "toolName": "Bash"})), "Bash", "then the tool name");
        assert_eq!(bg_task_title(&json!({"taskId": "t1"})), "t1", "then the id");
        assert_eq!(bg_task_title(&json!({})), "", "and nothing only when nothing is known");
        // The surface, not just the helper: an empty description used to produce a blank row title,
        // because `.as_str()` yields Some("") and the old expression never fell through.
        let b = V4Bridge::new();
        let jobs = json!([{"taskId": "t9", "toolName": "Bash", "command": "npm test", "description": "",
            "status": "running", "cancellable": true, "startedAt": 1}]);
        let p = b.background_patch("s9", &jobs).expect("a background patch");
        let row = match &p[0][0] {
            Delta::StateUpdated { patch } => patch["backgroundWorks"][0].clone(),
            _ => panic!("expected a state patch"),
        };
        assert_eq!(row["title"], json!("npm test"), "the row is named by the command, not by nothing: {row}");
    }

    #[test]
    fn usage_event_without_window_is_ignored() {
        let b = V4Bridge::new();
        let d = run1(&b, ev("usage", 1, json!({"turnId": "t1", "usage": {"inputTokens": 5}})));
        assert!(usage_patch(&d).is_none());
    }
    fn user_input_row(d: &[Delta]) -> Option<Value> {
        d.iter().find_map(|x| match x {
            Delta::RowAppended { row } if row.kind == crate::frame::RowKind::UserInput => Some(Value::Object(row.rest.clone())),
            _ => None,
        })
    }
    #[test]
    fn user_input_row_carries_attachments_and_quotes_together() {
        let b = V4Bridge::new();
        let atts = json!([{"ref": "art-1", "fileName": "a.png", "mime": "image/png", "bytes": 10}]);
        let quotes = json!([{"kind": "message", "text": "quoted"}]);
        let d = run1(&b, ev("turn.started", 1, json!({"input": "look", "attachments": atts, "conversationQuotes": quotes})));
        let r = user_input_row(&d).expect("userInput row");
        assert_eq!(r["attachments"], atts);
        assert_eq!(r["conversationQuotes"], quotes);
    }
    #[test]
    fn user_input_row_omits_refs_keys_when_the_send_had_none() {
        let b = V4Bridge::new();
        let d = run1(&b, ev("turn.started", 1, json!({"input": "plain"})));
        let r = user_input_row(&d).expect("userInput row");
        assert!(r.get("attachments").is_none() && r.get("conversationQuotes").is_none(), "plain sends stay byte-identical: {r}");
    }

}
#[cfg(test)]
mod state_key_producers {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use crate::frame::STATE_PATCH_KEYS;

    /// Declared, and the app reads it, and nothing in this tree writes it: a surface the client
    /// draws from a key that never leaves its seed. Each line names what breaks.
    const UNPRODUCED: &[(&str, &str)] = &[
        ("pendingCommands", "seeded []; no writer. The app decides whether a sent message is still pending from this list (session_screen.dart:506, pendingCommandsLedgerProvider), so that reconciliation always sees an empty one"),
        ("workflowRuns", "reev-hub/src/rows_bridge.rs answers unsupported(\"workflowRuns\"), and the app draws a Workflows section from it (session_screen.dart:1310, :1344)"),
        ("workspaceHookAdmission", "seeded null; no writer. The app needs pendingCount/bundleDigest/workspaceIdentity before it draws the workspace-hooks banner , so the banner cannot appear (state_session_controller.dart:781)"),
    ];

    /// Declared, nothing writes it, and nothing in app/lib reads it either. Harmless today, carried
    /// for contract parity - deleting them is the cleanup, not this patch.
    const UNUSED: &[(&str, &str)] = &[
        ("availability", "seeded {\"fork\":{\"allowed\":true}}; no writer, and no reader in app/lib"),
        ("config", "seeded with an empty provider/model and mode \"build\"; no writer, no reader in app/lib"),
        ("inputRouting", "seeded {\"mode\":\"enqueue\"}; no writer, no reader in app/lib"),
        ("modelTransition", "seeded null; no writer, no reader in app/lib. Null is also the right value when no transition is in flight, which is why silence here is indistinguishable from correctness"),
        ("runtimeInitialization", "declared as an optional patch key; no writer, no reader in app/lib"),
        ("sharedContextImport", "declared as an optional patch key; no writer, no reader in app/lib"),
    ];

    fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            let skip_dir = p.file_name().is_some_and(|n| n == "tests" || n == "examples" || n == "vendor" || n == "target");
            if p.is_dir() {
                if !skip_dir {
                    rs_files(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// Every non-test source in the backend with its whitespace removed. Whitespace-blind on
    /// purpose: the `control` builder calls the patch helper across three lines, and a line-based
    /// scan reported that key as unwritten.
    fn backend_code() -> String {
        let backend = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        rs_files(&backend, &mut files);
        assert!(files.len() > 200, "the source walk has to see the backend: {} files", files.len());
        let mut out = String::new();
        for f in files {
            if let Ok(text) = std::fs::read_to_string(&f) {
                for line in text.lines() {
                    if !line.trim_start().starts_with("//") {
                        out.push_str(line);
                    }
                }
            }
        }
        out.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Keys some code puts into a state patch.
    fn written_keys(code: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for k in STATE_PATCH_KEYS {
            if code.contains(&format!("patch(\"{k}\""))
                || code.contains(&format!("patch.insert(\"{k}\""))
                || code.contains(&format!("patch[\"{k}\"]="))
            {
                out.insert((*k).to_string());
            }
        }
        out
    }

    /// The guard as a function of the code it reads, so both directions can be proved on text a
    /// test controls and not only on the tree as it happens to look today.
    fn audit(code: &str) -> Vec<String> {
        audit_with(code, UNPRODUCED, UNUSED)
    }

    /// The lists are arguments, not ambient state, so a synthetic case cannot pass by accident of
    /// what the tree's own lists happen to say today.
    fn audit_with(code: &str, unproduced: &[(&str, &str)], unused: &[(&str, &str)]) -> Vec<String> {
        let written = written_keys(code);
        let mut problems: Vec<String> = Vec::new();
        for k in STATE_PATCH_KEYS {
            let listed = unproduced.iter().chain(unused).any(|(n, _)| n == k);
            match (written.contains(*k), listed) {
                (false, false) => problems.push(format!(
                    "{k}: declared in STATE_PATCH_KEYS, seeded, and nothing writes it. Give it a producer, or list it with the reason it has none."
                )),
                (true, true) => problems.push(format!("{k}: listed as unwritten and the tree writes it now - take the line off the list.")),
                _ => {}
            }
        }
        for (n, why) in unproduced.iter().chain(unused) {
            if !STATE_PATCH_KEYS.iter().any(|k| k == n) {
                problems.push(format!("{n}: listed here but not a declared state key - the list has drifted"));
            }
            if why.trim().is_empty() {
                problems.push(format!("{n}: listed with no reason"));
            }
        }
        problems
    }

    #[test]
    fn every_declared_state_key_has_a_writer_or_a_reason() {
        let code = backend_code();
        assert!(
            code.contains("fnpatch("),
            "the state-patch mint this scan keys on is gone: if it was renamed, the scan has to follow it, or every declared key reads as unwritten"
        );
        let problems = audit(&code);
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        // The census, stated where a reader of a failure will look: which keys are produced today.
        let written = written_keys(&code);
        assert!(
            written.contains("control") && written.contains("queue") && written.contains("usage") && written.contains("backgroundWorks"),
            "the scan has to see the keys that are patched through the helper: {written:?}"
        );
    }

    /// A key that is only seeded goes red. This is the class the `plan` line in UNPRODUCED describes,
    /// reproduced on text a test owns with both lists empty, so the tree's current entries cannot be
    /// what makes it pass.
    #[test]
    fn a_seeded_key_with_no_writer_goes_red() {
        let seed_only = "letstate=json!({\"plan\":null});";
        let problems = audit_with(seed_only, &[], &[]);
        assert!(
            problems.iter().any(|p| p.starts_with("plan:") && p.contains("nothing writes it")),
            "a seed is not a producer: {problems:?}"
        );
    }

    /// And a listed key that the tree starts writing goes red, so an entry cannot outlive the gap it
    /// describes.
    #[test]
    fn a_listed_key_that_gains_a_writer_goes_red() {
        let minted = "fnpatch(k:&str){}fnx(){patch(\"workflowRuns\",json!({}));}";
        let problems = audit_with(minted, &[("workflowRuns", "listed as unwritten")], &[]);
        assert!(
            problems.iter().any(|p| p.starts_with("workflowRuns:") && p.contains("take the line off the list")),
            "{problems:?}"
        );
    }
}
