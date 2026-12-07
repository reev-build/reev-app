import { build } from "esbuild";
import { cp, mkdir } from "node:fs/promises";

await mkdir("dist", { recursive: true });
await build({
  entryPoints: ["src/server.ts"],
  bundle: true,
  platform: "node",
  format: "cjs",
  target: "node24",
  outfile: "dist/server.cjs",
  external: ["cpu-features"],
  logLevel: "warning",
});
await cp("assets", "dist/assets", { recursive: true });
console.log("office-tools dist/server.cjs ready");
