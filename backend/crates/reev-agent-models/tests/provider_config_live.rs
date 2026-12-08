//! Live provider config: a settings write must reach the running engine's next request, with no restart.
//!
//! These tests drive the real write path (reev-services `ProviderConfigService`, the same
//! `provider-settings` RPCs the app calls) and the real read path (`CoreModelClient` over a
//! `ProviderDirectory::from_file` on the same file), in one process. They exist because a device
//! report claimed a saved reasoning level and an edited Base URL only took effect after a relaunch:
//! both are re-read per request (directory.rs `load`/`model_overrides`, core_adapter.rs
//! `stream_limited`), and these tests hold that.
use reev_agent_core::traits::{ModelClient, ModelRequest};
use reev_agent_core::types::Message;
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::transport::UreqTransport;
use reev_services::provider_config::ProviderConfigService;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

struct Resp { status: u16, body: String }
fn ok(body: String) -> Resp { Resp { status: 200, body } }

/// Scripted local server: one response per accepted connection; records (headers, body).
fn serve(resps: Vec<Resp>) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for r in resps {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = vec![];
            let mut tmp = [0u8; 4096];
            let (head_end, clen) = loop {
                let n = c.read(&mut tmp).unwrap();
                buf.extend_from_slice(&tmp[..n]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                    break (p + 4, cl);
                }
            };
            while buf.len() < head_end + clen { let n = c.read(&mut tmp).unwrap(); buf.extend_from_slice(&tmp[..n]); }
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let body: Value = serde_json::from_slice(&buf[head_end..head_end + clen]).unwrap_or(Value::Null);
            s2.lock().unwrap().push((head, body));
            let out = format!(
                "HTTP/1.1 {} X\r\nConnection: close\r\nContent-Type: text/event-stream\r\n\r\n{}",
                r.status, r.body
            );
            let _ = c.write_all(out.as_bytes());
            let _ = c.flush();
        }
    });
    (url, seen)
}

fn openai_stream(text: &str) -> String {
    let ev = |v: Value| format!("data: {v}\n\n");
    format!(
        "{}{}{}",
        ev(json!({"choices":[{"delta":{"content": text},"finish_reason":null}]})),
        ev(json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}})),
        "data: [DONE]\n\n"
    )
}

fn tmp_doc(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("d235-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.join("provider_config.json")
}

fn send(cm: &CoreModelClient, sel: Value) -> Result<String, reev_agent_core::traits::ModelError> {
    send_at(cm, sel, Some("enabled"))
}

fn send_at(cm: &CoreModelClient, sel: Value, level: Option<&str>) -> Result<String, reev_agent_core::traits::ModelError> {
    let mr = ModelRequest {
        session_id: None,
        model: None,
        model_selection: Some(sel),
        thought_level: level.map(String::from),
        system: Some("s".into()),
        messages: vec![Message::user("hi", None)].into(),
        tools: vec![],
    };
    let mut out = String::new();
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |e| {
        if let reev_agent_core::traits::ModelEvent::Text(t) = e { out.push_str(&t) }
    })
    .map(|_| out)
}

fn provider(base_url: &str, model: &str) -> Value {
    json!({
        "providerName": "Tunnel",
        "initialConfig": {
            "api": {"type": "openai-chat-completions", "baseUrl": base_url},
            "access": {"type": "api-key", "apiKey": "sk-test"},
            "personalModelIds": [model]
        }
    })
}

