#!/usr/bin/env node
/**
 * Assemble the Android builtin-skills bundle: `assets/builtin_skills/` (index.json + one dir per
 * skill). It replaces the skill content that used to reach the device only inside the Node CLI's
 * `node-assets/cli/packages`, which the Node removal stops staging. Nothing here needs Node at
 * runtime - the bundle is markdown plus the skills' own scripts, read by the Rust host.
 *
 * Usage:
 *   node scripts/build-builtin-skills.mjs [--src <packages-dir>] [--out <dir>] [--check]
 *
 * Exit codes: 0 written/verified, 1 refused (unclassified scripted skill, id collision, no skills).
 */
import { readdir, readFile, writeFile, mkdir, copyFile, chmod, rm, stat } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/** Packages whose skills do not ship on Android. */
const EXCLUDE_PACKAGES = new Map([
  ["plugin-creator-plugin", "plugin authoring is a desktop flow; its scripts are Node-only scaffolding"],
  ["android-emulator-plugin", "drives an Android emulator from a desktop host"],
  ["ios-simulator-plugin", "drives an iOS simulator from a macOS host"],
  ["zcode-cua-plugin", "computer-use controls a desktop screen"],
  ["restore-legacy-sessions-plugin", "restores desktop legacy sessions; not part of the device seed"],
]);

/** Directories inside a kept skill that do not ship. */
const EXCLUDE_DIRS = new Map([
  ["superpowers-plugin/skills/brainstorming/scripts", "visual companion: a Node HTTP+WS server on its own port; desktop-only"],
]);

/** Individual files inside an otherwise-kept package. */
const EXCLUDE_FILES = new Map([
  ["pdf-plugin/skills/pdf/scripts/html2pdf-next.js", "requires playwright (Chromium)"],
  ["pdf-plugin/skills/pdf/scripts/html2poster.js", "requires playwright (Chromium)"],
  ["pdf-plugin/skills/pdf/scripts/cover_validate.js", "requires playwright (Chromium)"],
]);

const SKIP_DIRS = new Set(["node_modules", ".git", "__pycache__"]);

/**
 * Tool requirements per skill, as the Skills page reports them (`requires` drives `needs-install`).
 * A skill that ships a script but is missing here fails the build instead of shipping as "ready".
 * `a` = instructions only; `b` = has tool dependencies the install tap runs through the terminal.
 */
const REQUIRES = new Map([
  ["pdf", { apt: ["python3", "python3-pip"], pip: ["reportlab", "pypdf", "PyMuPDF", "pikepdf", "pdfplumber"] }],
  ["docx", { apt: ["python3"], npm: ["docx"] }],
  ["xlsx", { apt: ["python3"] }],
  ["webapp-testing", { apt: ["python3"], pip: ["playwright"] }],
  // render-graphs.js shells out to `dot`; on Android the Rust port replaces the script, dot still comes from apt.
  ["writing-skills", { apt: ["graphviz"] }],
  // scripted, but the scripts are Python stdlib only - nothing to install
  ["visualize", {}],
]);

const SCRIPT_EXT = new Set([".py", ".js", ".cjs", ".mjs"]);

/**
 * Ids that ship compiled into the host (reev-extensions/src/skill_registry.rs BUILTIN_SKILL_IDS).
 * A bundle copy under the same id shadows the compiled one and double-counts in the Skills page, so
 * they are skipped here and reported.
 */
const HARDCODED_BUILTIN_IDS = new Set([
  "review-pr", "deploy-staging", "create-issue", "run-tests", "refactor",
  "generate-docs", "security-audit", "performance-profile", "autostart",
]);

function parseArgs(argv) {
  const out = { src: null, out: join(REPO, "assets", "builtin_skills"), check: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--src") out.src = resolve(argv[++i]);
    else if (a === "--out") out.out = resolve(argv[++i]);
    else if (a === "--check") out.check = true;
    else if (a === "--help" || a === "-h") {
      console.log("usage: build-builtin-skills.mjs [--src <packages-dir>] [--out <dir>] [--check]");
      process.exit(0);
    } else {
      console.error(`unknown argument: ${a}`);
      process.exit(1);
    }
  }
  return out;
}

