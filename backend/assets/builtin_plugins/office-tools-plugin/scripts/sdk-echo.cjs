const { Server } = require("@modelcontextprotocol/server");
const { serveStdio } = require("@modelcontextprotocol/server/stdio");
const s = new Server({ name: "t", version: "0" }, { capabilities: { tools: {} }, instructions: "x" });
s.setRequestHandler("tools/list", async () => ({ tools: [{ name: "a", description: "d", inputSchema: { type: "object" } }] }));
s.setRequestHandler("tools/call", async () => ({ content: [{ type: "text", text: "ok" }], isError: false }));
try {
  const handle = serveStdio(s);
  if (handle && typeof handle.catch === "function") handle.catch((e) => console.error("SERVE ERR:", e.message));
} catch (error) {
  console.error("SERVE THROW:", error.message);
}