/// Defect 2: does a Base URL edit reach the engine in the same process, with no restart?
#[test]
fn base_url_edit_is_seen_by_the_next_send_without_restart() {
    let file = tmp_doc("baseurl");
    let svc = ProviderConfigService::new(file.clone());
    // Stored provider points at a dead port; the edit will point it at the live server.
    let created = svc.create_personal_provider(&provider("http://127.0.0.1:1/v1", "tunnel-model")).unwrap();
    let pid = created["providerId"].as_str().unwrap().to_string();

    let dir = Arc::new(ProviderDirectory::from_file(file.clone()));
    // The pre-edit send below targets a dead port ON PURPOSE, to prove the engine reads the edited
    // URL rather than a cached one. A refused connection is retryable, so the default policy walks
    // its whole ladder (11 attempts, 2 s base, doubling to a 60 s cap - about 362 s of sleep) before
    // it gives up, which made this test look hung in a gate. The retry budget is what made it slow,
    // not what made it correct: one attempt proves the same thing.
    let mut cm = CoreModelClient::new(dir.clone(), None, Arc::new(UreqTransport::new()));
    cm.retry = RetryPolicy::none();

    // Before the edit: the dead URL is used, so the send fails.
    let before = send(&cm, json!({"providerId": pid, "modelId": "tunnel-model"}));
    assert!(before.is_err(), "dead baseUrl should fail, got {before:?}");

    // The Base URL edit: the exact RPC the settings page uses (whole config, redacted key).
    let (url, seen) = serve(vec![ok(openai_stream("from-new-host"))]);
    let view = svc
        .save_personal_provider_overlay(
            &pid,
            &json!({
                "api": {"type": "openai-chat-completions", "baseUrl": format!("{url}/v1")},
                "access": {"type": "api-key", "apiKeySet": true},
                "personalModelIds": ["tunnel-model"]
            }),
            None,
        )
        .unwrap();
    assert_eq!(view["providers"][0]["config"]["api"]["baseUrl"], json!(format!("{url}/v1")));

    // Same process, same directory instance, next send: the new URL must be used.
    let after = send(&cm, json!({"providerId": pid, "modelId": "tunnel-model"}));
    assert_eq!(after.unwrap(), "from-new-host", "engine used the edited baseUrl");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

/// Defect 1: does a saved reasoning-levels list gate the very next send, with no restart?
#[test]
fn saved_reasoning_levels_gate_the_next_send_without_restart() {
    let file = tmp_doc("levels");
    let svc = ProviderConfigService::new(file.clone());
    let (url, seen) = serve(vec![ok(openai_stream("ok")), ok(openai_stream("ok"))]);
    let created = svc.create_personal_provider(&provider(&format!("{url}/v1"), "m1")).unwrap();
    let pid = created["providerId"].as_str().unwrap().to_string();

    let dir = Arc::new(ProviderDirectory::from_file(file.clone()));
    let cm = CoreModelClient::new(dir.clone(), None, Arc::new(UreqTransport::new()));

    // No levels saved by the editor yet: the builtin catch-all declares disabled/enabled, so the
    // send is accepted at "enabled" and the catch-all map {} puts no level field on the wire.
    assert_eq!(send_at(&cm, json!({"providerId": pid, "modelId": "m1"}), Some("enabled")).unwrap(), "ok");
    let first = seen.lock().unwrap()[0].1.clone();
    assert!(first.get("reasoning_effort").is_none() && first.get("reasoning").is_none());

    // The model editor's save, exactly as the settings page calls it.
    svc.set_personal_model_config(&pid, "m1", &json!({"reasoningLevels": ["low", "medium", "high"]})).unwrap();

    // Catalog publishes the saved levels (the picker source) ...
    let cat = cm.catalog();
    let entry = cat.iter().find(|m| m["ref"]["providerId"] == json!(pid) && m["ref"]["modelId"] == json!("m1")).unwrap();
    let vals: Vec<&str> = entry["reasoning"]["levels"].as_array().unwrap().iter().filter_map(|l| l["value"].as_str()).collect();
    assert_eq!(vals, vec!["low", "medium", "high"]);

    // ... and the very next send validates against them: the level that was fine a moment ago is
    // now refused, and the error names the saved list. No restart anywhere in this test.
    let e = send_at(&cm, json!({"providerId": pid, "modelId": "m1"}), Some("enabled")).unwrap_err();
    assert_eq!(e.kind, "reasoning-level-not-supported");
    assert!(e.message.contains("low, medium, high"), "error must carry the saved levels, got {}", e.message);
    assert_eq!(seen.lock().unwrap().len(), 1, "nothing was sent for the refused turn");

    // A level the editor saved is accepted, still in the same process.
    assert_eq!(send_at(&cm, json!({"providerId": pid, "modelId": "m1"}), Some("medium")).unwrap(), "ok");
}

/// Defect 1: a model rule for a sign-in account provider (`account:*`) must be storable — that is
/// where most models' levels are edited — and the engine's send path must pick it up.
#[test]
fn account_provider_model_levels_are_saved_and_read_by_the_engine() {
    let file = tmp_doc("account");
    let svc = ProviderConfigService::new(file.clone());
    let (url, _seen) = serve(vec![ok(openai_stream("ok"))]);
    svc.create_personal_provider(&provider(&format!("{url}/v1"), "m1")).unwrap();
    svc.set_account_models(Arc::new(|| {
        vec![json!({"providerId": "account:zai-individual-coding-plan", "providerName": "Z.ai", "models": [{"modelId": "glm-5.3"}]})]
    }));
    svc.set_personal_model_config("account:zai-individual-coding-plan", "glm-5.3", &json!({"reasoningLevels": ["low", "high"]}))
        .expect("levels for an account provider model are storable");
    // The engine's per-request lookup reads the same rule.
    let dir = ProviderDirectory::from_file(file);
    assert_eq!(dir.model_level_override("account:zai-individual-coding-plan", "glm-5.3"), Some(vec!["low".to_string(), "high".to_string()]));
    // A provider nobody knows is still refused, so a typo cannot land a stray rule.
    let err = svc.set_personal_model_config("account:not-a-provider", "m", &json!({"reasoningLevels": ["low"]})).unwrap_err();
    assert!(format!("{err}").contains("not found"), "got {err}");
}

/// d270: the label and the per-model enable toggle are the two controls the settings page puts on a ChatGPT
/// model, and both refused an account provider outright: the doc only knows personal providers, so the
/// account-provider set has to come from the device wiring's hook, exactly like set_personal_model_config.
/// The row then has to show what he set, or the toggle snaps back on at the next view.
#[test]
fn an_account_provider_model_can_be_renamed_and_turned_off() {
    let file = tmp_doc("account-label");
    let svc = ProviderConfigService::new(file.clone());
    let pid = "account:chatgpt-plan";
    svc.set_account_models(Arc::new(|| {
        vec![json!({"providerId": "account:chatgpt-plan", "providerName": "ChatGPT plan", "models": [
            {"modelId": "gpt-5-codex", "enabled": true, "manual": false, "config": null,
             "discovery": {"displayName": "GPT-5-Codex", "contextWindow": 272000}}
        ]})]
    }));
    svc.set_personal_model_label(pid, "gpt-5-codex", "Codex").expect("a ChatGPT model can be renamed");
    svc.set_personal_model_enabled(pid, "gpt-5-codex", false).expect("a ChatGPT model can be turned off");

    let v = svc.get_view().unwrap();
    let p = v["providers"].as_array().unwrap().iter().find(|p| p["providerId"] == json!(pid)).unwrap();
    let m = p["models"].as_array().unwrap().iter().find(|m| m["modelId"] == json!("gpt-5-codex")).unwrap();
    assert_eq!(m["config"]["properties"]["displayName"], json!("Codex"), "his name, not the account's");
    assert_eq!(m["enabled"], json!(false), "the row shows the model off, so the toggle stays where he put it");
    assert_eq!(m["manual"], json!(true));

    // At rest both land on the one personal rule, and the engine reads that same key to skip the model.
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let rule = doc["config"]["modelConfigRules"]["providerModelRules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["providerId"] == json!(pid) && r["modelId"] == json!("gpt-5-codex"))
        .expect("one personal rule for the model");
    assert_eq!(rule["config"]["displayName"], json!("Codex"));
    assert_eq!(rule["config"]["enabled"], json!(false));

    // A provider nobody knows is still refused, so a typo cannot land a stray rule.
    assert!(svc.set_personal_model_label("account:not-a-provider", "m", "x").is_err());
    assert!(svc.set_personal_model_enabled("account:not-a-provider", "m", false).is_err());
}

/// d269: the settings view carries the account's own catalog entry for each model, in its own section. A model
/// the user never edited still shows the account's name and window instead of the id and the bundled rule's
/// numbers; a value he typed wins, and discovery stays under its own key so the two are still told apart.
#[test]
fn the_settings_view_carries_the_account_discovery_section() {
    let file = tmp_doc("discovery-view");
    let svc = ProviderConfigService::new(file.clone());
    let pid = "account:chatgpt-plan";
    svc.set_account_models(Arc::new(|| {
        vec![json!({"providerId": "account:chatgpt-plan", "providerName": "ChatGPT plan", "models": [
            {"modelId": "gpt-5-codex", "enabled": true, "manual": false, "config": null,
             "discovery": {"displayName": "GPT-5-Codex", "contextWindow": 272000, "defaultReasoningLevel": "medium"}},
            {"modelId": "gpt-5.1", "enabled": true, "manual": false, "config": null,
             "discovery": {"displayName": "GPT-5.1", "contextWindow": 272000, "defaultReasoningLevel": "low"}}
        ]})]
    }));
    // The model editor's save, exactly as the settings page calls it.
    svc.set_personal_model_config(pid, "gpt-5.1", &json!({"displayName": "My fast model"})).unwrap();

    let v = svc.get_view().unwrap();
    let p = v["providers"].as_array().unwrap().iter().find(|p| p["providerId"] == json!(pid)).expect("account provider in the view");
    let models = p["models"].as_array().unwrap();
    let untouched = models.iter().find(|m| m["modelId"] == json!("gpt-5-codex")).expect("model with no personal entry at all");
    assert_eq!(untouched["config"]["discovery"]["displayName"], json!("GPT-5-Codex"), "a model with no personal entry still carries the account's section");
    assert_eq!(untouched["config"]["discovery"]["contextWindow"], json!(272000));
    assert_eq!(untouched["config"]["properties"]["displayName"], json!("GPT-5-Codex"), "and the view shows the account's name, not the id");
    assert_eq!(untouched["manual"], json!(false), "nothing personal was stored for it");
    let edited = models.iter().find(|m| m["modelId"] == json!("gpt-5.1")).unwrap();
    assert_eq!(edited["config"]["properties"]["displayName"], json!("My fast model"), "his own name wins over the account's");
    assert_eq!(edited["config"]["discovery"]["displayName"], json!("GPT-5.1"), "discovery stays under its own key, so the two are distinguishable");
}

/// d236: a personal overlay for an account provider must merge over the built-in rule, not replace it.
/// Reference resolver.ts overlays the personal layer on `effectiveBuiltinProviders`, so an overlay that
/// only carries a model list keeps the built-in endpoint, access and model list (and its group).
#[test]
fn personal_overlay_for_an_account_provider_keeps_the_builtin_endpoint() {
    let file = tmp_doc("overlay-account");
    let svc = ProviderConfigService::new(file.clone());
    // The settings save for an account provider: no api, no access (services refuses access for account ids).
    svc.save_personal_provider_overlay(
        "account:zai-individual-coding-plan",
        &json!({"group": "standard-personal", "personalModelIds": ["GLM-5.3"]}),
        None,
    )
    .unwrap();

    let dir = ProviderDirectory::from_file(file);
    let found = dir.find_selection(&json!({"providerId": "account:zai-individual-coding-plan", "modelId": "GLM-5.3"})).unwrap();
    assert_eq!(found.rule["config"]["api"]["baseUrl"], json!("https://api.z.ai/api/anthropic"), "built-in endpoint survives the overlay");
    assert_eq!(found.rule["config"]["api"]["type"], json!("anthropic-messages"));
    assert_eq!(found.rule["config"]["access"]["type"], json!("zhipu-account"), "built-in access survives the overlay");
    assert_eq!(found.rule["config"]["group"], json!("zai-family"), "built-in group wins, so family ordering is unchanged");
    assert_eq!(found.rule["config"]["builtinModelIds"], json!(["GLM-5.3", "GLM-5.3-Flash"]), "built-in model list survives the overlay");
    // The picker sees the model.
    let cat = dir.catalog(&dir.rules());
    assert!(cat.iter().any(|m| m["ref"]["providerId"] == json!("account:zai-individual-coding-plan") && m["ref"]["modelId"] == json!("GLM-5.3")));
}

/// d236: a settings save that blanks `api.baseUrl` is refused at the boundary instead of stored.
#[test]
fn blank_base_url_is_refused_at_the_settings_save() {
    let file = tmp_doc("blank");
    let svc = ProviderConfigService::new(file.clone());
    let created = svc.create_personal_provider(&provider("http://127.0.0.1:1/v1", "tunnel-model")).unwrap();
    let pid = created["providerId"].as_str().unwrap().to_string();
    let err = svc
        .save_personal_provider_overlay(
            &pid,
            &json!({"api": {"type": "openai-chat-completions", "baseUrl": "   "}, "access": {"type": "api-key", "apiKeySet": true}, "personalModelIds": ["tunnel-model"]}),
            None,
        )
        .unwrap_err();
    assert!(format!("{err}").contains("api.baseUrl must be an http(s) URL"), "got {err}");
    // Nothing was written: the stored provider still has its URL.
    let view = svc.get_view().unwrap();
    assert_eq!(view["providers"][0]["config"]["api"]["baseUrl"], json!("http://127.0.0.1:1/v1"));
}
