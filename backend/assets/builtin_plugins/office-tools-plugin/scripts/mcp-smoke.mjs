// اختبار MCP عبر عميل SDK الرسمي — نفس ما تستخدمه CLI على الجهاز.
import { Client } from "@modelcontextprotocol/server";

const serverPath = process.argv[2];
const { spawn } = await import("node:child_process");
  const child = spawn("node", [serverPath], { stdio: ["pipe", "pipe", "pipe"] });
  const client = new Client({ name: "office-tools-smoke", version: "0.1.0" });
  try {
    await client.connect(
      {
        async start() {
          return Promise.resolve();
        },
        async send(message) {
          child.stdin.write(JSON.stringify(message) + "\n");
        },
        async close() {
          child.kill();
          return Promise.resolve();
        },
        async read() {
          return Promise.resolve(null);
        },
        // SDK 2.0 transport contract: onmessage/onerror يربطهما البروتوكول.
        set onmessage(handler) {
          child.stdout.on("data", (chunk) => {
            for (const line of String(chunk).split("\n")) {
              if (!line.trim()) continue;
              try {
                handler(JSON.parse(line));
              } catch {
                /* سطر جزئي */
              }
            }
          });
        },
        set onerror(handler) {
          child.stderr.on("data", (chunk) => handler(new Error(String(chunk))));
        },
        set onclose(handler) {
          child.on("exit", () => handler?.());
        },
      } as never,
      { timeoutMs: 10_000 },
    );
    const tools = await client.listTools();
  console.log("TOOLS:", tools.tools.map((tool) => tool.name).join(", "));
  console.log(`COUNT: ${tools.tools.length}`);
} catch (error) {
  console.log("SMOKE FAIL:", error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  await client.close().catch(() => undefined);
}
