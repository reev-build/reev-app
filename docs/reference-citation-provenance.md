# Reference citation provenance

What this file is for: how this tree cites the reference. A citation names a path and line a reader
can open in the copy, the archive named below. Some facts about the reference are true only of
upstream ZCode, which is a different tree with different contents at the same paths; a citation that
names an upstream path as if a reader could open it in the copy is false even when the fact it states
is true. Say which tree. Where a fact is visible only through the generated copy of the reference's
tool schemas, name that copy and describe the source file as what it is.

## The DbQuery schema and the files behind it

Upstream's tool sources are not all in the 82a618d4 checkout:
`apps/zcode-cli/packages/core/src/tool/handlers` has no `db*` file at all, so `db-query.ts`,
`dbQueryContextEnv.ts` and `db-query-broker.ts` are absent from it. That is a fact about upstream and
nothing more. The copy carries all three, and they are what a citation of them names:

- `apps/zcode-cli/packages/core/src/tool/handlers/db-query.ts:15-24` declares `sql` and
  `includeDeparted`, and the tool entry's description at `:237-241` says setting the flag skips the
  automatic departure filter.
- `apps/zcode-cli/packages/bootstrap/src/app/dbQueryContextEnv.ts:13-21` is the 2P context schema
  (`engine`, `host`, `port`, `database`, `customSystemPrompt`), which upstream does not have at any
  path: it sits under bootstrap, not under core/src/tool/handlers.
- `apps/zcode-cli/packages/bootstrap/src/zcode-protocol/db-query-broker.ts:43-53` is the server that
  applies the departure filter.

`backend/crates/reev-agent-tools/src/contract/reference-schemas.json:729` also records the flag,
generated 2026-12-06 from the reference's tool sources (export `dbQueryToolEntry.inputSchema`). The
copy's own generation date matters, because the copy is regenerated and can lag; quote its
`provenance.generated_at`, not the date you happened to read it.

Rule: a citation names the copy's path and line. A fact that is true only of upstream names upstream
and its ref and carries no line number, because a line number read in one tree is not evidence about
the other.

The sweep behind this entry covered every "at 82a618d4" and every file cited in `contract.rs` and
`twop.rs`, not only the line that was wrong. Present in the copy:
`apps/zcode-cli/packages/contracts/src/tools/todo.ts`,
`apps/zcode-cli/packages/core/src/context/dynamic-sections.ts`, `create-workflow.ts`,
`packages/contracts/src/tools/read.ts`, and the three DbQuery sources above.

How to check: clone upstream at 82a618d4 and list `db*` in
`apps/zcode-cli/packages/core/src/tool/handlers` - there are none - then open
`contract/reference-schemas.json:729` in this tree for the schema that records `includeDeparted`.

## The reference is the REEV app archive, and how a citation names it

The porting reference is the archive of his REEV app as it stood on 2026-12-01: 26,141 files, manifest
digest `c7735821ac0f590f7a2796bd083da6c3a8ae22ee680129658a180f1624958b14`, computed as

    find . -type f -not -path "./node_modules/*" -not -path "./.git/*" \
      | LC_ALL=C sort | xargs -d '\n' sha256sum | sha256sum

It is a snapshot, not a checkout: no `.git`, no archive manifest, and no sha upstream to name it by.
Provenance: unpacked 2026-12-01 (directory timestamp) from the source archive the owner shared that
day; the archive itself is not in this tree. That archive is what a citation names, always:
`path:line @ REEV archive 2026-12-01 (copy c7735821, 26,141 files)`. A line number read from any other
copy is not evidence about this one.

## Upstream ZCode is a reference for provenance, never for parity

REEV is a fork of ZCode 3.16.2 - what `package.json` and `package-lock.json` in the copy say - and
`zai-org/ZCode` upstream is consulted only to separate what he inherited from what he added. It is
never a parity target and never authority to add or remove a feature. The eight database tools
(DbQuery, DbSchema, DbSearch, DbProfile, DbRules, DbLookup, DbRelation, DbStatus) and the REEV server
protocol are his: they exist in the copy and in no upstream ref we have found, at 3.16.2 (3c5b227) or
at 4.2.0 (82a618d4, the repository's current `HEAD`, verified 2026-12-08). Decision 36 orders the
eight by name, so they are in scope, and the tool contract dump stays generated from the copy and is
never regenerated from an upstream ref.

A citation into `packages/server/*` or the db tools cites the fork and must never be checked against
upstream. The port cites `packages/server/*` thirteen times - `http_routes.rs`,
`execution_profile.rs`, `db_meta.rs`, `db_arabic.rs`, `db_meta_tools.rs` and others - and every one of
those is that kind of citation: the file exists in the copy, and upstream's version of the same path
is a different file. `packages/server/src/http.ts` is 1,605 lines in the copy against 480 at 3.16.2,
and carries REEV_VIEW, REEV_POWER_SET, REEV_ENSURE_RUNTIME and REEV_EXEC_HOME.

## The tool contract dump is generated from the copy by design

`backend/crates/reev-agent-tools/src/contract/tools.json` and `reference-schemas.json` are generated
from the copy (the REEV archive): `reference-schemas.json` records `generated_at` 2026-12-06 and the script that
produced it, and `backend/crates/reev-data/src/defs_gen.rs` says ZCode 3.16.2 in its header. The dump
carries 48 tools, eight of them the database tools above, and those eight are in scope. A reader who
diffs the dump against 4.2.0 will find them missing upstream; that is not stale tooling to be
removed.
