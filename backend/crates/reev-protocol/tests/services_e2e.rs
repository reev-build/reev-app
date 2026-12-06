//! End-to-end tests for the file / git / terminal / file-watcher host services,
//! dispatched through the real ServiceRegistry (the same path the WS hub uses).
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn reg() -> ServiceRegistry {
    ServiceRegistry::with_defaults()
}

fn call(r: &ServiceRegistry, method: &str, params: Value) -> Result<Value, (String, String)> {
    r.dispatch(method, params)
        .unwrap_or_else(|| panic!("not a host method: {method}"))
}

fn ok(r: &ServiceRegistry, method: &str, params: Value) -> Value {
    match call(r, method, params) {
        Ok(v) => v,
        Err((code, msg)) => panic!("{method} failed: {code}: {msg}"),
    }
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "reev-svc-test-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn s(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------- file

#[test]
fn file_write_read_stat_readdir_round_trip() {
    let r = reg();
    let dir = TempDir::new("files");
    let file = dir.path().join("hello.txt");
    let fp = file.to_string_lossy().into_owned();

    // Create-only write (expectedRevision null).
    ok(
        &r,
        "host/file/writeTextFile",
        json!({"path": fp, "content": "hello world", "expectedRevision": null}),
    );

    let read = ok(&r, "host/file/readTextFile", json!({"path": fp}));
    assert_eq!(read["content"], "hello world");
    assert_eq!(read["path"], json!(fp));
    let rev = read["revision"].as_str().unwrap().to_string();

    let stat = ok(&r, "host/file/stat", json!({"path": fp}));
    assert_eq!(stat["type"], json!("file"));

    let listing = ok(&r, "host/file/readdir", json!({"path": dir.s()}));
    let names: Vec<&str> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"hello.txt"), "listing: {names:?}");

    // Overwrite with the current revision keeps working and read reflects it.
    ok(
        &r,
        "host/file/writeTextFile",
        json!({"path": fp, "content": "v2", "expectedRevision": rev}),
    );
    // A stale revision is rejected.
    let stale = call(
        &r,
        "host/file/writeTextFile",
        json!({"path": fp, "content": "v3", "expectedRevision": rev}),
    );
    assert!(stale.is_err(), "stale revision write should fail");
    let read2 = ok(&r, "host/file/readTextFile", json!({"path": fp}));
    assert_eq!(read2["content"], "v2");
}

#[test]
fn file_resolve_and_check_exist() {
    let r = reg();
    let dir = TempDir::new("resolve");
    let sub = dir.path().join("a/b");
    fs::create_dir_all(&sub).unwrap();
    let resolved = ok(
        &r,
        "host/file/resolvePath",
        json!({"path": dir.path().join("a/./b/../b").to_string_lossy()}),
    );
    let got = resolved.as_str().unwrap().replace('\\', "/");
    let want = sub.to_string_lossy().replace('\\', "/");
    assert!(got.ends_with("a/b"), "resolved {got}, want suffix of {want}");

    let existing_file = sub.join("f.txt");
    fs::write(&existing_file, "x").unwrap();
    let missing = dir.path().join("nope.txt");
    let exists = ok(
        &r,
        "host/file/checkFilesExist",
        json!({"paths": [existing_file.to_string_lossy(), missing.to_string_lossy()]}),
    );
    let arr = exists.as_array().cloned().unwrap_or_else(|| {
        exists["results"].as_array().unwrap().clone()
    });
    assert_eq!(arr.len(), 2);
    let flag = |i: usize| arr[i]["exists"].as_bool().or(arr[i].as_bool());
    assert_eq!(flag(0), Some(true));
    assert_eq!(flag(1), Some(false));
}

#[test]
fn file_search_and_list_workspace() {
    let r = reg();
    let dir = TempDir::new("search");
    fs::write(dir.path().join("alpha_beta.rs"), "fn main() {}").unwrap();
    fs::write(dir.path().join("gamma.txt"), "hello").unwrap();

    let res = ok(
        &r,
        "host/file/searchWorkspaceFiles",
        json!({"rootPath": dir.s(), "query": "alpha"}),
    );
    let text = res.to_string();
    assert!(text.contains("alpha_beta.rs"), "search result: {text}");

    let len = ok(
        &r,
        "host/file/listWorkspaceFilesLength",
        json!({"rootPath": dir.s()}),
    );
    let n = len
        .as_u64()
        .or_else(|| len["length"].as_u64())
        .or_else(|| len["count"].as_u64())
        .unwrap_or_else(|| panic!("unexpected length shape: {len}"));
    assert!(n >= 2, "workspace length {n}");
}

// ----------------------------------------------------------------------- git

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git binary");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo() -> TempDir {
    let dir = TempDir::new("git");
    git(dir.path(), &["init", "-b", "main"]);
    git(dir.path(), &["config", "user.email", "test@example.com"]);
    git(dir.path(), &["config", "user.name", "Test"]);
    fs::write(dir.path().join("tracked.txt"), "one\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-m", "initial"]);
    dir
}

