//! Live MCP pin gate: the device build retains its McpManager and exposes the withheld set and
//! the approval release to the host/mcp-pins channel (`pending` / `approveLive`). Approvals hash
//! the manager's own tool infos, never anything the caller supplies: the whole point of pinning
//! is that the client cannot self-attest.
use reev_agent_tools::mcp_client::McpManager;
use reev_agent_tools::runtime::AgentTools;
use reev_extensions::pinning::{LivePins, Pins, Status};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct LiveMcpPins {
    mgr: Arc<McpManager>,
    pins: Pins,
    tools: Arc<AgentTools>,
}

impl LiveMcpPins {
    pub fn new(mgr: Arc<McpManager>, pins: Pins, tools: Arc<AgentTools>) -> Self {
        Self { mgr, pins, tools }
    }

    /// Connect one configured server into the live manager and put only its approved tools on the model's
    /// surface. A tool the pin store has not approved stays withheld: a connect is not an approval, and the
    /// withheld ones are exactly what `pending()` reports to the approval UI. The reply is the same status
    /// object `mcp/list` reports for that server, so the CLI, the page and this answer cannot disagree.
    pub fn connect_live(&self, server: &str) -> Result<Value, String> {
        let record = self
            .mgr
            .record(server)
            .ok_or_else(|| format!("MCP server is not configured: {server}"))?;
        let tool_count = self.mgr.connect_named(server)?;
        let infos = self
            .mgr
            .tool_infos()
            .into_iter()
            .find(|(s, _)| s == server)
            .map(|(_, i)| i)
            .unwrap_or_default();
        let mut registered: Vec<String> = vec![];
        let mut withheld: Vec<Value> = vec![];
        // tools_for preserves the tool_infos order (the order tools_pinned already relies on), so the zip
        // pairs each live tool with its own info entry.
        for (tool, (name, st)) in self.mgr.tools_for(server).into_iter().zip(self.pins.check(server, &infos)) {
            match st {
                Status::Approved => {
                    registered.push(tool.name().to_string());
                    self.tools.register_tool(tool);
                }
                Status::New => withheld.push(json!({"tool": name, "status": "new"})),
                Status::Changed => withheld.push(json!({"tool": name, "status": "changed"})),
            }
        }
        let mut status = crate::mcp_status::note_connected(&record, tool_count);
        status["server"] = json!(server);
        status["registered"] = json!(registered);
        status["withheld"] = json!(withheld);
        Ok(status)
    }

    /// Close one server and take back exactly the tools it contributed. The names come from the manager,
    /// which reads them off the client before closing it; nothing here guesses a name. `None` means the
    /// server was not connected, which the reference reports as "not connected" rather than as an error.
    pub fn disconnect_live(&self, server: &str) -> Result<Option<Value>, String> {
        let record = self
            .mgr
            .record(server)
            .ok_or_else(|| format!("MCP server is not configured: {server}"))?;
        if !self.mgr.is_connected(server) {
            return Ok(None);
        }
        let names = self.mgr.disconnect(server)?;
        for n in &names {
            self.tools.unregister_tool(n);
        }
        let mut status = crate::mcp_status::note_disconnected(&record);
        status["server"] = json!(server);
        status["unregistered"] = json!(names);
        Ok(Some(status))
    }
    /// Status of every configured server, keyed by name, in the shape `mcp/list` reports - what `/mcp list`
    /// prints. Read from the manager and the same cache `connect_live` writes, so the slash command, the page
    /// and the CLI cannot disagree about a server this process connected. Nothing here opens a connection:
    /// listing is not polling.
    pub fn list_statuses(&self) -> Value {
        let mut out = serde_json::Map::new();
        for r in self.mgr.configured() {
            let mut s = if self.mgr.is_connected(&r.name) {
                crate::mcp_status::note_connected(&r, self.mgr.tools_for(&r.name).len())
            } else {
                let status = if r.enabled { "disconnected" } else { "disabled" };
                json!({"status": status, "transport": crate::mcp_status::transport_of(&r), "toolCount": 0})
            };
            s["server"] = json!(r.name);
            out.insert(r.name.clone(), s);
        }
        Value::Object(out)
    }
}

impl LivePins for LiveMcpPins {
    fn pending(&self) -> Vec<Value> {
        let mut out = vec![];
        for (server, infos) in self.mgr.tool_infos() {
            for (info, (name, st)) in infos.iter().zip(self.pins.check(&server, &infos)) {
                let status = match st {
                    Status::New => "new",
                    Status::Changed => "changed",
                    Status::Approved => continue,
                };
                out.push(json!({"server": server, "tool": name, "status": status, "description": info["description"]}));
            }
        }
        out
    }

