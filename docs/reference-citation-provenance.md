# Reference citation provenance

What this file is for: how this tree cites the reference. Some reference sources are not in the
checkout we pin against and reach us only through a generated copy of the reference's tool schemas.
A citation that names such a source as if a reader could open it at the pin is false even when the
fact it states is true. A citation of that shape names the generated copy, and describes the source
file as what it is.

## The DbQuery schema and the files behind it

The reference's tool sources are not all in the 82a618d4 checkout:
`apps/zcode-cli/packages/core/src/tool/handlers` has no `db*` file at all, so `db-query.ts`,
`dbQueryContextEnv.ts` and `db-query-broker.ts` are absent from it.

The DbQuery contract and its `includeDeparted` flag reach this tree only through
`backend/crates/reev-agent-tools/src/contract/reference-schemas.json:729`, generated 2026-12-06 from
the reference's tool sources (export `dbQueryToolEntry.inputSchema`, file
`apps/zcode-cli/packages/core/src/tool/handlers/db-query.ts`). The copy's own generation date
matters as much as the reference pin, because the copy is regenerated and can lag; quote its
`provenance.generated_at`, not the date you happened to read it.

Rule: a reference file named by a tool schema we only have through that copy is cited as the copy,
with the source file named as what it is and never as something a reader can open at the pin.

The sweep behind this entry covered every "at 82a618d4" and every file cited in `contract.rs` and
`twop.rs`, not only the line that was wrong. Present at the pin:
`apps/zcode-cli/packages/contracts/src/tools/todo.ts`,
`apps/zcode-cli/packages/core/src/context/dynamic-sections.ts`, `create-workflow.ts`,
`packages/contracts/src/tools/read.ts`. Absent: the three DbQuery sources above.

How to check: clone the reference at 82a618d4 and list `db*` in
`apps/zcode-cli/packages/core/src/tool/handlers` - there are none - then open
`contract/reference-schemas.json:729` in this tree for the schema that records `includeDeparted`.

## The reference is 3.16.2, and how a citation names it

The porting reference is ZCode 3.16.2: the version REEV forks (project record, 2026-12-01) and the
one the shipped app ran. It has no tag upstream - `git ls-remote --tags
https://github.com/zai-org/ZCode` lists v3.14.3, v3.15.1, v3.17.1, v3.17.2, v3.18.2 and v4.0.0 and no
3.16.2 (checked 2026-12-08) - so there is no sha to name it by. The copy the port reads is a
snapshot, not a checkout: 26,141 files, manifest digest
`c7735821ac0f590f7a2796bd083da6c3a8ae22ee680129658a180f1624958b14`, computed as

    find . -type f -not -path "./node_modules/*" -not -path "./.git/*" \
      | LC_ALL=C sort | xargs -d '\n' sha256sum | sha256sum

Provenance: unpacked 2026-12-01 (directory timestamp) from the source archive the owner shared that
day; `package.json` says 3.16.2; the archive itself is not in this tree.

Rule: cite `path:line @ 3.16.2 (copy c7735821, 26,141 files)`. A line number read from any other copy
is not evidence about this one.

## Upstream 82a618d4 is not the porting reference

`zai-org/ZCode` at `82a618d43999f50b22115cfba5d602ec2c6b9e8b` is version 4.2.0 and the repository's
current `HEAD` (verified 2026-12-08). We consult it when a construct is missing from 3.16.2 and we
want to know where it went; it never adds a feature to this port and never removes one. The concrete
reason it cannot be the reference: 4.2.0 has dropped the eight database tools. At 82a618d4,
`apps/zcode-cli/packages/contracts/src/tools` has 51 entries and none beginning `db`, and the
handlers directory has 134 and none beginning `db`; those eight (DbQuery, DbSchema, DbSearch,
DbProfile, DbRules, DbLookup, DbRelation, DbStatus) are required in 2P mode by decision 36, so a
regeneration from 4.2.0 would delete them.

## The tool contract dump is generated from 3.16.2 by design

`backend/crates/reev-agent-tools/src/contract/tools.json` and `reference-schemas.json` are generated
from the 3.16.2 copy: `reference-schemas.json` records `generated_at` 2026-12-06 and the script that
produced it, and `backend/crates/reev-data/src/defs_gen.rs` says ZCode 3.16.2 in its header. The dump
carries 48 tools, eight of them the database tools above, and those eight are in scope. A reader who
diffs the dump against 4.2.0 will find them missing upstream; that is not stale tooling to be
removed.
