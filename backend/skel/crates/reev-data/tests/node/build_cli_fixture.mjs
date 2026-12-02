// Independent Node build of a CLI-store DB: applies the Node-extracted SQL in order with the
// runner's checksum rule (sha256(sql.trim())). Usage: node build_cli_fixture.mjs OUT.db [alias]
import { DatabaseSync } from "node:sqlite";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
const [out, mode] = process.argv.slice(2);
const dir = path.resolve(import.meta.dirname, "../../migrations/cli-store");
const meta = JSON.parse(fs.readFileSync(path.resolve(dir, "../meta.json"), "utf8"))["cli-store"];
const db = new DatabaseSync(out);
db.exec("PRAGMA journal_mode=WAL");
db.exec(`CREATE TABLE IF NOT EXISTS "schema_migration" (id text primary key, checksum text not null, app_version text, "time_applied" integer not null)`);
db.exec("BEGIN IMMEDIATE");
for (const m of meta) {
  const sql = fs.readFileSync(path.join(dir, m.id + ".sql"), "utf8");
  db.exec(sql);
  const id = mode === "alias" && m.previousIds.length ? m.previousIds[0] : m.id;
  db.prepare("INSERT INTO schema_migration (id, checksum, app_version, time_applied) VALUES (?,?,?,?)")
    .run(id, createHash("sha256").update(sql.trim(), "utf8").digest("hex"), m.appVersion, Date.now());
}
db.exec("COMMIT");
db.close();