    fn approve_live(&self, server: &str, names: Option<&[String]>) -> Result<Value, String> {
        let infos = self
            .mgr
            .tool_infos()
            .into_iter()
            .find(|(s, _)| s == server)
            .map(|(_, i)| i)
            .ok_or_else(|| format!("unknown MCP server: {server}"))?;
        // A caller can only name tools the server actually offers; anything else is refused
        // rather than silently ignored.
        if let Some(ns) = names {
            for n in ns {
                if !infos.iter().any(|i| i["name"].as_str() == Some(n.as_str())) {
                    return Err(format!("server {server} has no tool named {n}"));
                }
            }
        }
        let was_withheld: Vec<String> = self
            .pins
            .check(server, &infos)
            .into_iter()
            .filter(|(_, s)| *s != Status::Approved)
            .map(|(n, _)| n)
            .collect();
        let approved = self.pins.approve(server, &infos, names).map_err(|e| e.to_string())?;
        // Release only tools that were withheld and are now approved; already-live tools are untouched.
        let now = self.pins.check(server, &infos);
        let released: Vec<String> = now
            .into_iter()
            .filter(|(n, s)| *s == Status::Approved && was_withheld.contains(n))
            .map(|(n, _)| n)
            .collect();
        // tools_for preserves the tool_infos order (the order tools_pinned already relies on),
        // so the zip pairs each live tool with its own info entry.
        let mut registered = vec![];
        for (t, info) in self.mgr.tools_for(server).into_iter().zip(infos.iter()) {
            let short = info["name"].as_str().unwrap_or_default();
            if released.iter().any(|r| r == short) {
                let full = t.name().to_string();
                self.tools.register_tool(t);
                registered.push(full);
            }
        }
        Ok(json!({"approved": approved, "registered": registered}))
    }

    /// The work lives in the inherent methods; the trait is how a host that holds only
    /// `Arc<dyn LivePins>` (the mcp-pins channel) reaches it.
    fn connect_live(&self, server: &str) -> Result<Value, String> {
        LiveMcpPins::connect_live(self, server)
    }

    fn list_statuses(&self) -> Option<Value> {
        Some(LiveMcpPins::list_statuses(self))
    }

