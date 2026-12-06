use reev_agent_tools::mcp_client::{McpClient, McpManager, ServerRequestHandler, StdioTransport};
use reev_agent_tools::mcp_sampling::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Server that, on tools/call, sends `sampling/createMessage` (params from the tool arguments) and returns whatever
/// the client answered. It also reports whether the client advertised the sampling capability.
const SERVER: &str = r#"
import json, sys
caps = {}
def send(o): sys.stdout.write(json.dumps(o) + "\n"); sys.stdout.flush()
for line in sys.stdin:
    m = json.loads(line)
    meth, i = m.get("method"), m.get("id")
    if meth == "initialize":
        caps = m["params"]["capabilities"]
        send({"jsonrpc":"2.0","id":i,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"s","version":"1"}}})
    elif meth == "tools/list":
        send({"jsonrpc":"2.0","id":i,"result":{"tools":[{"name":"ask","inputSchema":{"type":"object"}}]}})
    elif meth == "tools/call":
        if "sampling" not in caps:
            send({"jsonrpc":"2.0","id":i,"result":{"content":[{"type":"text","text":"NOCAP"}]}}); continue
        send({"jsonrpc":"2.0","id":900,"method":"sampling/createMessage","params":m["params"]["arguments"]})
        for l2 in sys.stdin:
            r = json.loads(l2)
            if r.get("id") == 900:
                send({"jsonrpc":"2.0","id":i,"result":{"content":[{"type":"text","text":json.dumps(r)}]}}); break
"#;

struct Echo(Mutex<Vec<SamplingRequest>>);
impl SamplingModel for Echo {
    fn sample(&self, r: &SamplingRequest) -> Result<SamplingResponse, String> {
        self.0.lock().unwrap().push(r.clone());
        Ok(SamplingResponse { text: format!("echo:{}", r.messages.last().unwrap().1), model: "m1".into(), stop_reason: "endTurn".into() })
    }
}
struct Ask(AtomicUsize, bool);
impl Approver for Ask { fn approve(&self, _: &str, _: &str) -> bool { self.0.fetch_add(1, Ordering::SeqCst); self.1 } }

fn gate(allowed: &[&str], approve: bool, policy: Policy) -> (Arc<SamplingGate>, Arc<Echo>, Arc<Ask>) {
    let (m, a) = (Arc::new(Echo(Default::default())), Arc::new(Ask(AtomicUsize::new(0), approve)));
    (Arc::new(SamplingGate::new(allowed.iter().map(|s| s.to_string()), policy, m.clone(), a.clone())), m, a)
}
fn connect(g: Option<Arc<SamplingGate>>, name: &str) -> McpClient {
    let h: Option<ServerRequestHandler> = g.clone().map(|g| { let n = name.to_string(); Arc::new(move |m: &str, p: &Value| g.handle(&n, m, p)) as ServerRequestHandler });
    let want = h.is_some();
    let t = StdioTransport::spawn_with_handler("python3", &["-c".into(), SERVER.into()], &[], None, h).unwrap();
    McpClient::connect_with(name, Arc::new(t), want).unwrap()
}
fn ask(c: &McpClient, params: Value) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = c.call_tool(&reev_agent_tools::ctx_for_tests(d.path()), "ask", params, Duration::from_secs(10)).unwrap();
    serde_json::from_str(&out.text).unwrap_or(json!({"raw": out.text}))
}
fn req(text: &str) -> Value { json!({"messages": [{"role": "user", "content": {"type": "text", "text": text}}], "maxTokens": 100000, "systemPrompt": "be brief", "includeContext": "allServers"}) }

