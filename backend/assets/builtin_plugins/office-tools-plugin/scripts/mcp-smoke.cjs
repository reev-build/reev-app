const { spawn } = require("node:child_process");
const path = process.argv[2];
const child = spawn("node", [path], { stdio: ["pipe", "pipe", "pipe"] });
let out = "";
let err = "";
child.stdout.on("data", (d) => (out += d));
child.stderr.on("data", (d) => (err += d));
const send = (obj) => child.stdin.write(JSON.stringify(obj) + "\n");
send({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2024-11-05", capabilities: {}, clientInfo: { name: "t", version: "0" } } });
send({ jsonrpc: "2.0", method: "notifications/initialized" });
setTimeout(() => send({ jsonrpc: "2.0", id: 2, method: "tools/list" }), 300);
setTimeout(() => {
  child.kill();
  for (const line of out.split("\n").filter(Boolean)) {
    try {
      const d = JSON.parse(line);
      if (d.id === 1) console.log("INIT:", d.result?.serverInfo?.name, d.result?.serverInfo?.version);
      if (d.id === 2) console.log("TOOLS:", d.result?.tools?.map((t) => t.name).join(", "));
    } catch {
      /* partial line */
    }
  }
  if (err) console.log("STDERR:", err.slice(0, 400));
  if (!out) console.log("NO OUTPUT");
  process.exit(0);
}, 1500);