#[test]
fn git_status_changes_stage_commit_flow() {
    let r = reg();
    let dir = init_repo();
    let ws = dir.s();

    // Clean repo summary.
    let summary = ok(
        &r,
        "host/git/getRepositorySummary",
        json!({"workspacePath": ws}),
    );
    assert_eq!(summary["branchName"], json!("main"));

    // Modify + add untracked.
    fs::write(dir.path().join("tracked.txt"), "one\ntwo\n").unwrap();
    fs::write(dir.path().join("new.txt"), "new\n").unwrap();

    let changes = ok(
        &r,
        "host/git/getChanges",
        json!({"workspacePath": ws, "sourceId": "unstaged"}),
    );
    let text = changes.to_string();
    assert!(text.contains("tracked.txt"), "changes: {text}");

    // Stage tracked.txt, commit staged only.
    ok(
        &r,
        "host/git/stagePaths",
        json!({"workspacePath": ws, "paths": ["tracked.txt"]}),
    );
    let committed = ok(
        &r,
        "host/git/commit",
        json!({"workspacePath": ws, "message": "second", "stagedOnly": true}),
    );
    assert!(committed.is_null() || committed.is_object());

    let log = Command::new("git")
        .args(["log", "--oneline"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&log.stdout).into_owned();
    assert!(log.contains("second"), "log: {log}");
    // tracked.txt is committed; unstaged no longer lists it.
    let after = ok(
        &r,
        "host/git/getChanges",
        json!({"workspacePath": ws, "sourceId": "unstaged"}),
    );
    assert!(
        !after.to_string().contains("tracked.txt"),
        "after: {after}"
    );
}

#[test]
fn git_diff_branches_and_identity() {
    let r = reg();
    let dir = init_repo();
    let ws = dir.s();

    fs::write(dir.path().join("tracked.txt"), "one\nchanged\n").unwrap();
    let diff = ok(
        &r,
        "host/git/getDiff",
        json!({"workspacePath": ws, "path": "tracked.txt"}),
    );
    let dtext = diff.to_string();
    assert!(dtext.contains("changed"), "diff: {dtext}");

    let branches = ok(
        &r,
        "host/git/getLocalBranches",
        json!({"workspacePath": ws}),
    );
    assert!(branches.to_string().contains("main"));

    ok(
        &r,
        "host/git/createBranchAndSwitch",
        json!({"workspacePath": ws, "branchName": "feature"}),
    );
    let summary = ok(
        &r,
        "host/git/getRepositorySummary",
        json!({"workspacePath": ws}),
    );
    assert_eq!(summary["branchName"], json!("feature"));
    ok(
        &r,
        "host/git/switchBranch",
        json!({"workspacePath": ws, "targetBranchName": "main"}),
    );

    let identity = ok(&r, "host/git/getIdentity", json!({"workspacePath": ws}));
    assert_eq!(identity["userEmail"], json!("test@example.com"));
}

#[test]
fn git_not_a_repo_is_clean_error() {
    let r = reg();
    let dir = TempDir::new("nogit");
    // Original behavior: a non-repo workspace still resolves, flagged isRepository:false.
    let v = ok(
        &r,
        "host/git/getRepositorySummary",
        json!({"workspacePath": dir.s()}),
    );
    assert_eq!(v["isRepository"], json!(false));
}

// ------------------------------------------------------------------ terminal

#[test]
fn terminal_create_write_read_dispose() {
    let r = reg();
    let dir = TempDir::new("term");

    let created = ok(
        &r,
        "host/terminal/create",
        json!({"cols": 80, "rows": 24, "cwd": dir.s()}),
    );
    eprintln!("step: created");
    let id = created["id"].as_str().unwrap().to_string();
    assert!(created["shell"].as_str().unwrap().starts_with('/'));

    ok(
        &r,
        "host/terminal/write",
        json!({"id": id, "data": "echo REEV_TERMINAL_OK\n"}),
    );

    eprintln!("step: written");
    // Non-destructive offset read: poll the full retained buffer until the
    // marker shows up (bounded). Data is base64 (terminal-gaps contract).
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    let mut seen = String::new();
    for _ in 0..50 {
        let out = ok(&r, "host/terminal/read", json!({"id": id}));
        seen = String::from_utf8_lossy(
            &B64.decode(out["data"].as_str().unwrap_or("")).unwrap_or_default(),
        )
        .into_owned();
        if seen.contains("REEV_TERMINAL_OK") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(seen.contains("REEV_TERMINAL_OK"), "terminal output: {seen:?}");
    eprintln!("step: read done");
    ok(&r, "host/terminal/dispose", json!({"id": id}));
    eprintln!("step: disposed");
    let err = call(&r, "host/terminal/read", json!({"id": id})).unwrap_err();
    assert!(err.0.starts_with("fault."));
}

// ------------------------------------------------------------------- watcher

#[test]
fn watcher_detects_created_file() {
    let r = reg();
    let dir = TempDir::new("watch");

    let w = ok(&r, "host/file-watcher/watch", json!({"path": dir.s()}));
    let id = w["id"].as_str().unwrap().to_string();

    std::thread::sleep(std::time::Duration::from_millis(300));
    fs::write(dir.path().join("watched.txt"), "x").unwrap();

    let mut found = false;
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let out = ok(&r, "host/file-watcher/poll", json!({"id": id}));
        for e in out["events"].as_array().unwrap() {
            if e["path"].as_str().unwrap_or("").contains("watched.txt") {
                found = true;
            }
        }
        if found {
            break;
        }
    }
    ok(&r, "host/file-watcher/unwatch", json!({"id": id}));
    assert!(found, "watcher never reported watched.txt");
}

// --------------------------------------------------------------- dispatching

#[test]
fn unknown_channel_and_command_codes() {
    let r = reg();
    let e = call(&r, "host/nope/x", json!({})).unwrap_err();
    assert_eq!(e.0, "fault.service.unknownChannel");
    let e = call(&r, "host/git/nope", json!({})).unwrap_err();
    assert_eq!(e.0, "fault.service.unknownCommand");
    let e = call(&r, "host/file/readdir", json!({})).unwrap_err();
    assert!(
        e.0 == "proto.invalidPayload" || e.0.starts_with("fault.file"),
        "missing param code: {:?}",
        e
    );
}

// ------------------------------------------------------------- new channels

/// Tests that mutate process env (HOME / ZCODE_DATA_BASE_DIR) serialize on this.
static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Restores an environment variable to its previous value when it goes out of
/// scope, including while unwinding from a panic. A test that points HOME or
/// ZCODE_DATA_BASE_DIR at a temp dir must not leak that value: the temp dir is
/// deleted when the test ends, so a later test in the same process would see a
/// path that no longer exists. That is what made review_commit_flow fail with
/// "Author identity unknown" - git could not read ~/.gitconfig under a HOME
/// that had already been deleted. ENV_LOCK serialises these tests; it does not
/// undo their env changes. This guard does.
struct EnvGuard {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn set(key: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let prev = std::env::var_os(key);
        std::env::set_var(key, value);
        Self { key, prev }
    }

    #[allow(dead_code)]
    fn remove(key: &'static str) -> Self {
        let prev = std::env::var_os(key);
        std::env::remove_var(key);
        Self { key, prev }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match self.prev.take() {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

#[test]
fn media_preview_prepare_inline_and_kind_mismatch() {
    let r = reg();
    let dir = TempDir::new("media");
    let f = dir.path().join("clip.mp4");
    fs::write(&f, b"\x00\x00\x00\x18ftypmp42").unwrap();
    let v = ok(
        &r,
        "host/media-preview/prepare",
        json!({"path": f.to_string_lossy(), "expectedKind": "video"}),
    );
    assert_eq!(v["kind"], json!("inline"));
    assert_eq!(v["mediaType"], json!("video/mp4"));
    let err = call(
        &r,
        "host/media-preview/prepare",
        json!({"path": f.to_string_lossy(), "expectedKind": "audio"}),
    )
    .unwrap_err();
    assert!(err.0.starts_with("fault."));
    let err = call(
        &r,
        "host/media-preview/prepare",
        json!({"path": dir.path().join("x.txt").to_string_lossy(), "expectedKind": "video"}),
    )
    .unwrap_err();
    assert!(err.1.contains("Unsupported media preview format"));
}

#[test]
fn memory_user_round_trip_and_project_catalog() {
    let _env = ENV_LOCK.lock().unwrap();
    let r = reg();
    let home = TempDir::new("memhome");
    let data = TempDir::new("memdata");
    // Point $HOME and ZCODE_DATA_BASE_DIR at temp dirs (single-threaded tests).
    let _home_env = EnvGuard::set("HOME", home.path());
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());

    // No memory yet.
    let v = ok(
        &r,
        "host/memory/loadMemory",
        json!({"workspacePath": ".", "agentId": "claude"}),
    );
    assert_eq!(v["memory"], json!(Value::Null));

    ok(
        &r,
        "host/memory/saveMemory",
        json!({"workspacePath": ".", "agentId": "claude", "config": {"content": "remember this", "enabled": true}}),
    );
    let v = ok(
        &r,
        "host/memory/loadMemory",
        json!({"workspacePath": ".", "agentId": "claude"}),
    );
    assert_eq!(v["memory"]["content"], json!("remember this"));

    let d = ok(&r, "host/memory/getUserMemoryDirectory", json!({}));
    assert!(d["path"].as_str().unwrap().ends_with(".claude/memory"));

    // Project memories catalog.
    let ws_dir = data
        .path()
        .join(".zcode/cli/memories/projects/demo-0123456789abcdef/memory");
    fs::create_dir_all(&ws_dir).unwrap();
    fs::write(ws_dir.join("MEMORY.md"), "index body").unwrap();
    fs::write(ws_dir.join("notes.md"), "note body").unwrap();
    fs::write(ws_dir.join("skip.txt"), "not md").unwrap();

    let list = ok(&r, "host/memory/listProjectMemories", json!({}));
    let arr = list.as_array().unwrap();
    assert_eq!(arr.len(), 1, "list: {list}");
    assert_eq!(arr[0]["id"], json!("demo-0123456789abcdef"));
    assert_eq!(arr[0]["label"], json!("demo"));
    let files = arr[0]["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["kind"], json!("index")); // index sorts first

    let read = ok(
        &r,
        "host/memory/readProjectMemoryFile",
        json!({"workspaceId": "demo-0123456789abcdef", "fileName": "notes.md"}),
    );
    assert_eq!(read["content"], json!("note body"));

    // Path traversal is rejected.
    let err = call(
        &r,
        "host/memory/readProjectMemoryFile",
        json!({"workspaceId": "..", "fileName": "notes.md"}),
    )
    .unwrap_err();
    assert!(err.1.contains("Invalid Project Memory path"));
    // Non-md names are rejected.
    let err = call(
        &r,
        "host/memory/readProjectMemoryFile",
        json!({"workspaceId": "demo-0123456789abcdef", "fileName": "skip.txt"}),
    )
    .unwrap_err();
    assert!(err.1.contains("Invalid Project Memory path"));

    // The user-memory half follows ZCODE_DATA_BASE_DIR (the app sandbox on Android), not $HOME:
    // HOME here is a different temp dir, so a path under `data` is the fix and a path under `home`
    // is the bug this pins.
    let d = ok(&r, "host/memory/getUserMemoryDirectory", json!({}));
    let user_dir = d["path"].as_str().unwrap();
    assert!(user_dir.starts_with(&*data.path().to_string_lossy()), "user memory must live under the data dir: {user_dir}");
    assert!(user_dir.ends_with(".claude/memory"));

    // The agent's own memory (FileMemoryStore layout) is what the viewer shows: markdown only,
    // relative paths, and it says when it had to cut something.
    let agent = data.path().join("agent/memory/proj-9f8e7d6c5b");
    fs::create_dir_all(&agent).unwrap();
    fs::write(agent.join("notes.md"), "the agent remembers this").unwrap();
    fs::write(agent.join("skip.txt"), "not markdown").unwrap();
    let v = ok(&r, "host/memory/listAgentMemory", json!({}));
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "listAgentMemory: {v}");
    assert_eq!(files[0]["path"], json!("proj-9f8e7d6c5b/notes.md"));
    assert_eq!(files[0]["body"], json!("the agent remembers this"));
    assert!(files[0]["updatedAt"].as_f64().unwrap() > 0.0);
    assert_eq!(v["truncated"], json!(false));
}

#[test]
fn system_info_and_probe_localhost() {
    let r = reg();
    let info = ok(&r, "host/system/info", json!({}));
    assert!(info["platform"].is_string());
    let shells = ok(&r, "host/system/listIntegratedTerminalShells", json!({}));
    assert_eq!(shells, json!([])); // unix: original returns []

    // TCP probe against a real local listener.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let probe = ok(
        &r,
        "host/system/probeIntranet",
        json!({"targets": [{"kind": "tcp", "host": "127.0.0.1", "port": port}]}),
    );
    assert_eq!(probe["isIntranet"], json!(true));
    assert_eq!(probe["strategy"], json!("tcp-connect"));
    assert_eq!(probe["reachedTargetCount"], json!(1));

    // Closed port -> unreachable, still a structured result.
    let probe = ok(
        &r,
        "host/system/probeIntranet",
        json!({"targets": [{"kind": "tcp", "host": "127.0.0.1", "port": 1, "timeoutMs": 200, "attempts": 1}]}),
    );
    assert_eq!(probe["isIntranet"], json!(false));
    assert_eq!(probe["results"][0]["reachable"], json!(false));
}

#[test]
fn onboarding_record_lifecycle() {
    let _env = ENV_LOCK.lock().unwrap();
    let _r = reg();
    let data = TempDir::new("onb");
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
    let r = reg();

    let should = ok(&r, "host/onboarding-record/shouldOnboard", json!({"deviceMid": "dev-1"}));
    assert_eq!(should, json!(true));

    ok(
        &r,
        "host/onboarding-record/appendRecord",
        json!({"deviceMid": "dev-1", "entry": {"occupation": "developer", "interfaceMode": "chat", "memoryEnabled": true, "proactiveSuggestionsEnabled": false, "completedAt": "2026-12-01T00:00:00.000Z"}}),
    );
    let should = ok(&r, "host/onboarding-record/shouldOnboard", json!({"deviceMid": "dev-1"}));
    assert_eq!(should, json!(false));

    let latest = ok(&r, "host/onboarding-record/getLatestEntry", json!({}));
    assert_eq!(latest["occupation"], json!("developer"));
    assert_eq!(latest["uploadState"], json!("pending"));

    let patch = ok(&r, "host/onboarding-record/syncSettingsFromRecord", json!({}));
    assert_eq!(patch["onboardingOccupation"], json!("developer"));
    assert_eq!(patch["memoryEnabled"], json!(true));

    ok(
        &r,
        "host/onboarding-record/updateRecordPreferences",
        json!({"patch": {"memoryEnabled": false}}),
    );
    let latest = ok(&r, "host/onboarding-record/getLatestEntry", json!({}));
    assert_eq!(latest["memoryEnabled"], json!(false));

    let records = ok(&r, "host/onboarding-record/getRecords", json!({}));
    assert_eq!(records["version"], json!(2));
    assert_eq!(records["deviceMid"], json!("dev-1"));

    ok(&r, "host/onboarding-record/clearRecords", json!({}));
    let records = ok(&r, "host/onboarding-record/getRecords", json!({}));
    assert_eq!(records, json!(Value::Null));
}

#[test]
fn feedback_local_subset_and_unavailable_stubs() {
    let _env = ENV_LOCK.lock().unwrap();
    let data = TempDir::new("fb");
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
    let r = reg();

    let snap = ok(&r, "host/feedback/getDeviceSnapshot", json!({}));
    assert!(snap["osPlatform"].is_string());
    assert!(snap["appVersion"].is_string());

    // Today's log gets archived; yesterday's and non-log files don't.
    let logs = data.path().join(".zcode/v2/logs/sub");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join("app.log"), "line1\npassword: hunter2\n").unwrap();
    fs::write(logs.join("data.bin"), "nope").unwrap();
    let v = ok(&r, "host/feedback/prepareCompactLogArchive", json!({}));
    let path = v["path"].as_str().unwrap().to_string();
    assert!(path.ends_with("zcode-diagnostic-logs.zip"), "path: {path}");
    assert!(v["size"].as_u64().unwrap() > 0);
    // Redaction applied.
    let zf = fs::File::open(&path).unwrap();
    let mut zip = zip::ZipArchive::new(zf).unwrap();
    let mut names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().to_string()).collect();
    names.sort();
    assert!(names.iter().any(|n| n == "logs/sub/app.log"), "names: {names:?}");
    assert!(names.iter().any(|n| n == "about.txt"));
    let mut body = String::new();
    use std::io::Read as _;
    zip.by_name("logs/sub/app.log").unwrap().read_to_string(&mut body).unwrap();
    assert!(body.contains("line1"), "body: {body}");
    assert!(!body.contains("hunter2"), "redaction failed: {body}");

    ok(
        &r,
        "host/feedback/cleanupPreparedLogArchive",
        json!({"path": path}),
    );
    assert!(!Path::new(&path).exists());

    let err = call(&r, "host/feedback/list", json!({})).unwrap_err();
    assert_eq!(err.0, "fault.feedback.unavailable");
}

