# reev_review: integration notes

UI over the `ReviewService` interface (lib/src/service.dart). All backend calls are mocked in tests (test/fake.dart). Nothing here talks to the hub, git or GitHub directly.

## Flow and rules the UI enforces
- Turn summary card: "N files +a -b", counts of pending/accepted/rejected, notice when a change came from a shell command, notice when there is no git repo (no Commit button, reject restores the snapshot, no undo).
- Review sheet: pill strip per file. Swipe toward the start side accepts, toward the end side rejects (mirrors in RTL). Custom semantics actions give the same two actions to screen readers. Tap opens the per-hunk page (ReevHunkReview from reev_code).
- Undo model: changes are already applied, so Reject = `applyPatch(patch, reverse: true)` (file patch or `hunkPatch`). Undo re-applies the same patch. The undo stack is cleared by a rewind.
- Stale check: before any write the UI compares `currentHash(path)` with the hash the turn summary reported. A mismatch writes nothing and shows "This file changed after the turn ended" with a Reload action.
- Caps: lists show at most 300 files ("N more not listed"). Binary, lock and huge (>2000 changed lines) files are collapsed and the diff loads only on "Load diff"; diffs over 400 KB also wait.
- Rewind: `restoreDryRun` lists conflicts (edited, deleted or created after the turn). Buttons: "Rewind safe files" (overwrite: false, conflicted paths skipped by the service) and "Rewind everything" (overwrite: true, behind a destructive confirm).
- Commit: message is generated (`generateCommitMessage`), editable, and never overwritten after the user types. Files can be deselected. The secret scan (`scanSecrets`) runs on open and on each selection change. Findings show pattern name, path and line only. With findings, or if the scan fails, the main Commit button is disabled and a separate destructive "Commit anyway" is the only way. The commit is local only. Nothing is pushed. Every commit is an explicit tap.
- PR: needs `hasGithubToken()`; without it a banner points to the vault. `createPullRequest` runs only on the tap.
- CI chip: `ciStatus(ref, etag)` polled by the controller. Delay 10 s, doubling to a 2 min cap; a 304 (`notModified`) keeps the previous state and grows the delay. Stops at passing/failing, calls `onCiTerminal` once (host sends the ntfy push; it should carry no log text).
- "Ask agent to fix": calls `onAskAgentToFix(UntrustedText{source: 'ci:<check>', text: <log tail>})`. The host must wrap it as untrusted data in the agent prompt. The UI labels the log "from CI, untrusted" and says it is sent as data.

## What the backend lanes must provide
turnSummary (with end-of-turn content hash per file), fileDiff, currentHash, hunkPatch, applyPatch (reverse/cached/dryRun), discard, restoreDryRun, restore, generateCommitMessage, scanSecrets (staged diff), commit (no push), hasGithubToken, createPullRequest (vault token, egress allowlist), ciStatus (check-runs + ETag, failed log tail).

## Decisions to confirm
- "Reject all" asks one confirm and then rejects file by file; each file is still stale-checked and undoable.
- Hunk reject/approve statuses roll up to the file decision when every hunk is decided.
- Arabic strings are machine drafts.
