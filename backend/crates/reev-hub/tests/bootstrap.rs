use reev_hub::{build_registry, Bootstrap};
use reev_services::cipher::Cipher;
use reev_supervisor::{PowerMode, RuntimePaths, Supervisor, SupervisorConfig};
use serde_json::{json, Value};

fn boot(t: &tempfile::TempDir, runtime: bool) -> reev_protocol::services::ServiceRegistry {
    let rt = runtime.then(|| {
        let paths = RuntimePaths {
            files_dir: t.path().join("files"),
            cache_dir: t.path().join("cache"),
            native_dir: t.path().join("native"),
            workspace: t.path().join("ws"),
            ca_bundle: None,
        };
        (Supervisor::new(SupervisorConfig::new(paths, PowerMode::parse("normal"))), 3030)
    });
    build_registry(Bootstrap {
        home: t.path().join("home"),
        data_dir: t.path().join("data"),
        cipher: Cipher::from_secret("test-secret"),
        oauth_adapters: vec![],
        runtime: rt,
        agent: None,
        search: None,
    })
}

fn channels(r: &reev_protocol::services::ServiceRegistry) -> Vec<String> {
    let mut v: Vec<String> = r
        .methods()
        .iter()
        .map(|m| m.split('/').nth(1).unwrap().to_string())
        .collect();
    v.dedup();
    v
}

#[test]
fn all_channels_registered() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t, true);
    let c = channels(&r);
    for want in [
        "zcode-session", "file", "git", "terminal", "file-watcher", "setting", "credential",
        "provider-settings", "model-selection", "oauth", "db-profile", "project", "skills", "subagents", "commands",
        "hooks", "output-style", "mcp-sync", "plugins", "mention-catalog", "runtime",
    ] {
        assert!(c.iter().any(|x| x == want), "missing channel {want}: {c:?}");
    }
    assert!(r.methods().len() >= 100, "only {} methods", r.methods().len());
}

#[test]
fn runtime_optional_and_calls_route() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t, false);
    assert!(!channels(&r).iter().any(|x| x == "runtime"));
    let s = r.dispatch("host/setting/get", json!([])).unwrap();
    assert!(s.is_ok(), "{s:?}");
    let u = r
        .dispatch("host/zcode-session/createSession", json!({"workspacePath": "/w"}))
        .unwrap()
        .unwrap();
    assert_eq!(u["session"]["mode"], "build");
    let v: Value = r.dispatch("host/_methods", json!({})).unwrap().unwrap();
    assert!(v["methods"].as_array().unwrap().len() > 50);
}

#[test]
fn plugin_management_goes_through_agent_client() {
    use reev_extensions::plugin_management::AgentClient;
    use std::sync::Arc;
    struct Echo;
    impl AgentClient for Echo {
        fn request(&self, m: &str, p: Value) -> Result<Value, (String, String)> {
            Ok(json!({"m": m, "p": p}))
        }
    }
    let t = tempfile::tempdir().unwrap();
    let r = build_registry(Bootstrap {
        home: t.path().join("home"),
        data_dir: t.path().join("data"),
        cipher: Cipher::from_secret("s"),
        oauth_adapters: vec![],
        runtime: None,
        agent: Some(Arc::new(Echo)),
        search: None,
    });
    let out = r
        .dispatch("host/plugin-management/installPlugin", json!({"workspacePath": "/w", "telemetry": 1, "name": "p"}))
        .unwrap()
        .unwrap();
    assert_eq!(out["m"], "plugins/install");
    assert_eq!(out["p"]["workspace"]["workspaceKey"], "/w");
    assert!(out["p"].get("telemetry").is_none());
}

const FAKE: &str = "import sys,json\nfor l in sys.stdin:\n  m=json.loads(l)\n  if m['method']=='die': sys.exit(3)\n  if m['method']=='fail':\n    print(json.dumps({'id':m['id'],'error':{'code':-32000,'message':'boom'}}),flush=True)\n  else:\n    print(json.dumps({'id':m['id'],'result':{'m':m['method'],'p':m.get('params')}}),flush=True)\n";