// ------------------------------------------------------------ git-checkpoint

fn sh(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn git_checkpoint_create_diff_restore_delete() {
    let _env = ENV_LOCK.lock().unwrap();
    let data = TempDir::new("gcdata");
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
    let r = reg();
    let repo = TempDir::new("gcrepo");
    let ws = fs::canonicalize(repo.path()).unwrap();
    let wsp = ws.to_string_lossy().to_string();
    sh(&ws, &["init", "-q"]);
    fs::write(ws.join("a.txt"), "one\n").unwrap();
    fs::write(ws.join("b.txt"), "keep\n").unwrap();
    sh(&ws, &["add", "."]);
    sh(&ws, &["commit", "-qm", "init"]);

    let c1 = ok(&r, "host/git-checkpoint/createCheckpoint", json!({"workspacePath": wsp}));
    assert_eq!(c1["scope"], json!("workspace"));
    let id1 = c1["checkpointId"].as_str().unwrap().to_string();
    assert!(c1["refName"].as_str().unwrap().starts_with("refs/zcode/checkpoints/"));

    // Change a file, add one, delete one -> second checkpoint.
    fs::write(ws.join("a.txt"), "two\nmore\n").unwrap();
    fs::write(ws.join("new.txt"), "n\n").unwrap();
    fs::remove_file(ws.join("b.txt")).unwrap();
    let c2 = ok(&r, "host/git-checkpoint/createCheckpoint", json!({"workspacePath": wsp}));
    let id2 = c2["checkpointId"].as_str().unwrap().to_string();

    // The client cannot draw a timeline without ids, and nothing enumerated the manifests: one JSON file
    // per checkpoint under <data>/.zcode/v2/checkpoints/<hash>/, read only by id until now. The file
    // channel cannot fill the gap either - readTextFile needs a path, and directory listing is gated to
    // workspace roots while these live under the app's data dir.
    let hash_dir = {
        let base = data.path().join(".zcode").join("v2").join("checkpoints");
        let mut dirs = fs::read_dir(&base).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir());
        let d = dirs.next().expect("one hash directory for one workspace");
        assert!(dirs.next().is_none(), "one workspace, one directory");
        d
    };
    // A bad file in the directory must be skipped, not fail the list: one corrupt write cannot hide the
    // timeline that is still there. Both shapes are covered - unparseable, and parseable but not a
    // workspace manifest.
    fs::write(hash_dir.join("0000-garbage.json"), "not json at all").unwrap();
    fs::write(hash_dir.join("0001-other-scope.json"), "{\"scope\":\"elsewhere\"}").unwrap();
    let listed = ok(&r, "host/git-checkpoint/listCheckpoints", json!({"workspacePath": wsp}));
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 2, "the two real manifests and neither junk file: {listed}");
    assert_eq!(rows[0]["checkpointId"], json!(id2), "newest first: {listed}");
    assert_eq!(rows[1]["checkpointId"], json!(id1), "{listed}");
    let created: Vec<u64> = rows.iter().map(|r| r["createdAt"].as_u64().unwrap()).collect();
    assert!(created[0] > created[1], "sorted by createdAt, descending: {listed}");
    // The row carries everything a timeline row needs, not just the id.
    assert_eq!(rows[0]["scope"], json!("workspace"));
    assert!(rows[0]["refName"].as_str().unwrap().starts_with("refs/zcode/checkpoints/"));
    assert_eq!(rows[0]["workspacePath"], json!(wsp));
    // A workspace with no checkpoints answers with an empty list rather than an error: "nothing yet" and
    // "this host cannot tell you" are different answers and only one of them is true here.
    let none = ok(&r, "host/git-checkpoint/listCheckpoints", json!({"workspacePath": "/nonexistent/reev-workspace"}));
    assert_eq!(none, json!([]));

    let diff = ok(
        &r,
        "host/git-checkpoint/diffCheckpoints",
        json!({"workspacePath": wsp, "fromCheckpointId": id1, "toCheckpointId": id2}),
    );
    let kinds: std::collections::BTreeMap<String, String> = diff["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["repoRelativePath"].as_str().unwrap().into(), f["kind"].as_str().unwrap().into()))
        .collect();
    assert_eq!(kinds["a.txt"], "modified");
    assert_eq!(kinds["new.txt"], "added");
    assert_eq!(kinds["b.txt"], "deleted");
    let a = diff["files"].as_array().unwrap().iter().find(|f| f["repoRelativePath"] == "a.txt").unwrap();
    assert_eq!(a["added"], json!(2));
    assert_eq!(a["removed"], json!(1));

    // Live worktree equals c2 -> restoring c2 -> c1 is conflict-free and reverts.
    let res = ok(
        &r,
        "host/git-checkpoint/restoreBetweenCheckpoints",
        json!({"workspacePath": wsp, "fromCheckpointId": id2, "toCheckpointId": id1}),
    );
    assert_eq!(res["success"], json!(true), "{res}");
    assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "one\n");
    assert_eq!(fs::read_to_string(ws.join("b.txt")).unwrap(), "keep\n");
    assert!(!ws.join("new.txt").exists());

    // Now the worktree is at c1. A user edit then makes restoring c2 -> c1 conflict.
    fs::write(ws.join("a.txt"), "user edit\n").unwrap();
    let res = ok(
        &r,
        "host/git-checkpoint/restoreBetweenCheckpoints",
        json!({"workspacePath": wsp, "fromCheckpointId": id2, "toCheckpointId": id1}),
    );
    assert_eq!(res["success"], json!(false));
    assert!(res["conflicts"].as_array().unwrap().iter().any(|c| c["reason"] == "content-mismatch"
        || c["reason"] == "unexpected-file-in-worktree"
        || c["reason"] == "missing-in-worktree"));
    // Nothing was overwritten.
    assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "user edit\n");

    // User's real index/branch untouched: no stray refs/heads, status shows only the edit.
    let st = std::process::Command::new("git").args(["status", "--porcelain"]).current_dir(&ws).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&st.stdout).trim(), "M a.txt");

    // Delete drops ref and manifest; second delete says it doesn't exist.
    ok(&r, "host/git-checkpoint/deleteCheckpoint", json!({"workspacePath": wsp, "checkpointId": id1}));
    let refs = std::process::Command::new("git")
        .args(["for-each-ref", "refs/zcode"])
        .current_dir(&ws)
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&refs.stdout).contains(&id1));
    let err = call(&r, "host/git-checkpoint/deleteCheckpoint", json!({"workspacePath": wsp, "checkpointId": id1})).unwrap_err();
    assert!(err.1.contains("Checkpoint does not exist"), "{err:?}");

    // Non-repo workspace is rejected with the original message.
    let plain = TempDir::new("gcplain");
    let err = call(&r, "host/git-checkpoint/createCheckpoint", json!({"workspacePath": plain.path().to_string_lossy()})).unwrap_err();
    assert!(err.1.contains("not inside a Git repository"), "{err:?}");
}

