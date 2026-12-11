//! The preview must be read-only by construction, and this is the test that says so in facts
//! rather than in a flag: after a preview over two turns of edits, no file's content or mtime has
//! moved and the snapshot store has not grown. The same fixture then rewinds and the files do move.
use reev_agent_core::FileRewinder;
use reev_hub::rewind::SnapshotRewinder;
use reev_snapshots::{Config, Filter, SnapshotRequest, SnapshotStore};

fn record(store: &mut SnapshotStore, root: &std::path::Path, session: &str, turn: &str, rel: &str) {
    let p = root.join(rel);
    std::fs::write(&p, format!("before {rel}")).unwrap();
    let req = SnapshotRequest {
        session_id: session,
        turn_id: turn,
        workspace_root: root,
        paths: &[p.clone()],
        label: None,
    };
    store.snapshot_before_edit(&req).unwrap();
    std::fs::write(&p, format!("after {rel}")).unwrap();
    store.record_after_edit(session, turn, root, &[p]).unwrap();
}

fn snapshot_count(r: &SnapshotRewinder, session: &str) -> usize {
    r.store
        .lock()
        .unwrap()
        .list(&Filter { session_id: Some(session), ..Default::default() })
        .unwrap()
        .len()
}

#[test]
fn preview_writes_nothing_and_the_rewind_after_it_does() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let mut store = SnapshotStore::open(&d.path().join("snap"), Config::default()).unwrap();
    record(&mut store, &root, "s1", "t1", "a.txt");
    record(&mut store, &root, "s1", "t2", "b.txt");
    let r = SnapshotRewinder::new(store);

    let a = root.join("a.txt");
    let b = root.join("b.txt");
    let before = [
        std::fs::read_to_string(&a).unwrap(),
        std::fs::read_to_string(&b).unwrap(),
    ];
    let before_mtime = [
        std::fs::metadata(&a).unwrap().modified().unwrap(),
        std::fs::metadata(&b).unwrap().modified().unwrap(),
    ];
    let before_snaps = snapshot_count(&r, "s1");
    assert_eq!(before_snaps, 2, "two turns recorded two snapshots");

    let p = r.preview("s1", "t1").unwrap();
    assert_eq!(p["applied"], false, "a preview is not an apply: {p}");
    assert_eq!(p["preview"]["canApply"], true, "{p}");
    let safe = p["preview"]["safeFiles"].as_array().unwrap();
    assert!(safe.iter().any(|f| f["path"] == "a.txt"), "{p}");
    assert!(safe.iter().any(|f| f["path"] == "b.txt"), "{p}");

    assert_eq!(std::fs::read_to_string(&a).unwrap(), before[0], "the preview wrote a.txt");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), before[1], "the preview wrote b.txt");
    assert_eq!(
        std::fs::metadata(&a).unwrap().modified().unwrap(),
        before_mtime[0],
        "the preview touched a.txt"
    );
    assert_eq!(
        std::fs::metadata(&b).unwrap().modified().unwrap(),
        before_mtime[1],
        "the preview touched b.txt"
    );
    assert_eq!(snapshot_count(&r, "s1"), before_snaps, "the preview recorded a snapshot");

    // The same fixture, applied: the files move, which is what makes the assertions above mean
    // something rather than passing because nothing in this test works.
    let w = r.rewind("s1", "t1").unwrap();
    assert_eq!(w["applied"], true, "{w}");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "before a.txt");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "before b.txt");
}

#[test]
fn preview_of_a_turn_that_recorded_nothing_is_not_an_obstacle() {
    let d = tempfile::tempdir().unwrap();
    let store = SnapshotStore::open(&d.path().join("snap"), Config::default()).unwrap();
    let r = SnapshotRewinder::new(store);
    let p = r.preview("s1", "t9").unwrap();
    assert_eq!(p["applied"], true, "nothing to rewind is not a refusal: {p}");
    assert_eq!(p["preview"]["canApply"], true, "{p}");
    assert!(p["preview"]["safeFiles"].as_array().unwrap().is_empty(), "{p}");
}

// ---- the query on a real session ----
//
// The unit tests in `reev_hub::rewind::wire_tests` prove what the callback sends. This proves the
// whole path on a real hub and a real engine: the wire query, the row the publisher holds, the
// callback, `host/zcode-session/previewFileRewind`, the engine's `session/previewFileRewind`, and the
// rewinder's read-only preview. Nothing in it can reach a restore, and the file proves it did not.