/** Source packages: the repo source tree, else the staged node-assets copy. */
async function defaultSrc() {
  const candidates = [join(REPO, "apps", "zcode-cli", "packages"), join(REPO, "packages", "mobile", "android", "app", "src", "main", "assets", "node-assets", "cli", "packages")];
  for (const c of candidates) {
    try {
      await stat(c);
      return c;
    } catch {}
  }
  return null;
}

/** Frontmatter name/description from a SKILL.md (single line values only, which is what these use). */
function frontmatter(text) {
  const m = /^---\r?\n([\s\S]*?)\r?\n---/.exec(text);
  if (!m) return {};
  const out = {};
  for (const line of m[1].split(/\r?\n/)) {
    const kv = /^([A-Za-z_]+):\s*(.*)$/.exec(line);
    if (!kv) continue;
    let v = kv[2].trim();
    if ((v.startsWith('"') && v.endsWith('"')) || (v.startsWith("'") && v.endsWith("'"))) v = v.slice(1, -1);
    out[kv[1]] = v;
  }
  return out;
}

async function walk(dir, rel, acc) {
  const entries = await readdir(dir, { withFileTypes: true });
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const e of entries) {
    const abs = join(dir, e.name);
    const r = rel ? `${rel}/${e.name}` : e.name;
    if (e.isDirectory()) {
      if (SKIP_DIRS.has(e.name)) continue;
      await walk(abs, r, acc);
    } else if (e.isFile()) {
      acc.push({ abs, rel: r });
    }
  }
  return acc;
}