// ------------------------------------------------------------ review channel

#[test]
fn review_turn_summary_diff_and_hash() {
    let _env = ENV_LOCK.lock().unwrap();
    let data = TempDir::new("rvdata");
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
    let r = reg();
    let repo = TempDir::new("rvrepo");
    let ws = fs::canonicalize(repo.path()).unwrap();
    let wsp = ws.to_string_lossy().to_string();
    sh(&ws, &["init", "-q"]);
    fs::write(ws.join("a.txt"), "one\n").unwrap();
    sh(&ws, &["add", "."]);
    sh(&ws, &["commit", "-qm", "init"]);

    // Record a turn in the snapshots store the review channel reads.
    {
        use reev_snapshots::{Config, SnapshotStore};
        let mut store =
            SnapshotStore::open(&data.path().join("snapshots"), Config::default()).unwrap();
        store.begin_turn("s1", "turn-1", &ws).unwrap();
        fs::write(ws.join("a.txt"), "one\ntwo\n").unwrap();
        fs::write(ws.join("b.txt"), "new\n").unwrap();
        store.end_turn("s1", "turn-1").unwrap();
    }

    let summary = ok(&r, "host/review/turnSummary", json!({"turnId": "turn-1"}));
    assert_eq!(summary["turnId"], json!("turn-1"));
    assert_eq!(summary["sessionId"], json!("s1"));
    // sessionId-only resolves the latest turn (openReview navigation path).
    let summary2 = ok(&r, "host/review/turnSummary", json!({"sessionId": "s1"}));
    assert_eq!(summary2["turnId"], json!("turn-1"));
    let err = call(&r, "host/review/turnSummary", json!({"sessionId": "no-such-session"})).unwrap_err();
    assert_eq!(err.0, "fault.review.turnNotFound", "{err:?}");
    let err = call(&r, "host/review/turnSummary", json!({})).unwrap_err();
    assert_eq!(err.0, "proto.invalidPayload", "{err:?}");
    assert_eq!(summary["noGit"], json!(false));
    let files = summary["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{summary}");
    let a = files.iter().find(|f| f["path"] == "a.txt").unwrap();
    assert_eq!(a["kind"], json!("modified"));
    assert_eq!(a["added"], json!(1));
    assert_eq!(a["removed"], json!(0));
    assert_eq!(a["countsKnown"], json!(true));
    assert!(!a["hash"].as_str().unwrap().is_empty());
    let b = files.iter().find(|f| f["path"] == "b.txt").unwrap();
    assert_eq!(b["kind"], json!("added"));

    // The summary hash matches a fresh currentHash of the same file.
    let cur = ok(&r, "host/review/currentHash", json!({"workspacePath": wsp, "path": "a.txt"}));
    assert_eq!(cur["hash"], a["hash"]);

    // fileDiff returns a unified diff; unknown file/turn map to review codes.
    let diff = ok(&r, "host/review/fileDiff", json!({"turnId": "turn-1", "path": "a.txt"}));
    let text = diff["diff"].as_str().unwrap();
    assert!(text.contains("+two"), "{text}");
    let err = call(&r, "host/review/fileDiff", json!({"turnId": "turn-1", "path": "nope.txt"})).unwrap_err();
    assert_eq!(err.0, "fault.review.fileNotFound", "{err:?}");
    let err = call(&r, "host/review/turnSummary", json!({"turnId": "no-such-turn"})).unwrap_err();
    assert_eq!(err.0, "fault.review.turnNotFound", "{err:?}");

    // ---- write side ----
    // hunkPatch: header plus the single hunk; out of range is an error.
    let hp = ok(&r, "host/review/hunkPatch", json!({"turnId": "turn-1", "path": "a.txt", "hunk": 0}));
    let patch = hp["patch"].as_str().unwrap();
    assert!(patch.contains("--- a/a.txt"), "{patch}");
    assert!(patch.contains("+two"), "{patch}");
    let err = call(&r, "host/review/hunkPatch", json!({"turnId": "turn-1", "path": "a.txt", "hunk": 9})).unwrap_err();
    assert_eq!(err.0, "fault.review.failed", "{err:?}");

    // applyPatch dryRun accepts the reverse patch of the turn diff, and a
    // real reverse apply rewinds a.txt to its pre-turn content.
    let diff = ok(&r, "host/review/fileDiff", json!({"turnId": "turn-1", "path": "a.txt"}));
    let d = diff["diff"].as_str().unwrap();
    let res = ok(&r, "host/review/applyPatch", json!({"workspacePath": wsp, "patch": d, "reverse": true, "dryRun": true}));
    assert_eq!(res["ok"], json!(true), "{res}");
    let res = ok(&r, "host/review/applyPatch", json!({"workspacePath": wsp, "patch": d, "reverse": true}));
    assert_eq!(res["ok"], json!(true), "{res}");
    assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "one\n");
    // A non-applying patch is a failed ApplyResult, not an error.
    let res = ok(&r, "host/review/applyPatch", json!({"workspacePath": wsp, "patch": d, "reverse": true}));
    assert_eq!(res["ok"], json!(false));
    assert!(res["message"].is_string(), "{res}");
    // Redo the turn edit for the remaining steps.
    fs::write(ws.join("a.txt"), "one\ntwo\n").unwrap();

    // discard on the turn-added file removes it; on the modified file it
    // restores pre-turn content.
    let res = ok(&r, "host/review/discard", json!({"turnId": "turn-1", "path": "b.txt"}));
    assert_eq!(res["ok"], json!(true));
    assert!(!ws.join("b.txt").exists());
    fs::write(ws.join("b.txt"), "new\n").unwrap();
    let res = ok(&r, "host/review/discard", json!({"turnId": "turn-1", "path": "a.txt"}));
    assert_eq!(res["ok"], json!(true));
    assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "one\n");

    // Edits after the turn are restore conflicts; restore skips them without
    // overwrite and rewrites them with it.
    fs::write(ws.join("a.txt"), "user edit\n").unwrap();
    fs::write(ws.join("b.txt"), "user b\n").unwrap();
    let dry = ok(&r, "host/review/restoreDryRun", json!({"turnId": "turn-1"}));
    let kinds: std::collections::BTreeMap<String, String> = dry
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["path"].as_str().unwrap().into(), c["kind"].as_str().unwrap().into()))
        .collect();
    assert_eq!(kinds.len(), 2, "{dry}");
    assert_eq!(kinds["a.txt"], "modifiedSince");
    assert_eq!(kinds["b.txt"], "modifiedSince");
    let res = ok(&r, "host/review/restore", json!({"turnId": "turn-1"}));
    assert_eq!(res["ok"], json!(true));
    assert_eq!(res["skipped"].as_array().unwrap().len(), 2);
    assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "user edit\n");
    let res = ok(&r, "host/review/restore", json!({"turnId": "turn-1", "overwrite": true}));
    assert_eq!(res["ok"], json!(true), "{res}");
    assert_eq!(fs::read_to_string(ws.join("a.txt")).unwrap(), "one\n");
    assert!(!ws.join("b.txt").exists());
    // After the rewind the files differ from the end-of-turn record by
    // definition: the dry run reports them as changed-since-turn.
    let dry = ok(&r, "host/review/restoreDryRun", json!({"turnId": "turn-1"}));
    let kinds: std::collections::BTreeMap<String, String> = dry
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["path"].as_str().unwrap().into(), c["kind"].as_str().unwrap().into()))
        .collect();
    assert_eq!(kinds["a.txt"], "modifiedSince");
    assert_eq!(kinds["b.txt"], "deletedSince");
}

