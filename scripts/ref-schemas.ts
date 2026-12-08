// Generate the reference's own provider-facing JSON Schemas for every tool contract.
//
// Two source shapes exist in the reference:
//   packages/contracts/src/tools/*.ts        exports <Name>InputJsonSchema (already JSON)
//   packages/core/src/tool/handlers/*.ts     exports <name>InputSchema (zod) + <NAME>_TOOL_NAME
// The second shape is converted with the reference's own toToolJsonSchema, so both sides go
// through the same normalizer the provider sees.
//
// Needs zod@3 and zod-to-json-schema resolvable from the reference tree; zod@4 silently yields an
// empty schema because zod-to-json-schema only understands v3.
import { readdirSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { dirname, join, resolve } from "node:path";

async function main(): Promise<void> {
  // The contracts directory is the first path argument, the one the regeneration command recorded in
  // reference-schemas.json passes. It used to be an absolute path from the machine that first ran this.
  const dirs = process.argv.slice(2).map((d) => resolve(d));
  const CONTRACTS = dirs[0];
  const { toToolJsonSchema } = (await import(pathToFileURL(join(CONTRACTS, "json-schema.ts")).href)) as {
    toToolJsonSchema: (s: unknown) => unknown;
  };
  const out: Record<string, unknown> = {};
  const files: Record<string, string> = {};
  const chosenPriority = new Map<string, number>();
  const exports_: Record<string, string> = {};
  // Two descriptions of the same tool input, kept apart on purpose: `entries` is the JSON Schema the
  // model is shown (the exported tool entry's inputSchema), `validators` is the zod schema the
  // handler enforces. Where they disagree the reference disagrees with itself, and "match the
  // reference" stops being a well-defined instruction until you say which side.
  const entries: Record<string, unknown> = {};
  const validators: Record<string, unknown> = {};
  const skipped: string[] = [];
  for (const dir of dirs) {
    for (const f of readdirSync(dir).filter((x) => x.endsWith(".ts") && !x.startsWith("_")).sort()) {
      if (f === "json-schema.ts" || f === "index.ts") continue;
      let mod: Record<string, unknown>;
      try {
        mod = (await import(pathToFileURL(join(dir, f)).href)) as Record<string, unknown>;
      } catch (e) {
        skipped.push(`${dir.split("/").slice(-2).join("/")}/${f}: ${(e as Error).message}`);
        continue;
      }
      // tool name constants first: they are the authority on what the tool is called.
      const byPrefix = new Map<string, string>();
      for (const [k, v] of Object.entries(mod)) {
        if (/_TOOL_NAME$/.test(k) && typeof v === "string") {
          byPrefix.set(k.replace(/_TOOL_NAME$/, "").toLowerCase(), v);
        }
      }
      // A tool can publish several schemas: <Name>InputJsonSchema is the provider-visible one, and
      // <Name>PermissionInputJsonSchema is the permission stage's, which carries client-injected
      // fields the model never sees. Compare against the provider one; keep the others aside.
      const candidates: { name: string; prefix: string; value: unknown; json: boolean; priority: number }[] = [];
      let found = 0;
      for (const [k, v] of Object.entries(mod)) {
        const json = /^(.+)InputJsonSchema$/.exec(k);
        const zod = json ? null : /^(.+)InputSchema$/.exec(k);
        if (!json && !zod) continue;
        const prefix = (json ?? zod)![1];
        const name = byPrefix.get(prefix.toLowerCase()) ?? prefix.replace(/^[a-z]/, (c) => c.toUpperCase());
        // priority 0 = the tool's own name exactly; 1 = anything else that ends in InputJsonSchema.
        const exact = prefix.toLowerCase().replace(/_/g, "") === name.toLowerCase().replace(/_/g, "");
        candidates.push({ name, prefix, value: v, json: !!json, priority: exact ? 0 : 1 });
        found++;
      }
      // Third shape, and the one that reaches the Db family: the handler's schema is module-private
      // (`const dbQueryInputSchema`), and the only exported handle is the tool entry object, whose
      // `inputSchema` is the provider-facing JSON Schema. Read it off the entry rather than exporting
      // a private const into a tree that is not ours: an edited reference stops being evidence of
      // what the reference does. Lowest priority, so a real *InputJsonSchema export always wins.
      for (const [k, v] of Object.entries(mod)) {
        const e = v as { name?: unknown; metadata?: { name?: unknown }; inputSchema?: { type?: unknown; properties?: unknown } };
        if (!e || typeof e !== "object") continue;
        const sch = e.inputSchema;
        if (!sch || typeof sch !== "object" || sch.type !== "object" || !sch.properties) continue;
        // The entry carries no `name` field of its own: the tool name lives in the module's
        // <NAME>_TOOL_NAME constant, which byPrefix already holds. `dbQueryToolEntry` -> `db_query`
        // -> DbQuery. Falling back to the variable name only when no constant matches.
        const varBase = k.replace(/ToolEntry$/, "").replace(/^[a-z]+/, (m) => m);
        const snake = k.replace(/ToolEntry$/, "").replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();
        const fromConst = byPrefix.get(snake);
        const name = typeof e.name === "string" ? e.name
          : typeof e.metadata?.name === "string" ? e.metadata.name
          : fromConst ?? varBase.replace(/^[a-z]/, (c) => c.toUpperCase());
        candidates.push({ name, prefix: `${k}.inputSchema`, value: sch, json: true, priority: 2 });
        found++;
      }
      candidates.sort((a, b) => a.priority - b.priority || a.prefix.length - b.prefix.length);
      for (const c of candidates) {
        // Best priority wins across ALL modules: contracts/ publishes the provider schema, and a
        // handler module that re-exports something with the same tool name must not overwrite it.
        if (c.prefix.endsWith(".inputSchema")) entries[c.name] = c.value;
        else if (!c.json) {
          try { validators[c.name] = toToolJsonSchema(c.value); } catch { /* not zod v3: reported in skipped */ }
        }
        const existing = chosenPriority.get(c.name);
        if (existing !== undefined && existing <= c.priority) continue;
        {
          chosenPriority.set(c.name, c.priority);
          if (c.json) {
            out[c.name] = c.value;
          } else {
            // Not every *InputSchema export is a zod schema: some are plain JSON Schema literals, and
            // some are zod v4. Converting the ones that are not throws, and that is a skip, not a stop.
            try {
              out[c.name] = toToolJsonSchema(c.value);
            } catch (e) {
              skipped.push(`${f}: ${c.prefix} InputSchema is not a zod v3 schema (${(e as Error).message.slice(0, 60)})`);
              continue;
            }
          }
          files[c.name] = join(dir, f);
          exports_[c.name] = c.prefix.endsWith(".inputSchema") ? c.prefix : `${c.prefix}InputJsonSchema`;
        }
      }
      if (!found) skipped.push(`${dir.split("/").slice(-2).join("/")}/${f}: no InputSchema export`);
    }
  }
  process.stdout.write(JSON.stringify({ schemas: out, files, exports: exports_, entries, validators, skipped }, null, 1));
}

void main();