async function copySkill(srcDir, dstDir, skip, skipDirs) {
  await mkdir(dstDir, { recursive: true });
  let bytes = 0;
  let skipped = 0;
  for (const f of await walk(srcDir, "", [])) {
    if (skipDirs.some((d) => f.rel === d || f.rel.startsWith(d + "/"))) {
      skipped++;
      continue;
    }
    if (skip.has(f.rel)) {
      skipped++;
      continue;
    }
    const dst = join(dstDir, f.rel);
    await mkdir(dirname(dst), { recursive: true });
    await copyFile(f.abs, dst);
    const st = await stat(f.abs);
    if (st.mode & 0o111) await chmod(dst, 0o755);
    bytes += st.size;
  }
  return { bytes, skipped };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const src = args.src ?? (await defaultSrc());
  if (!src) {
    console.error("no packages dir found (pass --src)");
    process.exit(1);
  }
  const found = [];
  for (const pkg of (await readdir(src, { withFileTypes: true })).filter((e) => e.isDirectory()).map((e) => e.name).sort()) {
    if (EXCLUDE_PACKAGES.has(pkg)) continue;
    const skillsDir = join(src, pkg, "skills");
    let names;
    try {
      names = (await readdir(skillsDir, { withFileTypes: true })).filter((e) => e.isDirectory()).map((e) => e.name).sort();
    } catch {
      continue;
    }
    for (const name of names) {
      const dir = join(skillsDir, name);
      const skillMd = join(dir, "SKILL.md");
      let text;
      try {
        text = await readFile(skillMd, "utf8");
      } catch {
        continue; // not a skill dir
      }
      found.push({ pkg, name, dir, text });
    }
  }
  if (found.length === 0) {
    console.error(`no skills found under ${src}`);
    process.exit(1);
  }

  // ids are the skill directory name; a name used by two packages gets its package as a prefix
  const byName = new Map();
  for (const s of found) byName.set(s.name, [...(byName.get(s.name) ?? []), s]);
  for (const s of found) {
    s.id = (byName.get(s.name).length > 1 ? `${s.pkg.replace(/-plugin$/, "")}-` : "") + s.name;
  }
  const ids = new Set();
  for (const s of found) {
    if (ids.has(s.id)) {
      console.error(`skill id collision: ${s.id} (${s.pkg}/${s.name})`);
      process.exit(1);
    }
    ids.add(s.id);
  }

  // a scripted skill with no REQUIRES entry would ship as "ready" and then fail at first use
  const unclassified = [];
  for (const s of found) {
    if (REQUIRES.has(s.id) || REQUIRES.has(s.name)) continue;
    const excl = [...EXCLUDE_DIRS.keys()].filter((k) => k.startsWith(`${s.pkg}/skills/${s.name}/`)).map((k) => k.slice(`${s.pkg}/skills/${s.name}/`.length));
    const files = (await walk(s.dir, "", [])).filter((f) => !excl.some((d) => f.rel === d || f.rel.startsWith(d + "/")));
    if (files.some((f) => SCRIPT_EXT.has(f.rel.slice(f.rel.lastIndexOf("."))))) unclassified.push(`${s.pkg}/${s.name} (id ${s.id})`);
  }
  if (unclassified.length > 0) {
    console.error("refusing to build: scripted skills with no tool requirements in REQUIRES:");
    for (const u of unclassified) console.error(`  ${u}`);
    console.error("add them to REQUIRES so the Skills page does not claim they are ready.");
    process.exit(1);
  }

  const skippedHardcoded = found.filter((s) => HARDCODED_BUILTIN_IDS.has(s.id)).map((s) => s.id);
  const shipped = found.filter((s) => !HARDCODED_BUILTIN_IDS.has(s.id));
  if (skippedHardcoded.length > 0) {
    console.log(`skipping ${skippedHardcoded.length} id(s) compiled into the host: ${skippedHardcoded.join(", ")}`);
  }
  if (!args.check) await rm(args.out, { recursive: true, force: true });
  const index = [];
  let total = 0;
  let skippedFiles = 0;
  for (const s of shipped) {
    const skip = new Set(
      [...EXCLUDE_FILES.keys()]
        .filter((k) => k.startsWith(`${s.pkg}/skills/${s.name}/`))
        .map((k) => k.slice(`${s.pkg}/skills/${s.name}/`.length)),
    );
    const skipDirs = [...EXCLUDE_DIRS.keys()]
      .filter((k) => k.startsWith(`${s.pkg}/skills/${s.name}/`))
      .map((k) => k.slice(`${s.pkg}/skills/${s.name}/`.length));
    let bytes;
    if (args.check) {
      bytes = 0;
      const all = await walk(s.dir, "", []);
      for (const f of all) {
        if (skip.has(f.rel) || skipDirs.some((d) => f.rel === d || f.rel.startsWith(d + "/"))) {
          skippedFiles++;
          continue;
        }
        bytes += (await stat(f.abs)).size;
      }
    } else {
      const r = await copySkill(s.dir, join(args.out, s.id), skip, skipDirs);
      bytes = r.bytes;
      skippedFiles += r.skipped;
    }
    total += bytes;
    const fm = frontmatter(s.text);
    const req = REQUIRES.get(s.id) ?? REQUIRES.get(s.name) ?? null;
    index.push({
      id: s.id,
      name: fm.name || s.name,
      description: fm.description || "",
      package: s.pkg,
      skillClass: req && Object.keys(req).length > 0 ? "b" : "a",
      requires: req ?? {},
      bundledBytes: bytes,
    });
  }
  index.sort((a, b) => a.id.localeCompare(b.id));
  const manifest = { version: 1, generatedFrom: relative(REPO, src).split("\\").join("/"), skills: index };
  if (!args.check) {
    await mkdir(args.out, { recursive: true });
    await writeFile(join(args.out, "index.json"), JSON.stringify(manifest, null, 2) + "\n");
  }
  const bClass = index.filter((s) => s.skillClass === "b").length;
  console.log(
    `${args.check ? "checked" : "wrote"} ${index.length} skills (${bClass} class b), ${(total / 1e6).toFixed(2)} MB` +
      `${skippedFiles ? `, ${skippedFiles} excluded files` : ""} -> ${args.out}`,
  );
}

main().catch((e) => {
  console.error(e?.stack || String(e));
  process.exit(1);
});
