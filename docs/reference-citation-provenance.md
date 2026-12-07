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