#[test]
fn review_commit_flow() {
    let _env = ENV_LOCK.lock().unwrap();
    let data = TempDir::new("rvdata2");
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
    let r = reg();
    let repo = TempDir::new("rvrepo2");
    let ws = fs::canonicalize(repo.path()).unwrap();
    let wsp = ws.to_string_lossy().to_string();
    sh(&ws, &["init", "-q"]);
    fs::write(ws.join("base.txt"), "base\n").unwrap();
    sh(&ws, &["add", "."]);
    sh(&ws, &["commit", "-qm", "init"]);

    {
        use reev_snapshots::{Config, SnapshotStore};
        let mut store =
            SnapshotStore::open(&data.path().join("snapshots"), Config::default()).unwrap();
        store.begin_turn("s1", "turn-c", &ws).unwrap();
        fs::write(ws.join("a.txt"), "alpha\n").unwrap();
        fs::write(ws.join("b.txt"), "beta\n").unwrap();
        store.end_turn("s1", "turn-c").unwrap();
    }

    // Deterministic message seed; a selection outside the turn fails.
    let msg = ok(&r, "host/review/generateCommitMessage", json!({"turnId": "turn-c", "paths": ["a.txt", "b.txt"]}));
    assert_eq!(msg["message"], json!("Update 2 files"));
    let msg = ok(&r, "host/review/generateCommitMessage", json!({"turnId": "turn-c", "paths": ["a.txt"]}));
    assert_eq!(msg["message"], json!("Update a.txt"));
    let err = call(&r, "host/review/generateCommitMessage", json!({"turnId": "turn-c", "paths": ["nope.txt"]})).unwrap_err();
    assert_eq!(err.0, "fault.review.failed", "{err:?}");

    // scanSecrets: clean staged diff -> no findings; staged secret -> finding
    // with kind/path/line only (no matched value).
    sh(&ws, &["add", "."]);
    let clean = ok(&r, "host/review/scanSecrets", json!({"workspacePath": wsp, "paths": ["a.txt", "b.txt"]}));
    assert_eq!(clean.as_array().unwrap().len(), 0);
    fs::write(ws.join("a.txt"), "alpha\naws_secret_access_key = \"AKIAIOSFODNN7EXAMPLE\"\n").unwrap();
    sh(&ws, &["add", "a.txt"]);
    let found = ok(&r, "host/review/scanSecrets", json!({"workspacePath": wsp, "paths": ["a.txt"]}));
    let findings = found.as_array().unwrap();
    assert!(!findings.is_empty(), "{found}");
    assert!(findings[0]["kind"].is_string());
    assert_eq!(findings[0]["path"], json!("a.txt"));
    assert!(findings[0].get("redacted").is_none(), "{found}");
    // Restore the clean file before committing.
    fs::write(ws.join("a.txt"), "alpha\n").unwrap();

    // commit: selected paths only, returns the new HEAD hash, never pushes.
    let res = ok(&r, "host/review/commit", json!({"workspacePath": wsp, "message": "turn changes", "paths": ["a.txt", "b.txt"]}));
    let hash = res["hash"].as_str().unwrap();
    assert_eq!(hash.len(), 40);
    let log = std::process::Command::new("git").args(["log", "-1", "--format=%s"]).current_dir(&ws).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "turn changes");
    let show = std::process::Command::new("git").args(["show", "--stat", "--format=", "HEAD"]).current_dir(&ws).output().unwrap();
    let shown = String::from_utf8_lossy(&show.stdout).to_string();
    assert!(shown.contains("a.txt") && shown.contains("b.txt"), "{shown}");
    let err = call(&r, "host/review/commit", json!({"workspacePath": wsp, "message": "  ", "paths": ["a.txt"]})).unwrap_err();
    assert_eq!(err.0, "proto.invalidPayload", "{err:?}");

    // Host hook (deterministic checks above already covered the fallback):
    // a registered hook wins and flags `generated`.
    reev_protocol::services::review_github::set_commit_message_gen(std::sync::Arc::new(
        |summary: &str| {
            assert!(summary.contains("a.txt"), "{summary}");
            Ok("hooked message".to_string())
        },
    ));
    let msg = ok(&r, "host/review/generateCommitMessage", json!({"turnId": "turn-c", "paths": ["a.txt", "b.txt"]}));
    assert_eq!(msg["message"], json!("hooked message"));
    assert_eq!(msg["generated"], json!(true));

    // hasGithubToken: no resolver registered in this process -> unavailable.
    let tok = ok(&r, "host/review/hasGithubToken", json!({}));
    assert_eq!(tok, json!({"available": false}));

    // createPullRequest/ciStatus without a token -> unavailable, never a panic.
    sh(&ws, &["remote", "add", "origin", "git@github.com:owner/repo.git"]);
    let err = call(&r, "host/review/createPullRequest", json!({"workspacePath": wsp, "title": "t", "head": "b"})).unwrap_err();
    assert_eq!(err.0, "fault.review.unavailable", "{err:?}");
    let err = call(&r, "host/review/ciStatus", json!({"workspacePath": wsp, "ref": "HEAD"})).unwrap_err();
    assert_eq!(err.0, "fault.review.unavailable", "{err:?}");
}