use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::ServerConfig;
use reev_services::cipher::Cipher;
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn boot_with_preview() -> (Hub, Engine, tempfile::TempDir) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("done".into())]]));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let reg = build_registry_with_agent(
        Bootstrap { home: t.path().join("home"), data_dir: t.path().join("data"), cipher: Cipher::from_secret("s"), oauth_adapters: vec![], runtime: None, agent: None, search: None },
        Arc::new(InProcessClient::new(engine.clone())),
    );
    let server = ServerConfig {
        token: Arc::new("t".into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![],
        host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.services = reg;
    cfg.file_rewind_preview = Some(reev_hub::rewind::preview_callback(cfg.services.clone()));
    let cfg = cfg.with_engine_executor();
    (Hub::new(cfg), engine, t)
}

fn call(h: &Hub, m: &str, p: serde_json::Value) -> serde_json::Value {
    h.config().services.dispatch(&format!("host/zcode-session/{m}"), p).unwrap().unwrap()
}

fn until(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn the_query_answers_on_a_real_session_from_the_engine_preview() {
    let (h, engine, t) = boot_with_preview();
    let id = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}))["projection"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "edit a file"}));
    assert!(engine.wait_idle(&id, Duration::from_secs(5)), "the turn has to finish before a preview is answered");

    // the row the app would target: the user row of the turn that just ran, with its own turn id
    let (row_id, entity_id, turn) = h
        .with_session(&id, |p| {
            let row = p.rows().iter().find(|r| r.rest.get("turnId").and_then(|v| v.as_str()).is_some_and(|t| t != "t0"))?;
            Some((row.row_id, row.entity_id.clone()?, row.rest["turnId"].as_str()?.to_string()))
        })
        .flatten()
        .expect("the published session has a row carrying its turn");
    let (epoch, rev) = h.with_session(&id, |p| (p.log_epoch().to_string(), p.revision())).unwrap();

    // one snapshot for that turn, taken before an edit
    let root = t.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let mut store = SnapshotStore::open(&t.path().join("snap"), Config::default()).unwrap();
    let p = root.join("a.txt");
    std::fs::write(&p, "before").unwrap();
    store
        .snapshot_before_edit(&SnapshotRequest { session_id: &id, turn_id: &turn, workspace_root: &root, paths: &[p.clone()], label: None })
        .unwrap();
    std::fs::write(&p, "after").unwrap();
    store.record_after_edit(&id, &turn, &root, &[p.clone()]).unwrap();
    engine.set_file_rewinder(Arc::new(SnapshotRewinder::new(store)));

    let q = json!({"sessionId": id, "target": {"rowId": row_id, "entityId": entity_id}, "baseRevision": rev, "baseLogEpoch": epoch});
    let out = h.read_query("v4/conversation/fileRewindPreview", &q).expect("the query answers through the engine");
    assert_eq!(out["applied"], false, "a preview is not an apply: {out}");
    assert_eq!(out["preview"]["canApply"], true, "{out}");
    let safe = out["preview"]["safeFiles"].as_array().expect("safeFiles");
    assert!(safe.iter().any(|f| f["path"] == "a.txt"), "the row's turn has a snapshot to report: {out}");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "after", "the query wrote the file");
}

// ---- the flag's two directions, on a real rewinder and real files ----
//
// The guard in `rpc.rs` must key on the flag's value, not on the key's presence: a caller that
// sends `dryRun: false` is asking to apply, which is what this call does. These two tests hold a
// real `SnapshotRewinder` over real files, so the second one cannot pass unless the apply ran.

fn engine_over_a_recorded_turn(d: &tempfile::TempDir, root: &std::path::Path) -> (Engine, String) {
    let model = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("done".into())]]));
    let store = Arc::new(FileStore::new(d.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let id = engine.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    let mut snaps = SnapshotStore::open(&d.path().join("snap"), Config::default()).unwrap();
    record(&mut snaps, root, &id, "t1", "a.txt");
    engine.set_file_rewinder(Arc::new(SnapshotRewinder::new(snaps)));
    (engine, id)
}

#[test]
fn a_dry_run_true_is_refused_and_the_files_do_not_move() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let (engine, id) = engine_over_a_recorded_turn(&d, &root);
    let a = root.join("a.txt");
    let before = std::fs::read_to_string(&a).unwrap();
    assert_eq!(before, "after a.txt", "the fixture edits the file after the snapshot");

    let err = engine
        .handle("session/applyFileRewind", json!({"sessionId": id, "turnId": "t1", "dryRun": true}))
        .expect_err("dryRun: true is a retired preview request and must not apply");
    let msg = format!("{err:?}");
    assert!(msg.contains("fault.command.blocked.fileRewindPreviewOnly"), "{msg}");
    assert!(msg.contains("session/previewFileRewind"), "the fault says where the preview went: {msg}");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), before, "the refused call rewound a.txt");
}

#[test]
fn a_dry_run_false_applies_and_the_files_move() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let (engine, id) = engine_over_a_recorded_turn(&d, &root);
    let a = root.join("a.txt");

    let out = engine
        .handle("session/applyFileRewind", json!({"sessionId": id, "turnId": "t1", "dryRun": false}))
        .expect("dryRun: false asks to apply, which is what this call does");
    assert_eq!(out["applied"], json!(true), "{out}");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "before a.txt", "dryRun: false must apply");
}
