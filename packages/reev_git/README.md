# reev_git

Flutter port of the REEV git UI (ground truth: original `packages/ui/src` Git*
components, `docs/git/ui-shell.md`, `docs/ui/header-git-branch-switcher.md`).

## Contents
- `GitPane` (source select, change list, lazy diffs through `reev_diff_viewer`, file actions, long-press menu)
- `GitActionButton` + `GitCommitDialog` + `GitPushDialog` (commit / commit and push / push, generate message, identity warning, push error with copy)
- `GitBranchSwitcher` (picker, create dialog, blocked and commit switch-assist dialogs)
- `GitGraphPane`, `showGitGraphDialog` (lane layout port of layoutAlgorithm.ts, CustomPainter, RTL mirrored)
- `GitHeaderCapsule` (+/- totals, opens the pane)
- `GitConflictList` / `GitConflictFileView` + `GitConflictController`; `GitConflictChannelService` is the wire adapter; the contract is the four methods in `conflict.dart`. Stale files reload and show `git.conflict.reloaded`.
- `GitHistoryView` (commit list + detail), `GitBlameView` + `GitBlameController` + `GitBlameService`, `showGitWorktreeSheet` / `GitWorktreeSheetBody` + `GitWorktreeController` + `GitWorktreeService` (contract in docs/GIT_BLAME_WORKTREE_API.md)
- Graph paging: skip by default. `GitGraphController(useCursor: true)` pages by `afterHash` when the service implements `GitGraphCursorService` (linear or main lane only; a bad cursor falls back to skip).
- `GitLargePatch` (virtualized diff for patches over `largePatchChars`), `getCommitGraphViaChannel` / `parseGitCommitGraph` (wire adapter for `getCommitGraph`, page size `gitGraphPageSize` = 200 = backend cap)
- Controllers: `GitRepositoryController`, `GitActionController`, `GitBranchSwitcherController`, `GitGraphController`

## Integration
- Implement `GitService` over the REEV protocol (the only I/O surface).
- Strings: `GitStrings` holds 185 keys named after the original message ids (`tool/git_en.json`, `tool/git_ar.json`); map to ARB. Arabic is machine drafted and needs native review.
- Last-turn source: call `GitRepositoryController.setLastTurnDataset`.
- Diff-header "open file": `GitFileActions` takes the callback; wiring to the side pane is the host's.
- Syntax highlighting: pass `spanBuilder` to `ReevDiffViewer` once a highlighter exists (not part of this package).

## Deviations
48dp rows/targets (original 32px); bottom sheets on compact widths and dialog-style picker instead of anchored popovers/selects; long-press instead of right-click; find-in-diff not ported; file-tree sidebar not ported (absent in current original code); real Arabic plural forms for count strings; shortcut hint shows "Ctrl+Enter" text.

## Tests
`flutter test`: unit (layout, strings, display helpers, controllers with fake service) + widget goldens (LTR/RTL x light/dark; pane, commit, push, push error, branch picker, graph), 2.0x text scale no-overflow check, no BackdropFilter check. `tool/check_rtl.sh` from reev_design passes.

## RTL rules (audit round 1)
- Digits are Western (0-9) in all locales via `GitStrings.number` (single flip point).
- Graph geometry mirrors in RTL (also applies to any future graph/chart axes).
- Commit subjects/bodies use first-strong direction (`GitBidiText`, `gitFirstStrongDirection`), start-aligned.
- File name and directory are separate bidi islands in pane rows; an Arabic name keeps its extension attached (fixture `docs/تقرير.pdf`).
- 2.0x RTL goldens (light and dark): commit dialog, push dialog with a long branch name, branch trigger and picker. Branch names are single-line with ellipsis (as in the original `truncate`), not wrapped.

## Revision 3
- Plurals: `files/moreFiles/omittedLines/unmodifiedLines` in `GitStrings` mirror the ARB forms `gitPlural{Files,MoreFiles,OmittedLines,UnmodifiedLines}` exactly (6 Arabic categories incl. zero). The host replaces them with the generated ICU methods (int `count`); the three `{count} files` keys render through `files()`.
- Timestamps are one LRI..PDI isolate. Push error text is raw git output only (pure LTR island); the localized text lives in the banner.
- Branch picker: at large text the dirty-count label moves to a second line; the branch name keeps priority.
- Pane rows: counts sit in a fixed-width start-side slot (reserved for "+9999 -9999") before the file name, so the name offset never moves. Not cross-checked against the original screenshot: the original source was deleted after extraction.
- Test viewports: 390x844, 412x915, 430x932 only.

## Revision 4
- `GitFileActions.onOpenFile` (and `GitFileActions.clipboard(onOpenFile:)`): shown as an icon button in the expanded diff header and as the first item of the file context menu. The shell wires it to the side pane. String id `git.changeContext.openFile` is a package stand-in (no original id; Arabic machine draft).
- Fixed: expanding a diff in the pane threw an infinite-height layout error (diff viewer needs `shrinkWrap: true` inside slivers). Now covered by `pane_diff_*` goldens.

