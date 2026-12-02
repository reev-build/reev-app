# Git conflict resolution: service contract (v1 draft)

Owner of the UI: reev_git (`GitConflictService`, `GitConflictController`,
`GitConflictList`, `GitConflictFileView`). Owner of the implementation:
the Files / workspace backend lanes. The original REEV git UI has no conflict
flow, so this is new surface. Source of truth for Dart types:
`packages/reev_git/lib/src/conflict.dart`.

All paths are workspace-relative, `/` separated. Every call may fail; the UI
shows the error text (`git.conflict.error`). Calls are per workspace root.

## listConflicts(workspacePath) -> GitConflictFile[]
Files with unmerged index entries (`git ls-files -u`), ordered by path.
Each item: `path`, `hunkCount` (conflict regions in the working-tree file),
`resolvedCount` (hunks already resolved through this API in the current
merge/rebase/cherry-pick/stash-pop session). Empty list when none.
A binary or delete/modify conflict has `hunkCount: 0` and is shown but not
resolvable here (UI shows no hunks; resolve in a desktop client).

## getConflictHunks(workspacePath, path) -> GitConflictHunk[]
Parses conflict markers from the working-tree file.
Each hunk: `index` (0-based, stable while the file is unresolved),
`oursText`, `theirsText` (bodies without markers, line endings preserved),
`baseText` (diff3 base, nullable), `oursLabel` and `theirsLabel` (the ref
names from the marker lines, for example `HEAD` and `feature/x`), `choice`
and `manualText` when the hunk was already resolved.

## resolveHunk(workspacePath, path, hunkIndex, choice, manualText?)
`choice` is `ours | theirs | both | manual`.
- `both` = ours then theirs, joined with exactly one newline if needed.
- `manual` requires `manualText` (may be empty string); other choices ignore it.
Idempotent: choosing again replaces the previous choice. Must not stage the
file. Must keep hunk `index` values stable until `markResolved`.
Errors: unknown hunk, file changed on disk since `getConflictHunks`
(UI re-opens the file).

## markResolved(workspacePath, path)
Requires every hunk resolved. Writes the merged file (markers removed), runs
`git add -- path`. Error when a hunk is unresolved (UI keeps the button
disabled until all hunks have a choice, so this is a safety net).

## Out of scope for v1
Continue/abort of the merge or rebase, binary conflicts, whole-file
ours/theirs shortcut (`git checkout --ours`). The UI can call those later
through a separate method once the backend lane picks them up.

## Events
None. The UI refreshes the list after `markResolved` and on pane open.

## Backend status
Delta f7993443 implements v1 (listConflicts, getConflictHunks, resolveHunk, markResolved). When the file changed on disk the server errors with "changed on disk since getConflictHunks"; `GitConflictChannelService` maps it to a stale error and the controller reloads the file and shows git.conflict.reloaded.
