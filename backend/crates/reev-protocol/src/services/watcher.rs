//! `file-watcher` channel: port of the original `file/fileWatcher/*` on the
//! `notify` crate (replacing parcel-watcher). Same 150ms debounce, event types
//! (add/change/unlink/addDir/unlinkDir) and workspace-scoped watches.
//!
//! The original pushes `onDynamicEvents` batches; the hub's event push lands in a
//! later phase, so this port exposes `poll {id}` as a documented stopgap that
//! drains the debounced event queue: `{events: [{type, path}]}`.
use super::{req_str, svc_err, Service, SvcResult};
use notify::{EventKind, RecursiveMode, Watcher};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DEBOUNCE_MS: u64 = 150;

fn werr(msg: String) -> (String, String) {
    svc_err("fault.fileWatcher.failed", &msg)
}

#[derive(Clone)]
struct Ev {
    kind: String,
    path: String,
}

struct WatchState {
    pending: Vec<Ev>,
    last_event_at: Instant,
    ready: Vec<Ev>,
    cb_cell: Arc<Mutex<(Vec<Ev>, Instant)>>,
    _watcher: notify::RecommendedWatcher,
}

pub struct WatcherService {
    sink: Arc<Mutex<Option<super::EventSink>>>,
    next: Mutex<u64>,
    watches: Mutex<HashMap<String, Arc<Mutex<WatchState>>>>,
}

impl Default for WatcherService {
    fn default() -> Self {
        Self::new()
    }
}

impl WatcherService {
    pub fn new() -> Self {
        Self {
            sink: Arc::new(Mutex::new(None)),
            next: Mutex::new(0),
            watches: Mutex::new(HashMap::new()),
        }
    }

    /// Move callback events into pending, then promote past-debounce pending to ready.
    fn flush_ready(state: &Arc<Mutex<WatchState>>) {
        let mut s = crate::lock_recover(&state);
        let (incoming, at) = {
            let mut c = crate::lock_recover(&s.cb_cell);
            (c.0.drain(..).collect::<Vec<_>>(), c.1)
        };
        if !incoming.is_empty() {
            s.pending.extend(incoming);
            s.last_event_at = at;
        }
        if !s.pending.is_empty() && s.last_event_at.elapsed() >= Duration::from_millis(DEBOUNCE_MS) {
            let drained: Vec<Ev> = s.pending.drain(..).collect();
            s.ready.extend(drained);
        }
    }

    fn map_event(kind: &EventKind, paths: &[PathBuf]) -> Vec<Ev> {
        let k = match kind {
            EventKind::Create(notify::event::CreateKind::Folder) => Some("addDir"),
            EventKind::Create(_) => Some("add"),
            EventKind::Modify(_) => Some("change"),
            EventKind::Remove(notify::event::RemoveKind::Folder) => Some("unlinkDir"),
            EventKind::Remove(_) => Some("unlink"),
            _ => None,
        };
        match k {
            Some(k) => paths
                .iter()
                .map(|p| Ev {
                    kind: k.to_string(),
                    path: p.to_string_lossy().into_owned(),
                })
                .collect(),
            None => vec![],
        }
    }

    fn watch(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let root = req_str(o, "path").map_err(|e| e.1)?;
        if !Path::new(&root).is_dir() {
            return Err(format!("Watch path is not a directory: {root}"));
        }
        let cb_cell = Arc::new(Mutex::new((Vec::<Ev>::new(), Instant::now())));
        let cb_cell2 = cb_cell.clone();
        let mut watcher =
            notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
                if let Ok(ev) = res {
                    let mapped = Self::map_event(&ev.kind, &ev.paths);
                    if !mapped.is_empty() {
                        let mut c = crate::lock_recover(&cb_cell2);
                        c.0.extend(mapped);
                        c.1 = Instant::now();
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        watcher
            .watch(Path::new(&root), RecursiveMode::Recursive)
            .map_err(|e| e.to_string())?;
        let state = Arc::new(Mutex::new(WatchState {
            pending: vec![],
            last_event_at: Instant::now(),
            ready: vec![],
            cb_cell,
            _watcher: watcher,
        }));
        let id = {
            let mut n = crate::lock_recover(&self.next);
            let id = n.to_string();
            *n += 1;
            id
        };
        crate::lock_recover(&self.watches).insert(id.clone(), state.clone());
        // Push pump: debounced batches go out as `file-watcher/events {id, events}` while the
        // hub sink is installed (the original `onDynamicEvents`). Stops when the watch is removed.
        let weak = Arc::downgrade(&state);
        drop(state);
        let sink = self.sink.clone();
        let id2 = id.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(50));
            let Some(st) = weak.upgrade() else { break };
            let Some(f) = crate::lock_recover(&sink).clone() else {
                continue;
            };
            Self::flush_ready(&st);
            let events: Vec<Value> = st
                .lock()
                .unwrap()
                .ready
                .drain(..)
                .map(|e| json!({"type": e.kind, "path": e.path}))
                .collect();
            if !events.is_empty() {
                f("file-watcher", "events", json!({"id": id2, "events": events}));
            }
        });
        Ok(json!({"id": id}))
    }
}

impl Service for WatcherService {
    fn channel(&self) -> &'static str {
        "file-watcher"
    }

    fn set_event_sink(&self, sink: super::EventSink) {
        *crate::lock_recover(&self.sink) = Some(sink);
    }

    fn commands(&self) -> &'static [&'static str] {
        &["watch", "unwatch", "poll"]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match self.call_inner(cmd, p) {
            Ok(v) => Ok(v),
            Err(e) => Err(werr(e)),
        }
    }
}

impl WatcherService {
    fn call_inner(&self, cmd: &str, p: Value) -> Result<Value, String> {
        match cmd {
            "watch" => self.watch(&p),
            "unwatch" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                crate::lock_recover(&self.watches).remove(&id);
                Ok(Value::Null)
            }
            // Stopgap for the events phase: drains debounced events.
            "poll" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let state = self
                    .watches
                    .lock()
                    .unwrap()
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| format!("Watch not found: {id}"))?;
                Self::flush_ready(&state);
                let mut s = crate::lock_recover(&state);
                let events: Vec<Value> = s
                    .ready
                    .drain(..)
                    .map(|e| json!({"type": e.kind, "path": e.path}))
                    .collect();
                Ok(json!({"events": events}))
            }
            _ => Err(format!("unknown command {cmd}")),
        }
    }
}