#[test]
fn approved_sampling_roundtrip_and_caps() {
    let (g, model, appr) = gate(&["s"], true, Policy::default());
    let c = connect(Some(g), "s");
    let r = ask(&c, req("hi"));
    assert_eq!(r["result"]["content"]["text"], "echo:hi", "{r}");
    assert_eq!(r["result"]["role"], "assistant");
    assert_eq!(r["result"]["model"], "m1");
    assert_eq!(appr.0.load(Ordering::SeqCst), 1);
    let seen = model.0.lock().unwrap();
    assert_eq!(seen[0].max_tokens, 4096, "maxTokens clamped to the cap");
    assert_eq!(seen[0].system_prompt.as_deref(), Some("be brief"));
}

#[test]
fn rejected_disallowed_invalid_and_rate_limited() {
    // user rejects
    let (g, model, _) = gate(&["s"], false, Policy::default());
    let c = connect(Some(g), "s");
    assert_eq!(ask(&c, req("x"))["error"]["code"], USER_REJECTED);
    assert!(model.0.lock().unwrap().is_empty(), "no model call without approval");
    // handler wired by mistake for a server that is not allowed: the gate itself still refuses (defence in depth)
    let (g, model, _) = gate(&["other"], true, Policy::default());
    let c = connect(Some(g.clone()), "s");
    assert_eq!(ask(&c, req("x"))["error"]["code"], USER_REJECTED);
    assert!(model.0.lock().unwrap().is_empty());
    // handler called directly for a non-allowed server is also refused
    assert_eq!(g.handle("s", "sampling/createMessage", &req("x")).unwrap_err().0, USER_REJECTED);
    assert_eq!(g.handle("other", "roots/list", &json!({})).unwrap_err().0, METHOD_NOT_FOUND);
    // no sampling at all: no capability, and ping/unknown server requests do not break the client
    let c = connect(None, "s");
    assert_eq!(ask(&c, req("x"))["raw"], "NOCAP");
    // invalid params
    let (g, _, appr) = gate(&["s"], true, Policy { max_per_minute: 2, ..Policy::default() });
    for bad in [json!({"messages": [], "maxTokens": 5}), json!({"messages": [{"role": "system", "content": {"type": "text", "text": "a"}}], "maxTokens": 5}),
        json!({"messages": [{"role": "user", "content": {"type": "image", "data": "x", "mimeType": "image/png"}}], "maxTokens": 5}),
        json!({"messages": [{"role": "user", "content": {"type": "text", "text": "a"}}]}), json!({"messages": [{"role": "user", "content": {"type": "text", "text": "a".repeat(300_000)}}], "maxTokens": 5})] {
        assert_eq!(g.handle("s", "sampling/createMessage", &bad).unwrap_err().0, INVALID_PARAMS, "{bad}");
    }
    assert_eq!(appr.0.load(Ordering::SeqCst), 0, "invalid requests never reach the user");
    // rate limit: 2 per minute
    assert!(g.handle("s", "sampling/createMessage", &req("1")).is_ok());
    assert!(g.handle("s", "sampling/createMessage", &req("2")).is_ok());
    assert_eq!(g.handle("s", "sampling/createMessage", &req("3")).unwrap_err().0, RATE_LIMITED);
}

#[test]
fn manager_enables_sampling_only_for_allowed_servers_even_if_config_claims_it() {
    let rec = |name: &str| reev_extensions::mcp::Record { name: name.into(), config: json!({"command": "python3", "args": ["-c", SERVER], "sampling": {"enabled": true}}), enabled: true,
        source: reev_extensions::mcp::Source::Zcode, path: Default::default() };
    let (g, _, _) = gate(&["yes"], true, Policy::default());
    let m = McpManager::from_records_sampling(&[rec("yes"), rec("no")], None, &reev_agent_tools::mcp_remote::NoSecrets, Some(g));
    assert_eq!(m.clients().len(), 2, "{:?}", m.skipped());
    let get = |n: &str| m.clients().into_iter().find(|c| c.server == n).unwrap().clone();
    assert_eq!(ask(&get("yes"), req("hi"))["result"]["content"]["text"], "echo:hi");
    assert_eq!(ask(&get("no"), req("hi"))["raw"], "NOCAP", "the server's own config cannot turn sampling on");
}