## Revision 5
- Graph dialog restructured to match the original: pane header (graph icon, title, refresh) inside the dialog, corner close button, no separate dialog header.
- Added git.actionMenu.pushDialog.error.copyFailed (en/ar) with clipboard try/catch.
- Original dead strings (gitGraph.subtitle/metric.*/selectedCommit/inspectAction and other unreferenced git.* keys) are intentionally not rendered.

## Revision 6 (restyle, design tokens 6e6ff175)
- Option lists are separate ReevPillRow strips (source picker, branch picker, commit/push action list): no dividers, selected outline, dirty-count subtitle inline, 44 hit area via the token.
- Compact type scale and rounded buttons come from the new reev_design defaults.
- liveRegion on notices/errors. a11y tests: androidTapTarget and labeledTapTarget guidelines on the pane at 1x and 2x.
- Diff viewer 8cda3df9 lib is identical to the one already wired; nothing to change.

## Revision 7
- Graph row height 44 (full-row hit area, node is painted inside the row). a11y guideline tests (tap target, labeled target) for graph and branch picker at 1x and 2x, selected state asserted on picker rows. Spinner already respects disableAnimations.
- Guideline tests also cover commit dialog, push error dialog and graph dialog at 1x and 2x.
- test/theme_test.dart: GitPane picks up the app's Reev dark theme (themeMode dark, no explicit theme). Package imports only material_ui, never flutter/material.

## Revision 10
- Source select and refresh are fully rounded pills; graph commit detail rows are denser (all five rows fit without scrolling at 430x932).

## Revision 11
- Primary action buttons and header capsule: 32 visual, fully rounded, 48 hit area. ReevFocusRing (keyboard-only 2dp ring) around every InkWell control. Footer actions in the branch picker carry button semantics with label. Tests: motion_focus_test (static spinner under disableAnimations, focus rings present and tab traversal clean).

## Revision 12
- GitGraphCommitDetail now mirrors the original: surface panel, Subject block (label, wrapped subject with short-hash fallback, ref chips with branch/tag icon, head/tag borders), then 2-column grid commit/author, date/parents (short hashes joined by comma, '-' when empty). Fixed a bug where surface.withValues(alpha) turned the translucent surface token into a gray bar in dark mode (pane header and detail). New goldens graph_detail_refs_{ltr,rtl}.

## Revision 14 (mobile extras, opt-in, not in the original)
- GitFileActions.onStageToggle: swipe a collapsed row toward the end edge to stage (unstaged source) or unstage (staged source); mirrors in RTL; screen readers get a custom action; row stays in the list.
- GitCheckpointTimeline + GitCheckpoint model: pill strip per checkpoint, restore on tap (confirmation is the host's). Pure UI; the host maps the git-checkpoint service onto GitCheckpoint.
- Word-level diff already exists in reev_diff_viewer (wordDiff intra-line highlight). Conflict resolution not built: no service API and not in the original.

## Revision 15
- Conflict resolution UI (new, not in the original): GitConflictService contract in lib/src/conflict.dart and docs/GIT_CONFLICT_API.md, GitConflictController, GitConflictList (pill per file), GitConflictFileView (ours/theirs blocks per hunk, use ours/theirs/both/edit, mark resolved).
- GitHistoryView: commit list (pill per commit, ref chip, tap opens detail sheet, load more) over GitGraphController.
- Branch switcher already is a bottom sheet with search on phones; no change.

## Tokens and conventions
- Colors: `context.colors` only. Diff text and lines use `diffAddedText/diffRemovedText/diffAddedLine/diffRemovedLine` (ReevCodeColors). Small status text goes through `reevLegibleOn`.
- Type and spacing: `context.typography`, `ReevSpacing` (44 = `minTouchTarget`). Durations and curves: `context.motion` wrapped in `motion.effective`.
- Blur only on header and bottom nav; everything else is flat or fake glass.
- RTL: directional APIs only; code, paths and hashes use `GitCode` (LTR isolate), commit subjects use `GitBidiText`. Western digits everywhere. Arabic strings are machine drafts.
- Not built on purpose: merge, rebase, stash, cherry-pick, revert.

## Tests
Run from this package (`export PATH=$PATH:~/flutter/bin`):
- `flutter test` (viewport 390x844)
- `flutter test --dart-define=GOLDEN_W=412 --dart-define=GOLDEN_H=915` and `--dart-define=GOLDEN_W=430 --dart-define=GOLDEN_H=932` (goldens get a `_<w>` suffix)
- Regenerate: add `--update-goldens`. Sheet goldens capture `find.byType(MaterialApp)`.
- Lints: `dart run ../reev_design/tool/check_tokens.dart --warn lib` and `bash ../reev_design/tool/check_rtl.sh lib`
- Suites: widget, a11y (iOS 44 guideline), keyboard, states (error/empty/offline), perf (10k graph, 5k-line diff, 200 files), graph_wire (50k paging), conflict, blame/worktree, branch polish.
