//! The smoke harness replays the committed baseline fixtures for all three APIs; a drifted request body fails it.
use std::process::Command;
fn run(api: &str, dir: &str) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_smoke")).arg("replay").env("REEV_SMOKE_API", api).env("REEV_SMOKE_DIR", dir).output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stderr).to_string() + &String::from_utf8_lossy(&o.stdout))
}
#[test]
fn baseline_fixtures_replay_for_every_api() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/smoke");
    for api in ["anthropic-messages", "openai-chat-completions", "openai-responses"] {
        let (ok, out) = run(api, dir);
        assert!(ok, "{api}: {out}");
    }
}
#[test]
fn a_drifted_request_body_is_caught() {
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/smoke");
    let tmp = std::env::temp_dir().join(format!("smoke-drift-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    for e in std::fs::read_dir(src).unwrap() { let e = e.unwrap(); std::fs::copy(e.path(), tmp.join(e.file_name())).unwrap(); }
    let p = tmp.join("anthropic-messages-request.json");
    let s = std::fs::read_to_string(&p).unwrap().replace("\"stream\": true", "\"stream\": false");
    std::fs::write(&p, s).unwrap();
    let (ok, out) = run("anthropic-messages", tmp.to_str().unwrap());
    assert!(!ok && out.contains("drifted"), "{out}");
    let (ok, out) = run("anthropic-messages", "/no/such/dir");
    assert!(!ok && out.contains("no fixture"), "{out}");
    let _ = std::fs::remove_dir_all(tmp);
}
