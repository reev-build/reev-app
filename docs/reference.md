# The reference tree (ZCode), pinned

"The reference" that REEV is a port of is **zai-org/ZCode**, a public repository. It is not an
archive that has to be re-shared: it clones from GitHub in about fifteen seconds (377 MB checked
out, 19,604 files at the pin below).

    git clone --depth 1 --filter=blob:none https://github.com/zai-org/ZCode.git zcode
    cd zcode && git fetch --depth 1 origin <sha> && git checkout <sha>

Pinned commit: `82a618d43999f50b22115cfba5d602ec2c6b9e8b`
(`chore: sync ZCode source v4.2.0`, committed 2026-12-07 19:13 +0800).

## Cite the sha, not just the line

Upstream force-syncs this tree - the pinned commit is itself a sync commit - so file paths stay put
but line numbers move. Every reference citation written into a patch preamble or an evidence note
should name the pinned sha next to the path and line, or it will drift under us.

## Verified at the pin

- `packages/services/src/skills/skillsService.ts`
- `packages/ui/src/settings/PluginStoreListView.tsx`
- `packages/ui/src/ToolCallBlocks/` (`ToolCallBody.tsx`, `ToolLayout.tsx`, `ToolPresentation.tsx`, ...)

## Licence

Apache-2.0 (`LICENSE`), with `NOTICE.md` and `THIRD-PARTY-NOTICES.md` in the tree. Reading it for
reference is what this pin is for; copying code across means carrying the notice with it.
