# reev_diff_viewer

Flutter port of the original REEV diff rendering. Ground truth: original
`packages/ui/src/components/ui/{diff-viewer,lightweight-diff-preview}.tsx`,
`lib/patchDiffPreview.ts`, `GitPane/helpers.ts`, `docs/ui/diff-viewer.md`.

## What the original has (and this port matches)
- UNIFIED only. No side-by-side (the Unified/Side-by-Side tab in the legacy
  `components/DiffViewer.tsx` is dead code: state never read, component not
  mounted). No hunk navigation. Parent decision: do not add either.
- Rich view (pierre `PatchDiff`/`MultiFileDiff`): bars indicators, word-alt
  intra-line highlight, `simple` separators for patch input, `line-info`
  ("N unmodified lines", tap to expand) for before/after input.
- Lightweight fallback for unsafe patches (multi-file, parser rejection,
  metadata-only, >1200 lines or >180k chars, hunk line >1200, create/delete,
  lockfiles, .gradle/.gradle.kts, .sh/.zsh), 800-line head/tail truncation
  with an "N lines omitted" marker row.
- Colors: diffAdded/diffRemoved tokens; row 14%, gutter 18% over background,
  3px bar, colored numbers (`ReevDiffStyle.original`). The 22% in the brief was
  a guess; the original wins.

## API
- `ReevDiffViewer.patch(patch:)` runs `planDiffPreview` then renders rich or lightweight.
- `ReevDiffViewer.contents(before:, after:)` rich view, expandable gaps.
- `ReevRichDiffView`, `ReevLightweightDiffPreview`, `planDiffPreview`,
  `plainTextPatchFallbackLines`, `countPatchFileDiffs`, `parseUnifiedPatch`,
  `diffContents`, `wordDiff`.
- `ReevDiffLabels` for localized "unmodified lines" / "lines omitted" (the
  original ships these as intl keys `diff.preview.truncatedLines`; wire to the
  ARB key). `spanBuilder` hook for syntax highlighting (shiki in the original).

## Port notes / limits
- Code is always laid out LTR with the gutter on the physical left (original
  uses `sticky left-0`); labels follow the ambient direction. Physical
  alignments in diff_list.dart are intentional.
- Gutter is sticky on horizontal scroll. Wrap and scroll modes both supported.
- Not ported: syntax highlighting engine; pierre's parser is replaced by an
  own strict unified parser (same rejection cases covered by tests); the
  original's unreachable file-type branch.
- The "diff-header: open file" action and git-pane wiring belong to the git UI / side pane tracks.
