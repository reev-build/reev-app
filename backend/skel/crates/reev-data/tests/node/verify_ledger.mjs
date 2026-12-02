// Reopens a Rust-written DB with node:sqlite and checks every ledger row against the golden md.
// Usage: node verify_ledger.mjs DB LEDGER_TABLE SCOPE[,SCOPE...] GOLDEN.md
import { DatabaseSync } from "node:sqlite";
import fs from "node:fs";
const [dbp, table, scopes, golden] = process.argv.slice(2);
const want = {}; let scope = "";
for (const l of fs.readFileSync(golden, "utf8").split("\n")) {
  if (l.startsWith("## ")) scope = l.slice(3).trim();
  else if (l.startsWith("| ") && l.includes("`")) { const c = l.split("|").map(s => s.trim()); if (scopes.split(",").includes(scope)) want[c[1]] = c[5].replace(/`/g, ""); }
}
const db = new DatabaseSync(dbp, { readOnly: true });
const got = Object.fromEntries(db.prepare(`SELECT id, checksum FROM ${table}`).all().map(r => [r.id, r.checksum]));
const bad = Object.keys(want).filter(k => got[k] !== want[k]).concat(Object.keys(got).filter(k => !(k in want)));
console.log(JSON.stringify({ rows: Object.keys(got).length, expected: Object.keys(want).length, bad }));
process.exit(bad.length ? 1 : 0);