#[test]
fn lazy_cli_agent_requests_errors_and_respawns() {
    use reev_extensions::plugin_management::AgentClient;
    let a = reev_hub::LazyCliAgent::new(("/usr/bin/python3".into(), vec!["-u".into(), "-c".into(), FAKE.into()], "/tmp".into(), vec![]));
    assert_eq!(a.request("plugins/list", json!({"x": 1})).unwrap()["p"]["x"], 1);
    assert_eq!(a.request("fail", json!({})).unwrap_err(), ("fault.agent.-32000".to_string(), "boom".to_string()));
    assert!(a.request("die", json!({})).is_err());
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(a.request("plugins/list", json!({"again": 1})).unwrap()["p"]["again"], 1);
    a.shutdown();
}

#[test]
fn lazy_cli_agent_spawn_failure_is_a_fault() {
    use reev_extensions::plugin_management::AgentClient;
    let a = reev_hub::LazyCliAgent::new(("/nonexistent/node".into(), vec![], "/tmp".into(), vec![]));
    assert_eq!(a.request("x", json!({})).unwrap_err().0, "fault.agent.spawn");
}

/// A channel that exists in `reev-services` but is missing from the registry is invisible to every
/// test that talks to the service directly. `host/db-profile/get` answered unknown-channel for
/// exactly that reason and the 2P settings section never rendered, so this asserts the registry
/// the app actually talks to, method by method, not the service behind it.
#[test]
fn db_profile_channel_is_registered_and_answers_over_the_hub() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t, false);
    let methods = r.methods();
    for want in ["host/db-profile/get", "host/db-profile/save", "host/db-profile/clear", "host/db-profile/test"] {
        assert!(methods.iter().any(|m| m == want), "{want} missing from the hub registry");
    }
    let v: Value = r
        .dispatch("host/db-profile/get", json!([]))
        .expect("db-profile must resolve through the settings registry")
        .expect("db-profile get answers");
    assert!(v.get("profile").is_some(), "bundle shape: {v}");
    assert!(v["availability"].get("visible").is_some(), "availability shape: {v}");
    // The code the app used to get for a channel that is not registered, kept here so the
    // difference between "registered" and "missing" stays explicit.
    let e = r.dispatch("host/not-a-channel/get", json!([])).unwrap().unwrap_err();
    assert_eq!(e.0, "fault.service.unknownChannel");
}

/// The class of bug that cost us the 2P section: a channel `reev-services` dispatches but the hub
/// never registers is unknown-channel to the app, while every test that talks to the service
/// directly keeps passing. This walks the dispatch table and requires the registry to match it in
/// both directions - every dispatched method registered, and nothing registered that the service
/// does not answer.
#[test]
fn every_dispatched_service_channel_is_registered_with_its_methods() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t, false);
    let all = r.methods();
    for (ch, want) in reev_services::rpc::DISPATCH_CHANNELS {
        let prefix = format!("host/{ch}/");
        let registered: Vec<&str> = all.iter().filter_map(|m| m.strip_prefix(prefix.as_str())).collect();
        assert!(!registered.is_empty(), "channel {ch} is dispatched by reev-services but not registered with the hub");
        for m in want.iter() {
            assert!(registered.iter().any(|x| x == m), "{prefix}{m} is dispatched but not registered");
        }
        for x in registered.iter() {
            assert!(want.iter().any(|m| m == x), "{prefix}{x} is registered but the service does not dispatch it");
        }
    }
}

/// `dispatch` refuses any command the channel does not declare, before the handler runs, so a
/// method the host implements but the channel does not list is unreachable from the app. This is
/// the check that would have caught `questions`, `saved` and `start` sitting in the handler with no
/// way in.
#[test]
fn workflow_channel_declares_every_command_the_handler_answers() {
    let t = tempfile::tempdir().unwrap();
    let r = boot(&t, false);
    let methods = r.methods();
    for m in [
        "host/workflow/runs",
        "host/workflow/status",
        "host/workflow/cancel",
        "host/workflow/resume",
        "host/workflow/questions",
        "host/workflow/saved",
        "host/workflow/start",
    ] {
        assert!(methods.iter().any(|x| x == m), "missing {m}: {methods:?}");
    }
}
