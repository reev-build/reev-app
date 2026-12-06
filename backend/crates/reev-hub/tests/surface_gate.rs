//! The command-surface gate, run over the registry production actually builds.
//!
//! `commands()` is a hand-written list and each service's `call` is a hand-written match, and nothing
//! makes them agree. `dispatch` refuses anything not declared, so a command that is implemented but
//! undeclared is silently unreachable, while a command that is declared but not implemented falls
//! through to whatever the service's catch-all does.
//!
//! These tests live here, not in reev-protocol, because `ServiceRegistry::with_defaults()` - the
//! registry reev-protocol's tests can build - is 14 services and 179 methods, while the registry
//! `build_registry` hands to the host is 68 services and 541 methods (measured at fd51fdf1). A gate
//! over the smaller registry proves 21% of the services and 33% of the methods production serves and
//! reports green, which is the failure this file exists to avoid: it iterates the real one.
//!
//! Known gap, deliberate and named: `PluginManagementSvc` is registered only when
//! `Bootstrap.agent` is Some (lib.rs:244-246), and this bootstrap supplies no agent, so the gate
//! covers 67 of the 68 services production can register. The Android host's own additions
//! (FnChannel services, mcp_status at reev-android/src/lib.rs:596-630) are outside this gate too;
//! nothing in reev-protocol or reev-hub can construct them without pulling the host in.

use reev_hub::{build_registry, Bootstrap};
use reev_protocol::services::{cli_method_for, ServiceRegistry, CLI_METHODS};
use reev_services::cipher::Cipher;
use serde_json::json;

fn production_registry() -> (tempfile::TempDir, ServiceRegistry) {
    let t = tempfile::tempdir().unwrap();
    let r = build_registry(Bootstrap {
        home: t.path().join("home"),
        data_dir: t.path().join("data"),
        cipher: Cipher::from_secret("test-secret"),
        oauth_adapters: vec![],
        runtime: None,
        agent: None,
        search: None,
    });
    (t, r)
}

#[test]
fn every_declared_command_reaches_a_handler() {
    let (_t, reg) = production_registry();
    // If the bootstrap ever stops registering the extension layer, this gate would keep passing over
    // a smaller surface without saying so. Name one channel from each layer it must contain.
    for want in ["zcode-session", "skills", "plugins", "setting", "workflow", "file", "git"] {
        assert!(reg.get(want).is_some(), "gate is running over a registry without the {want} channel");
    }
    let mut broken = vec![];
    for s in reg.services() {
        for cmd in s.commands() {
            // An empty payload is enough: the question is whether the name reaches a handler at all,
            // not whether the handler likes the arguments it was handed.
            // A command the session service forwards to the engine has no local arm on purpose:
            // `cli_method_for` is that half of the dispatch, and a declared command with no local
            // arm and no forwarding entry is the one that never reaches anything.
            let delegated = s.channel() == "zcode-session" && cli_method_for(cmd).is_some();
            if let Err((code, msg)) = s.call(cmd, json!({})) {
                if !delegated && (code.contains("unknownCommand") || msg.contains("unknown command")) {
                    broken.push(format!("{}/{} -> {code}: {msg}", s.channel(), cmd));
                }
            }
        }
    }
    assert!(broken.is_empty(), "declared but not dispatched:\n  {}", broken.join("\n  "));
}

#[test]
fn every_forwarded_command_is_declared() {
    let (_t, reg) = production_registry();
    let session = reg.get("zcode-session").expect("the session service is registered");
    let undeclared: Vec<&str> = CLI_METHODS
        .iter()
        .map(|(c, _)| *c)
        .filter(|c| !session.commands().contains(c))
        .collect();
    assert!(undeclared.is_empty(), "forwarded but not declared, so unreachable through dispatch:\n  {undeclared:?}");
}

#[test]
fn no_service_declares_a_command_twice() {
    let (_t, reg) = production_registry();
    let mut dupes = vec![];
    for s in reg.services() {
        let mut seen = std::collections::HashSet::new();
        for cmd in s.commands() {
            if !seen.insert(*cmd) {
                dupes.push(format!("{}/{}", s.channel(), cmd));
            }
        }
    }
    assert!(dupes.is_empty(), "declared twice:\n  {}", dupes.join("\n  "));
}