// ------------------------------------------------------------ git blame/worktree

#[test]
fn git_blame_and_worktrees() {
    let r = reg();
    let repo = TempDir::new("gbwrepo");
    let ws = fs::canonicalize(repo.path()).unwrap();
    let wsp = ws.to_string_lossy().to_string();
    sh(&ws, &["init", "-q"]);
    fs::write(ws.join("a.txt"), "one\ntwo\n").unwrap();
    sh(&ws, &["add", "."]);
    sh(&ws, &["commit", "-qm", "init"]);

    // blame: committed lines carry the commit hash and author.
    let lines = ok(&r, "host/git/blame", json!({"workspacePath": wsp, "path": "a.txt"}));
    let lines = lines.as_array().unwrap();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["line"], json!(1));
    assert_eq!(lines[0]["author"], json!("t"));
    assert_eq!(lines[0]["summary"], json!("init"));
    assert_eq!(lines[0]["text"], json!("one"));
    assert!(lines[0]["authoredAtMs"].as_i64().unwrap() > 0);
    assert_eq!(lines[0]["boundary"], json!(true));
    assert_ne!(lines[0]["hash"].as_str().unwrap(), "0".repeat(40));

    // An uncommitted line keeps git's all-zero hash; rev pins the blame.
    fs::write(ws.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let lines = ok(&r, "host/git/blame", json!({"workspacePath": wsp, "path": "a.txt"}));
    let lines = lines.as_array().unwrap();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[2]["hash"].as_str().unwrap(), "0".repeat(40));
    let rev_lines = ok(&r, "host/git/blame", json!({"workspacePath": wsp, "path": "a.txt", "rev": "HEAD"}));
    assert_eq!(rev_lines.as_array().unwrap().len(), 2);
    // Unknown path surfaces git's message.
    let err = call(&r, "host/git/blame", json!({"workspacePath": wsp, "path": "nope.txt"})).unwrap_err();
    assert!(!err.1.is_empty(), "{err:?}");

    // listWorktrees: one main, current.
    let list = ok(&r, "host/git/listWorktrees", json!({"workspacePath": wsp}));
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["isMain"], json!(true));
    assert_eq!(list[0]["isCurrent"], json!(true));
    assert!(list[0]["branch"].is_string());

    // addWorktree with -b creates the branch and the worktree.
    let wt_path = ws.parent().unwrap().join("gbwrepo-feature-x");
    let wt = wt_path.to_string_lossy().to_string();
    ok(&r, "host/git/addWorktree", json!({"workspacePath": wsp, "path": wt, "branch": "feature-x", "createBranch": true}));
    assert!(wt_path.join("a.txt").exists());
    let list = ok(&r, "host/git/listWorktrees", json!({"workspacePath": wsp}));
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let wt_entry = list.iter().find(|e| e["path"].as_str().unwrap().contains("feature-x")).unwrap();
    assert_eq!(wt_entry["branch"], json!("feature-x"));
    assert_eq!(wt_entry["isMain"], json!(false));
    assert_eq!(wt_entry["isCurrent"], json!(false));

    // Re-adding the same branch elsewhere -> branch-in-other-worktree.
    let other = ws.parent().unwrap().join("gbwrepo-dupe").to_string_lossy().to_string();
    let err = call(&r, "host/git/addWorktree", json!({"workspacePath": wsp, "path": other, "branch": "feature-x", "createBranch": false})).unwrap_err();
    assert_eq!(err.0, "branch-in-other-worktree", "{err:?}");

    // Dirty worktree refuses removal with git's message; force removes.
    fs::write(wt_path.join("dirty.txt"), "d\n").unwrap();
    let err = call(&r, "host/git/removeWorktree", json!({"workspacePath": wsp, "path": wt})).unwrap_err();
    assert!(!err.1.is_empty(), "{err:?}");
    ok(&r, "host/git/removeWorktree", json!({"workspacePath": wsp, "path": wt, "force": true}));
    assert!(!wt_path.exists());
    let list = ok(&r, "host/git/listWorktrees", json!({"workspacePath": wsp}));
    assert_eq!(list.as_array().unwrap().len(), 1);
}

// --------------------------------------------------------------- git conflict API

