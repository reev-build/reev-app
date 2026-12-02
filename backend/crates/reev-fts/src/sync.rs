//! One-way mirror of the CLI session store into the FTS index. The CLI db is opened read-only by
//! the caller; this module never writes it. Indexed text = the `text` parts of each message
//! (tool calls, reasoning and other part types are not indexed). A session is re-read only when
//! its fingerprint (session row, message and part counts and max update times) changed.
use crate::{put_message, put_session, FtsIndex, MessageRec, Result, SessionRec};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// What a sync from the CLI store did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Sessions in the CLI store.
    pub sessions_seen: u64,
    /// Sessions whose messages were re-read because their fingerprint changed.
    pub sessions_reindexed: u64,
    /// Sessions skipped because the fingerprint was unchanged.
    pub sessions_unchanged: u64,
    /// Indexed sessions removed because the CLI store no longer has them.
    pub sessions_pruned: u64,
    /// Messages written to the index.
    pub messages_indexed: u64,
    /// Message parts skipped because their JSON could not be parsed.
    pub parts_skipped_bad_json: u64,
}

impl FtsIndex {
    /// `cli` must be a read-only connection to db.sqlite. `prune` removes indexed sessions that no
    /// longer exist (or are soft-deleted) in the CLI store.
    pub fn sync_from_cli(&mut self, cli: &Connection, prune: bool) -> Result<SyncReport> {
        let mut rep = SyncReport::default();
        let mut st = cli.prepare(
            "select s.id, s.project_id, s.title, s.time_updated,
                    (select count(*) || ':' || coalesce(max(time_updated),0) from message m where m.session_id = s.id),
                    (select count(*) || ':' || coalesce(max(time_updated),0) from part p where p.session_id = s.id)
             from session s where s.time_deleted is null order by s.time_updated desc, s.id",
        )?;
        let rows: Vec<(String, String, String, i64, String)> = st
            .query_map([], |r| {
                let fp = format!("{}|{}|{}|{}", r.get::<_, i64>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(2)?);
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, fp))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut live = HashSet::new();
        for (id, project, title, updated, fp) in rows {
            rep.sessions_seen += 1;
            live.insert(id.clone());
            let old: Option<String> = self.db.query_row("select fingerprint from sync_state where session_id=?1", [&id], |r| r.get(0)).optional()?;
            if old.as_deref() == Some(&fp) {
                rep.sessions_unchanged += 1;
                continue;
            }
            let (msgs, bad) = read_session_messages(cli, &id)?;
            rep.parts_skipped_bad_json += bad;
            let opts = self.opts;
            let tx = self.db.transaction()?;
            put_session(&tx, &SessionRec { session_id: id.clone(), title, project: Some(project), updated_at: updated }, &opts)?;
            let keep: HashSet<&str> = msgs.iter().map(|m| m.message_id.as_str()).collect();
            let existing: Vec<String> = {
                let mut q = tx.prepare("select message_id from messages where session_id=?1")?;
                let v = q.query_map([&id], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
                v
            };
            for mid in existing {
                if !keep.contains(mid.as_str()) {
                    let rid: i64 = tx.query_row("select id from messages where message_id=?1", [&mid], |r| r.get(0))?;
                    tx.execute("delete from msg_fts where rowid=?1", [rid])?;
                    tx.execute("delete from messages where id=?1", [rid])?;
                }
            }
            for m in &msgs {
                put_message(&tx, m, &opts)?;
            }
            tx.execute(
                "insert into sync_state(session_id,fingerprint) values(?1,?2)
                 on conflict(session_id) do update set fingerprint=excluded.fingerprint, synced_at=unixepoch()",
                params![id, fp],
            )?;
            tx.commit()?;
            rep.sessions_reindexed += 1;
            rep.messages_indexed += msgs.len() as u64;
        }
        if prune {
            let indexed: Vec<String> = {
                let mut q = self.db.prepare("select session_id from sessions")?;
                let v = q.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
                v
            };
            for id in indexed {
                if !live.contains(&id) {
                    self.delete_session(&id)?;
                    self.db.execute("delete from sync_state where session_id=?1", [&id])?;
                    rep.sessions_pruned += 1;
                }
            }
        }
        Ok(rep)
    }
}

fn read_session_messages(cli: &Connection, session_id: &str) -> Result<(Vec<MessageRec>, u64)> {
    let mut bad = 0u64;
    let mut parts: HashMap<String, Vec<String>> = HashMap::new();
    {
        let mut q = cli.prepare("select message_id, data from part where session_id=?1 order by sequence is null, sequence, time_created, id")?;
        let rows = q.query_map([session_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for r in rows {
            let (mid, data) = r?;
            match serde_json::from_str::<Value>(&data) {
                Ok(v) => {
                    if v.get("type").and_then(Value::as_str) == Some("text") && v.get("ignored").and_then(Value::as_bool) != Some(true) {
                        if let Some(t) = v.get("text").and_then(Value::as_str) {
                            if !t.is_empty() {
                                parts.entry(mid).or_default().push(t.to_string());
                            }
                        }
                    }
                }
                Err(_) => bad += 1,
            }
        }
    }
    let mut out = Vec::new();
    let mut q = cli.prepare("select id, time_created, data from message where session_id=?1 order by sequence is null, sequence, time_created, id")?;
    let rows = q.query_map([session_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?;
    for r in rows {
        let (id, ts, data) = r?;
        let role = serde_json::from_str::<Value>(&data).ok().and_then(|v| v.get("role").and_then(Value::as_str).map(String::from)).unwrap_or_default();
        let Some(texts) = parts.remove(&id) else { continue };
        out.push(MessageRec { message_id: id, session_id: session_id.to_string(), seq: out.len() as i64, role, ts, text: texts.join("\n") });
    }
    Ok((out, bad))
}
