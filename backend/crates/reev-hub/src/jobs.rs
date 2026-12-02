//! `jobs` channel: the UI "Running tasks" view over the agent tools' background-job table.
//! list / tail / kill, plus a `completed` push when a background job exits.
use reev_agent_tools::bash::Jobs;
use reev_protocol::services::{EventSink, Service, SvcResult};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct JobsService {
    jobs: Arc<Jobs>,
}

impl JobsService {
    pub fn new(jobs: Arc<Jobs>) -> Self {
        Self { jobs }
    }
    pub fn shared() -> Self {
        Self::new(Jobs::shared())
    }
}

fn bad(m: &str) -> (String, String) {
    ("proto.invalidPayload".into(), m.into())
}

impl Service for JobsService {
    fn set_event_sink(&self, sink: EventSink) {
        self.jobs.set_notifier(Some(Arc::new(move |e| {
            sink(
                "jobs",
                "completed",
                json!({"id": e.id, "command": e.command, "exitCode": e.exit_code, "sessionId": e.session_id, "tail": e.tail}),
            );
        })));
    }
    fn channel(&self) -> &'static str {
        "jobs"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["list", "tail", "kill"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        match c {
            "list" => {
                let sid = p.get("sessionId").and_then(Value::as_str);
                let jobs: Vec<Value> = self
                    .jobs
                    .list(sid)
                    .into_iter()
                    .map(|j| {
                        json!({"id": j.id, "command": j.command, "running": j.running, "exitCode": j.exit_code,
                               "pid": j.pid, "origin": j.origin, "sessionId": j.session_id, "totalBytes": j.total_bytes})
                    })
                    .collect();
                Ok(json!({"jobs": jobs}))
            }
            "tail" => {
                let id = p.get("id").and_then(Value::as_str).ok_or_else(|| bad("id"))?;
                let max = p.get("maxBytes").and_then(Value::as_u64).unwrap_or(16 * 1024) as usize;
                match self.jobs.tail(id, max) {
                    Some(t) => Ok(json!({"id": id, "text": t.text, "startOffset": t.start_offset, "endOffset": t.end_offset,
                                         "running": t.running, "exitCode": t.exit_code, "untrusted": t.untrusted})),
                    None => Err(("fault.job.notFound".into(), format!("no such job: {id}"))),
                }
            }
            "kill" => {
                let id = p.get("id").and_then(Value::as_str).ok_or_else(|| bad("id"))?;
                Ok(json!({"id": id, "killed": self.jobs.kill(id)}))
            }
            _ => Err(("fault.service.unknownCommand".into(), c.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_tail_kill_shapes() {
        let s = JobsService::new(Arc::new(Jobs::default()));
        assert_eq!(s.call("list", json!({})).unwrap()["jobs"], json!([]));
        assert_eq!(s.call("tail", json!({"id": "bg_9"})).unwrap_err().0, "fault.job.notFound");
        assert_eq!(s.call("tail", json!({})).unwrap_err().0, "proto.invalidPayload");
        assert_eq!(s.call("kill", json!({"id": "bg_9"})).unwrap()["killed"], false);
    }
}