/// Repo with a real merge conflict in file.txt (default marker style).
fn init_conflict_repo(diff3: bool) -> TempDir {
    let dir = TempDir::new("gitconflict");
    git(dir.path(), &["init", "-b", "main"]);
    git(dir.path(), &["config", "user.email", "test@example.com"]);
    git(dir.path(), &["config", "user.name", "Test"]);
    if diff3 {
        git(dir.path(), &["config", "merge.conflictStyle", "diff3"]);
    }
    fs::write(dir.path().join("file.txt"), "start\nbase\nend\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-m", "base"]);
    git(dir.path(), &["checkout", "-b", "feature"]);
    fs::write(dir.path().join("file.txt"), "start\ntheirs\nend\n").unwrap();
    git(dir.path(), &["commit", "-am", "theirs"]);
    git(dir.path(), &["checkout", "main"]);
    fs::write(dir.path().join("file.txt"), "start\nours\nend\n").unwrap();
    git(dir.path(), &["commit", "-am", "ours"]);
    let out = Command::new("git")
        .args(["merge", "feature"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(!out.status.success(), "merge must conflict");
    dir
}

#[test]
fn git_conflict_list_hunks_resolve_mark_flow() {
    let r = reg();
    let dir = init_conflict_repo(false);
    let ws = dir.s();

    let listed = ok(&r, "host/git/listConflicts", json!({"workspacePath": ws}));
    assert_eq!(listed, json!([{"path": "file.txt", "hunkCount": 1, "resolvedCount": 0}]));

    let hunks = ok(
        &r,
        "host/git/getConflictHunks",
        json!({"workspacePath": ws, "path": "file.txt"}),
    );
    let hunk = &hunks[0];
    assert_eq!(hunk["index"], json!(0));
    assert_eq!(hunk["oursText"], json!("ours\n"));
    assert_eq!(hunk["theirsText"], json!("theirs\n"));
    assert_eq!(hunk["baseText"], Value::Null);
    assert_eq!(hunk["oursLabel"], json!("HEAD"));
    assert_eq!(hunk["theirsLabel"], json!("feature"));
    assert_eq!(hunk["choice"], Value::Null);

    // markResolved before all hunks resolved is rejected.
    let e = call(&r, "host/git/markResolved", json!({"workspacePath": ws, "path": "file.txt"}))
        .unwrap_err();
    assert_eq!(e.0, "git.conflict.error");

    // Unknown hunk and bad choice are rejected; resolveHunk never stages.
    assert!(call(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 9, "choice": "ours"})).is_err());
    assert!(call(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 0, "choice": "nope"})).is_err());
    // manual requires manualText.
    assert!(call(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 0, "choice": "manual"})).is_err());

    // Idempotent choice replacement.
    ok(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 0, "choice": "ours"}));
    ok(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 0, "choice": "manual", "manualText": "merged\n"}));
    let hunks = ok(&r, "host/git/getConflictHunks", json!({"workspacePath": ws, "path": "file.txt"}));
    assert_eq!(hunks[0]["choice"], json!("manual"));
    assert_eq!(hunks[0]["manualText"], json!("merged\n"));

    // Not staged before markResolved: index still unmerged.
    let st = Command::new("git").args(["ls-files", "-u"]).current_dir(dir.path()).output().unwrap();
    assert!(!st.stdout.is_empty(), "resolveHunk must not stage");

    let listed = ok(&r, "host/git/listConflicts", json!({"workspacePath": ws}));
    assert_eq!(listed[0]["resolvedCount"], json!(1));

    // markResolved writes the merged file and stages it.
    ok(&r, "host/git/markResolved", json!({"workspacePath": ws, "path": "file.txt"}));
    let content = fs::read_to_string(dir.path().join("file.txt")).unwrap();
    assert_eq!(content, "start\nmerged\nend\n");
    let st = Command::new("git").args(["ls-files", "-u"]).current_dir(dir.path()).output().unwrap();
    assert!(st.stdout.is_empty(), "file staged after markResolved");
    let cached = Command::new("git").args(["diff", "--cached", "--name-only"]).current_dir(dir.path()).output().unwrap();
    assert!(String::from_utf8_lossy(&cached.stdout).contains("file.txt"));

    // Session cleared: no conflicts left.
    let listed = ok(&r, "host/git/listConflicts", json!({"workspacePath": ws}));
    assert_eq!(listed, json!([]));
}

#[test]
fn git_conflict_both_and_diff3_base_and_stale_file() {
    let r = reg();
    let dir = init_conflict_repo(true);
    let ws = dir.s();

    let hunks = ok(&r, "host/git/getConflictHunks", json!({"workspacePath": ws, "path": "file.txt"}));
    assert_eq!(hunks[0]["baseText"], json!("base\n"));

    // Stale-file guard: touching the file invalidates the session for resolveHunk.
    let before = fs::read_to_string(dir.path().join("file.txt")).unwrap();
    fs::write(dir.path().join("file.txt"), format!("{before}extra\n")).unwrap();
    let e = call(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 0, "choice": "both"}))
        .unwrap_err();
    assert_eq!(e.0, "git.conflict.error");
    // Re-opening re-reads the file; the appended line has no markers.
    let hunks = ok(&r, "host/git/getConflictHunks", json!({"workspacePath": ws, "path": "file.txt"}));
    assert_eq!(hunks[0]["choice"], Value::Null);
    ok(&r, "host/git/resolveHunk", json!({"workspacePath": ws, "path": "file.txt", "hunkIndex": 0, "choice": "both"}));
    ok(&r, "host/git/markResolved", json!({"workspacePath": ws, "path": "file.txt"}));
    let content = fs::read_to_string(dir.path().join("file.txt")).unwrap();
    assert_eq!(content, "start\nours\ntheirs\nend\nextra\n");
}

#[test]
fn git_conflict_non_repo_and_missing_file() {
    let r = reg();
    let dir = TempDir::new("gitconflict-none");
    let listed = ok(&r, "host/git/listConflicts", json!({"workspacePath": dir.s()}));
    assert_eq!(listed, json!([]));
    let dir = init_conflict_repo(false);
    let ws = dir.s();
    let e = call(&r, "host/git/getConflictHunks", json!({"workspacePath": ws, "path": "missing.txt"}))
        .unwrap_err();
    assert_eq!(e.0, "git.conflict.error");
    let e = call(&r, "host/git/getConflictHunks", json!({"workspacePath": ws, "path": "../outside.txt"}))
        .unwrap_err();
    assert_eq!(e.0, "git.conflict.error");
}

// ------------------------------------------------- git commit-graph cursor

fn graph_hashes(v: &Value) -> Vec<String> {
    v["commits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["hash"].as_str().unwrap().to_string())
        .collect()
}

/// Build a repo by streaming `commits` fast-import blocks. `blocks` yields
/// (branch, from_mark, merge_mark, file_name) per commit; marks are 1-based.
fn fast_import(dir: &Path, spec: &str) {
    git(dir, &["init", "-b", "main"]);
    let f = dir.join("import.stream");
    fs::write(&f, spec).unwrap();
    let inp = fs::File::open(&f).unwrap();
    let out = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir)
        .stdin(Stdio::from(inp))
        .output()
        .expect("git fast-import");
    fs::remove_file(&f).ok();
    assert!(
        out.status.success(),
        "fast-import failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Linear history: n commits on main, committer dates strictly increasing so
/// --date-order enumeration is deterministic (newest first).
fn linear_spec(n: usize) -> String {
    let mut s = String::with_capacity(n * 170);
    s.push_str("reset refs/heads/main\n");
    for i in 1..=n {
        let msg = format!("c{i:05}");
        let content = format!("{i}\n");
        s.push_str("commit refs/heads/main\n");
        s.push_str(&format!("mark :{i}\n"));
        s.push_str(&format!(
            "committer Test <test@example.com> {} +0000\n",
            1_000_000_000 + i
        ));
        s.push_str(&format!("data {}\n{}\n", msg.len(), msg));
        if i > 1 {
            s.push_str(&format!("from :{}\n", i - 1));
        }
        s.push_str(&format!(
            "M 644 inline file.txt\ndata {}\n{}\n",
            content.len(),
            content
        ));
    }
    s
}

#[test]
fn git_commit_graph_cursor_linear_50k() {
    let r = reg();
    let dir = TempDir::new("gitgraph50k");
    fast_import(dir.path(), &linear_spec(50_000));
    let ws = dir.s();

    // Page 1: newest 50, more available.
    let page1 = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 50}),
    );
    let p1 = graph_hashes(&page1);
    assert_eq!(p1.len(), 50);
    assert_eq!(page1["hasMore"], json!(true));

    // Page 2: cursor seeded at the last hash of page 1 equals skip-based page.
    let skip2 = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 50, "skip": 50}),
    );
    let cur2 = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 50, "afterHash": p1[49]}),
    );
    assert_eq!(graph_hashes(&skip2), graph_hashes(&cur2));
    assert_eq!(cur2["hasMore"], json!(true));
    // No overlap between consecutive cursor pages.
    assert!(!graph_hashes(&cur2).contains(&p1[49]));

    // Deep page: skip 49_800 re-walk vs cursor continuation below index 49_799.
    let pivot = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 1, "skip": 49_799}),
    );
    let pivot_hash = graph_hashes(&pivot)[0].clone();
    let skip_deep = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 100, "skip": 49_800}),
    );
    let cur_deep = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 100, "afterHash": pivot_hash}),
    );
    assert_eq!(graph_hashes(&skip_deep), graph_hashes(&cur_deep));
    assert_eq!(cur_deep["commits"].as_array().unwrap().len(), 100);
    assert_eq!(cur_deep["hasMore"], json!(true));

    // Tail: cursor at the second-oldest commit returns exactly the root.
    let tail = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 5, "skip": 49_998}),
    );
    let tail_hashes = graph_hashes(&tail);
    assert_eq!(tail_hashes.len(), 2);
    let cur_tail = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 5, "afterHash": tail_hashes[0]}),
    );
    assert_eq!(graph_hashes(&cur_tail), vec![tail_hashes[1].clone()]);
    assert_eq!(cur_tail["hasMore"], json!(false));

    // Root cursor: nothing below the root.
    let cur_root = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 5, "afterHash": tail_hashes[1]}),
    );
    assert_eq!(cur_root["commits"].as_array().unwrap().len(), 0);
    assert_eq!(cur_root["hasMore"], json!(false));

    // skip composes with the cursor: skip applies below the cursor.
    let cur_skip = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 3, "afterHash": tail_hashes[0], "skip": 0}),
    );
    assert_eq!(graph_hashes(&cur_skip), vec![tail_hashes[1].clone()]);
}