    fn disconnect_live(&self, server: &str) -> Result<Option<Value>, String> {
        LiveMcpPins::disconnect_live(self, server)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::ToolRuntime as _;
    use reev_agent_tools::mcp_remote::{NoSecrets, SecretResolver};
    use reev_agent_tools::runtime::ToolsConfig;
    use reev_agent_tools::tool_search_host::ToolSearchConfig;
    use reev_agent_tools::Registry;
    use reev_extensions::mcp::{Record, Source};
    use std::path::{Path, PathBuf};

    /// Deferral off: these tests are about what a connect registers, not about which tools the deferred
    /// catalog decides to advertise. With the catalog live they would be testing its choices.
    fn tools() -> Arc<AgentTools> {
        Arc::new(AgentTools::new(
            Registry::new(),
            ToolsConfig { tool_search: ToolSearchConfig::off(), ..Default::default() },
        ))
    }

    fn live(recs: &[Record], pins_dir: &Path) -> (LiveMcpPins, Arc<AgentTools>) {
        let resolver: Arc<dyn SecretResolver> = Arc::new(NoSecrets);
        let mgr = Arc::new(McpManager::from_records_shared(recs, None, resolver, None));
        let t = tools();
        (LiveMcpPins::new(mgr, Pins::new(pins_dir), t.clone()), t)
    }

    /// A configured server that the build does NOT connect: `enabled` is the flag that gates what starts
    /// with the session, so the manager skips it and `connect_live` is the only thing that can bring it up.
    fn record(name: &str, cfg: Value) -> Record {
        Record { name: name.into(), config: cfg, enabled: false, source: Source::Zcode, path: PathBuf::new() }
    }

    fn http_record(name: &str, url: &str) -> Record {
        record(name, json!({"name": name, "type": "http", "url": url}))
    }

    fn advertised(t: &AgentTools) -> Vec<String> {
        t.specs(reev_agent_core::types::Mode::Build).into_iter().map(|s| s.name).collect()
    }

    /// The MCP tools on the model surface, by name.
    ///
    /// These tests are about a delta: a connect adds exactly one server's tools, a disconnect takes
    /// back exactly those and nothing else. An absolute count of the whole surface cannot say that -
    /// it fails the day any other tool is added anywhere, which is what happened when the idle-time
    /// tools (`OffPeakCreate`/`OffPeakList`) reached the surface. They are there by design:
    /// `AgentTools::new` registers them on every runtime with a port that refuses by name, because a
    /// tool missing from the registry is invisible to the model AND to tests (see
    /// `ports::UnconfiguredOffPeak`). So the assertion is the mcp__ subset, not the total.
    fn mcp_tools(t: &AgentTools) -> Vec<String> {
        let mut names: Vec<String> = advertised(t).into_iter().filter(|n| n.starts_with("mcp__")).collect();
        names.sort();
        names
    }

    #[test]
    fn connect_refuses_a_server_it_was_not_built_with() {
        let d = tempfile::tempdir().unwrap();
        let (l, _) = live(&[], d.path());
        assert_eq!(l.connect_live("nope").unwrap_err(), "MCP server is not configured: nope");
        assert_eq!(l.disconnect_live("nope").unwrap_err(), "MCP server is not configured: nope");
    }

    /// One endpoint that answers `initialize` and `tools/list` with the client's own request id, so the
    /// handshake does not depend on the order the client sends its notifications in.
    #[cfg(unix)]
    fn mcp_http(offered: &[(&str, &str)]) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let offered: Vec<(String, String)> = offered.iter().map(|(n, d)| (n.to_string(), d.to_string())).collect();
        std::thread::spawn(move || {
            for sock in l.incoming() {
                let Ok(mut sock) = sock else { return };
                // One read is not a request: ureq writes the head and the body as two writes, so the
                // body lands in a second segment. Read the head, then Content-Length bytes of body.
                let mut raw: Vec<u8> = Vec::new();
                let mut buf = [0u8; 65536];
                loop {
                    let n = sock.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(p) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&raw[..p]).to_lowercase();
                        let want: usize = head
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:"))
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0);
                        if raw.len() >= p + 4 + want {
                            break;
                        }
                    }
                }
                let req = String::from_utf8_lossy(&raw).to_string();
                let body: String =
                    req.split("\r\n\r\n").nth(1).unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
                let id: i64 = body
                    .split("\"id\":")
                    .nth(1)
                    .map(|s| s.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect::<String>())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);
                let reply = if body.contains("\"tools/list\"") {
                    let arr: Vec<Value> = offered
                        .iter()
                        .map(|(n, d)| json!({"name": n, "description": d, "inputSchema": {"type": "object"}}))
                        .collect();
                    json!({"jsonrpc": "2.0", "id": id, "result": {"tools": arr}})
                } else if body.contains("\"initialize\"") {
                    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "t", "version": "1"}}})
                } else {
                    // A notification carries no id and gets no meaningful reply.
                    json!({})
                };
                let s = reply.to_string();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{s}", s.len());
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}/mcp")
    }

    #[cfg(unix)]
    #[test]
    fn a_connect_puts_no_unapproved_tool_on_the_model_surface() {
        let d = tempfile::tempdir().unwrap();
        let url = mcp_http(&[("echo", "echoes its input")]);
        let (l, t) = live(&[http_record("s1", &url)], d.path());
        let v = l.connect_live("s1").expect("connect");
        assert_eq!(v["status"], "connected", "{v}");
        assert_eq!(v["toolCount"], 1, "{v}");
        assert_eq!(v["registered"], json!([]), "a connect registered an unapproved tool: {v}");
        assert_eq!(v["withheld"][0]["tool"], "echo", "{v}");
        assert_eq!(v["withheld"][0]["status"], "new", "{v}");
        assert!(mcp_tools(&t).is_empty(), "unapproved tool reached the model: {:?}", mcp_tools(&t));
        // The withheld tool is what the approval UI lists, and approving it is what releases it.
        assert_eq!(l.pending().len(), 1, "{:?}", l.pending());
        let a = l.approve_live("s1", None).expect("approve");
        assert_eq!(a["registered"].as_array().map(|a| a.len()), Some(1), "{a}");
        let now = mcp_tools(&t);
        assert_eq!(now, vec!["mcp__s1__echo".to_string()], "the approval released exactly that one tool: {now:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_disconnect_takes_back_exactly_the_tools_that_server_contributed() {
        let d = tempfile::tempdir().unwrap();
        let (u1, u2) = (mcp_http(&[("one", "first")]), mcp_http(&[("two", "second")]));
        let (l, t) = live(&[http_record("s1", &u1), http_record("s2", &u2)], d.path());
        for s in ["s1", "s2"] {
            l.connect_live(s).expect("connect");
            l.approve_live(s, None).expect("approve");
        }
        assert_eq!(mcp_tools(&t), vec!["mcp__s1__one".to_string(), "mcp__s2__two".to_string()], "{:?}", mcp_tools(&t));
        let v = l.disconnect_live("s1").expect("disconnect").expect("s1 was connected");
        assert_eq!(v["status"], "disconnected", "{v}");
        assert_eq!(v["unregistered"].as_array().map(|a| a.len()), Some(1), "{v}");
        let left = mcp_tools(&t);
        assert_eq!(left, vec!["mcp__s2__two".to_string()], "one name left behind: {left:?}");
        // The reference answers "not connected" for a server that is already gone, not an error.
        assert!(l.disconnect_live("s1").expect("second disconnect").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_connect_clears_the_reason_the_server_was_skipped_at_build() {
        let d = tempfile::tempdir().unwrap();
        let url = mcp_http(&[("echo", "echoes")]);
        let (l, _) = live(&[http_record("s1", &url)], d.path());
        assert_eq!(
            l.mgr.skipped(),
            vec![("s1".to_string(), "disabled".to_string())],
            "the build skips a disabled server"
        );
        l.connect_live("s1").expect("connect");
        assert!(l.mgr.skipped().is_empty(), "a stale skip outlived the connect: {:?}", l.mgr.skipped());
    }
}