#[test]
fn git_commit_graph_cursor_malformed_and_unknown() {
    let r = reg();
    let dir = init_repo();
    let ws = dir.s();

    // Malformed cursor values are rejected.
    for bad in ["zz", "abc", "g123", "12 34"] {
        let e = call(
            &r,
            "host/git/getCommitGraph",
            json!({"workspacePath": ws, "afterHash": bad}),
        )
        .unwrap_err();
        assert_eq!(e.1, "afterHash");
    }
    let long = "a".repeat(65);
    let e = call(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "afterHash": long}),
    )
    .unwrap_err();
    assert_eq!(e.1, "afterHash");
    // Non-string afterHash is rejected rather than silently ignored.
    call(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "afterHash": 123}),
    )
    .unwrap_err();
    // Null and empty are treated as absent.
    let v = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "afterHash": null}),
    );
    assert_eq!(v["commits"].as_array().unwrap().len(), 1);
    let v = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "afterHash": "  "}),
    );
    assert_eq!(v["commits"].as_array().unwrap().len(), 1);

    // Well-formed but unknown hash faults via the git channel (UI falls back
    // to a skip-based reload).
    let unknown = "f".repeat(40);
    call(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "afterHash": unknown}),
    )
    .unwrap_err();
}

#[test]
fn git_commit_graph_cursor_maxcount_clamped() {
    let r = reg();
    let dir = TempDir::new("gitgraph-clamp");
    fast_import(dir.path(), &linear_spec(300));
    let ws = dir.s();
    let page1 = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 1}),
    );
    let cur = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 50_000, "afterHash": graph_hashes(&page1)[0]}),
    );
    assert_eq!(cur["commits"].as_array().unwrap().len(), 200);
    assert_eq!(cur["hasMore"], json!(true));
}

#[test]
fn git_commit_graph_cursor_merged_branch_equivalence() {
    // main: A - B ----- M
    //            \     /
    // side:       S1 - S2
    // Committer dates strictly increasing: A=100..M=500, so newest-first
    // enumeration is M, S2, S1, B, A.
    let r = reg();
    let dir = TempDir::new("gitgraph-merge");
    let mut spec = String::from("reset refs/heads/main\n");
    let mut mark = 0usize;
    let mut push_commit = |branch: &str, from: Option<usize>, merge: Option<usize>, name: &str, spec: &mut String| {
        mark += 1;
        spec.push_str(&format!("commit refs/heads/{branch}\nmark :{mark}\n"));
        spec.push_str(&format!(
            "committer Test <test@example.com> {} +0000\n",
            1_000_000_100 + mark * 100
        ));
        spec.push_str(&format!("data {}\n{}\n", name.len(), name));
        if let Some(f) = from {
            spec.push_str(&format!("from :{f}\n"));
        }
        if let Some(m) = merge {
            spec.push_str(&format!("merge :{m}\n"));
        }
        spec.push_str(&format!(
            "M 644 inline {name}.txt\ndata {}\n{}\n",
            name.len(),
            name
        ));
        mark
    };
    let a = push_commit("main", None, None, "A", &mut spec);
    let b = push_commit("main", Some(a), None, "B", &mut spec);
    let s1 = push_commit("side", Some(a), None, "S1", &mut spec);
    let s2 = push_commit("side", Some(s1), None, "S2", &mut spec);
    let _m = push_commit("main", Some(b), Some(s2), "M", &mut spec);
    fast_import(dir.path(), &spec);
    let ws = dir.s();

    // Full multi-ref enumeration (skip walk): M, S2, S1, B, A by date order.
    let full = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 10}),
    );
    let all = graph_hashes(&full);
    assert_eq!(all.len(), 5);
    assert_eq!(full["hasMore"], json!(false));
    let (m, s2h, s1h, bh, ah) = (all[0].clone(), all[1].clone(), all[2].clone(), all[3].clone(), all[4].clone());
    // Sanity: the merge has two parents, B and S2.
    let m_commit = &full["commits"][0];
    assert_eq!(m_commit["parents"].as_array().unwrap().len(), 2);

    // Cursor at M: M's ancestry covers the whole tail, so the cursor walk is
    // exactly the skip walk below M.
    let cur = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 10, "afterHash": m}),
    );
    assert_eq!(graph_hashes(&cur), vec![s2h.clone(), s1h.clone(), bh.clone(), ah.clone()]);

    // Cursor at B: B's ancestry covers everything below B. Exact.
    let cur = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 10, "afterHash": bh}),
    );
    assert_eq!(graph_hashes(&cur), vec![ah.clone()]);

    // Cursor at S2 (documented caveat): the walk follows S2's ancestry, so it
    // yields S1, A in date order. B interleaves by date on the main lane and
    // is not re-listed; the exhaustive skip walk remains for clients that
    // need it.
    let cur = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 10, "afterHash": s2h}),
    );
    assert_eq!(graph_hashes(&cur), vec![s1h.clone(), ah.clone()]);
    assert_eq!(cur["hasMore"], json!(false));

    // Paged equivalence while the cursor stays on the covering lane:
    // page1 [M, S2], then cursor at M with maxCount 2 -> [S2, S1] == skip 2,
    // then cursor at S1 -> [B, A] == skip 4 (S1's ancestry is {S1, A}...
    // so this page diverges by design: [B, A] from skip vs [A] from cursor).
    let skip2 = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 2, "skip": 2}),
    );
    assert_eq!(graph_hashes(&skip2), vec![s1h.clone(), bh.clone()]);
    let cur2 = ok(
        &r,
        "host/git/getCommitGraph",
        json!({"workspacePath": ws, "maxCount": 2, "afterHash": m_commit["hash"]}),
    );
    assert_eq!(graph_hashes(&cur2), vec![s2h.clone(), s1h.clone()]);
    assert_eq!(cur2["hasMore"], json!(true));
}


#[test]
fn workspace_helpers_root_at_zcode_data_base_dir_then_home() {
    let _env = ENV_LOCK.lock().unwrap();
    let home = TempDir::new("whhome");
    let data = TempDir::new("whdata");
    let _home_env = EnvGuard::set("HOME", home.path());
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
    let r = reg();
    // Android shape: ZCODE_DATA_BASE_DIR (files_dir) wins, so the helpers land in the app sandbox.
    let v = ok(&r, "host/file/ensureConversationWorkspace", json!({}));
    assert_eq!(v["path"], json!(data.path().join(".zcode/workspace/default").to_string_lossy().as_ref()));
    assert_eq!(v["created"], json!(true));
    let v = ok(&r, "host/file/createDefaultWorkspace", json!({}));
    assert_eq!(v["path"], json!(data.path().join("ZCodeProject").to_string_lossy().as_ref()));
    // Desktop shape: no ZCODE_DATA_BASE_DIR, HOME is used.
    std::env::remove_var("ZCODE_DATA_BASE_DIR");
    let v = ok(&r, "host/file/ensureConversationWorkspace", json!({}));
    assert_eq!(v["path"], json!(home.path().join(".zcode/workspace/default").to_string_lossy().as_ref()));
    let _data_env = EnvGuard::set("ZCODE_DATA_BASE_DIR", data.path());
}
