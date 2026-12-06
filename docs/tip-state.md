# REEV tip state

A ledger, not documentation. Updated in the same commit as any placement that changes what it says.

Tip at this file's last write: **the browser wave commit, row 47**, or a later docs-only commit on top of it, on `batch-rb2`; both remotes pushed, clean tree (only my three untracked match*.py helpers, never added). This file's own commits are not rows below; the head is whatever `git log -1` says.

Frozen Rust base: tag **rust-base-2026-12-06** on **379dc5f**. Tarball https://github.com/reev-build/reev-app/releases/download/rust-base-2026-12-06/reev-app-rust-base-2026-12-06.tar.gz , 87,862,156 bytes, sha256 36a3491f6435373e9f4f00a341cf626edb43a68e59eba32f34533d02c2ec8723, re-downloaded tokenless and digest-verified. A Rust patch is cut against that tag, not against a branch head.

## The 44 commits on the tip, oldest first

The range starts at `b25d246` (webfetch links, itself placed tonight and superseded by `e949516`), which is the parent of the first row.

| # | commit | what it is | note |
|---|---|---|---|
| 1 | `7b8dd08` | test(tools): a stale assertion, not a pre-existing defect | 04-preexisting-test-fixes, simple.rs half only |
| 2 | `cfd5962` | feat(composer): the model picker names each effort level | composer effort stack 1/5 |
| 3 | `fbf8aec` | refactor(composer): one word per effort level, shared by both surfaces | composer effort stack 2/5 |
| 4 | `92621af` | test(composer): golden for the effort pill | composer effort stack 3/5 |
| 5 | `a6fd656` | feat(composer): toolbar collapses in a ladder as width runs out | composer effort stack 4/5 |
| 6 | `6cdf1cd` | feat(composer): brain glyph on the effort pill | composer effort stack 5/5 (brain glyph) |
| 7 | `bd978fc` | composer: hide reev_state's Row typedef so context_usage.dart compiles | composer-row-hide: Row typedef hidden so context_usage.dart compiles |
| 8 | `d038d6a` | fix(webfetch): a page with no readable text is a named failure, not an empty success | webfetch-empty-page |
| 9 | `cb62950` | feat(session-pane): unread dot summary (pane lane, cut at 26a25e0) | pane lane, cut at 26a25e0 |
| 10 | `627f32f` | feat(session-pane): tool order and turn group state (pane lane, cut at 26a25e0) | pane lane, cut at 26a25e0 |
| 11 | `d347a5d` | test(session-pane): shared scroll-off helper (pane lane, cut at 26a25e0) | pane lane, cut at 26a25e0 |
| 12 | `03e9abf` | feat(tools): deferred tool loading, re-cut placed whole over the earlier cut | 01 re-cut, placed whole after reverting 94fff04 |
| 13 | `5803117` | feat(tools): ToolSearch catalog schema | 02 tool-search schema |
| 14 | `8da4fda` | fix(security): a deferred SendMessage still counts as a send | 03 send-class taint, android egress_approval forwarding included |
| 15 | `e949516` | fix(webfetch): the link footer is bounded, and says so | webfetch link footer, delta against b25d246 (which it supersedes) |
| 16 | `047c26f` | fix(engine): repair orphan tool calls left by a crash mid-call | P2 orphan repair |
| 17 | `5c084bc` | fix(models): the model catalog is wired on device | model catalog wiring - RED (E0599 with_model_catalog); companion 02e455d placed after |
| 18 | `644573f` | feat(engine): a turn error carries a code and whether a retry could help | p6 turn-error code, placed by 3-way |
| 19 | `17ac4b4` | ci(goldens): render the db_profile pair on the runner, commit only what differs | GATE: new db-profile-goldens job |
| 20 | `f470290` | ci(goldens): let a push to this file trigger the db_profile render | GATE: push trigger for the goldens render |
| 21 | `5557149` | ci(gates): close the quote the three-number echo never closed | GATE: the three-number echo had an unterminated quote |
| 22 | `268e1ff` | perf(pane): the diff list and the mention panel build only what they lay out | LV lazy lists |
| 23 | `97245a0` | fix(supervisor): reap the orphan, verify before swapping the rootfs, bind locally | wave4 supervisor |
| 24 | `5803973` | ci(gates): a run that executed zero tests is its own outcome | GATE: bash -n pre-step, exit 3/4, totals |
| 25 | `bad8e88` | ci(goldens): the db_profile render comes back as an artifact | GATE: goldens render returns as an artifact |
| 26 | `fbb23da` | docs(pane): the 60% cap on the lazy viewport is a choice, not a measurement | LV 60% comment delta |
| 27 | `d2ac3a4` | test(app): the conversation_find fixture was (4,10), not the query's range | conversation-find fixture test-only |
| 28 | `48c0c2d` | ci(gates): a package that did not run says so, apart from one whose tests failed | GATE: DID NOT RUN line, apart from a real failure |
| 29 | `7ab35d5` | test(goldens): the db_profile pair, recorded on the gating runner | db_profile goldens recorded on the gating runner (en 87494 / ar 97080 bytes) |
| 30 | `7d89082` | fix(pane): the thought row gives ground at x3.0 text scale | thought row at x3.0 text scale |
| 31 | `6056fcb` | perf(pane): the subagent runs page builds the cards it shows | SA subagent-runs-lazy |
| 32 | `f51b8ed` | fix(pane): a find hit lands at the reading line, not the bottom edge | reveal lands at the reading line |
| 33 | `02e455d` | feat(protocol): ZCodeSessionService carries a model catalog | model catalog companion - pair with 5c084bc |
| 34 | `591f935` | fix(rewind): the boot path opens the snapshot store recovering | rewind boot recovery |
| 35 | `379dc5f` | fix(offpeak): every wait_ready site has a deadline | offpeak deadline - FROZEN BASE, tag rust-base-2026-12-06 |
| 36 | `968d417` | docs(test): the panel-anchor note carries the measured state, not the old numbers | panel-anchor comment |
| 37 | `a5f6881` | fix(protocol): a materialized attachment survives a blob miss | attachment materialized fallback, applied clean |
| 38 | `a4e12e5` | feat(browser): the UA override, derived from the device rather than written down | stealth UA override - typechecks, 17 JVM checks green |
| 39 | `4fab741` | Revert "feat(browser): the UA override, derived from the device rather than written down" | revert of a4e12e5 (superseded 12 minutes later by the wave) |
| 40 | `94c1945` | feat(browser): refuse a request on its resolved address, not its host string | browser wave (UA + private-address) - DID NOT COMPILE at ReevBrowserHost.kt:173 |
| 41 | `2fba1c9` | ci(gates): run the JVM half of the browser host instead of trusting a lane | GATE: kotlin-overrides job, runs the JVM harnesses |
| 42 | `5fc1dfa` | revert(browser): the private-address wave does not compile at its call site | revert of the wave; UA half restored, tree == a4e12e5 for app/backend |
| 43 | `b1f1c2e` | ci(gates): compile the Android browser host, so a call site cannot land unchecked | GATE: android-host-compile job (typechecks the Android host against android.jar) |
| 44 | `334d18d` | fix(engine): an unanswered permission prompt denies with "no answer" instead of pinning the turn | permission/elicitation timeout v2 - the settings read is reused, not re-parsed |
| 45 | `5d1fa64` | test(protocol): a reattaching client is served the live session, not a rebuilt seed | asserts the seed provider is asked exactly once across two clients; first execution is the gate |
| 46 | `6e0eaec` | Revert "feat(browser): the UA override, derived from the device rather than written down" | the re-cut carries that half byte-identically, so the tip gives it back for the whole to land - not a workaround |
| 47 | `b753d60` | feat(browser): refuse a request on its resolved address, and derive the UA from the device | browser-wave1-recuts, sha256 50d64e15; tree byte-identical to the lane (127313a7) |
| 48 | `9e6bc83` | fix(app): a session is live once the hub acks, not because a clock says so | client-side staleness rule deleted; three lines rebased by hand in main.dart, proven equivalent |
| 49 | `d1cfbe6` | feat(browser): the CDP client, transport-independent half | 18 checks vs a fake server; found a wrong mask bit and CdpMalformed-instead-of-CdpClosed |
| 50 | `76accb0` | ci(gates): the JVM jobs find the cdp client too | host typecheck 9 files, android-free 6, 59 checks across 3 harnesses |
| 51 | `2996d19` | fix(protocol): a checkpoint that cannot be written is no longer indistinguishable from one that was | two diagnostic marker blocks in the same patch were NOT placed |
| 52 | `0c72e92` | docs(protocol): the gate on bump_epoch sits on bump_epoch | comment only; review gate on the change that would create the defect |
| 53 | `b527849` | feat(browser): a per-session workspace preview listener, as a component | port not threaded into the policy, and checkUrl blocks 127.* anyway |
| 54 | `b0b6fa9` | ci(gates): the preview listener joins the files the JVM jobs compile | runtime lists stay named; auto-detecting Android-free failed on ReevTzOffset.kt |
| 55 | `17044a5` | chore(android): delete the second copy of the browser host | the live host in app/android is the only copy; backend skeleton deleted |
| 56 | `4209ff8` | fix(browser): the allowlist is scoped to a host and a port, and checkUrl consults it | 127.* is still refused by checkUrl regardless of the allowlist |
| 57 | `20b1ce7` | ci(gates): a second definition of a security-relevant symbol fails the gate | symbol list widened again at row 61 |
| 58 | `0264c03` | docs: the disk growth measurement, as the audit lane wrote it | verbatim from the audit lane, not re-measured here |
| 59 | `f9b8674` | fix(tools): the runtime reads each tool's own input_schema before the handler runs |  |
| 60 | `83ddb62` | chore(android): delete the other four skeletons, each had a live counterpart | all four had a live counterpart in app/android, so all four were deleted |
| 61 | `21233bb` | ci(gates): the shadow guard covers the resolver and the allowlist method | class Resolver and fun allows( each resolve once in the tree |
| 62 | `71636ea` | fix(fts): the recovery existed and the failure that needed it could not reach it | the lane's mutation check is the lane's, not re-run here |
| 63 | `982149c` | fix(fts): the per-session bound stops deleting the coverage it was meant to bound | measured on the lane's box, not re-run here |
| 64 | `99abe20` | fix(pane): a rotation keeps the reading row, keyed on the window and not the viewport | case 3 of 4; composer draft and caret across a rebuild, an open sheet re-measuring, landscape with the keyboard open, a non-rotation window resize and non-English locales are all uncovered |
| 65 | `d4e7d9a` | fix(tools): the approval path now runs the schema check, and four tools stop reporting success on failure | fail-before tests are the lane's; no Rust toolchain here |
| 66 | `bb302f6` | test(app): the usage fake records both calls instead of the last one | day-vs-model was a test bug, not a grouping regression |
| 67 | `4ccaad1` | fix(protocol): turn.error keeps its error kind across the wire, so the banner shows a real code | end-to-end gate in the patch; the four tests' runs are the lane's |
| 68 | `15d2c8b` | fix(store): the derived logs roll on the compaction that already runs | reachability verified at spill.rs:109, edit.rs:327, ops.rs:336; numbers are the lane's |
| 69 | `1a2ad5d` | fix(tools): the approval path is tested, and bash stops reporting success on failure | audit's 9-tool isError count is really 6 reachable, 5 fixed; SendMessage and EvalWorkflowSnippet are not ours yet |
| 70 | `a11f6fa` | test(composer): the draft survives a rotation, asserted as behaviour and not as identity | measured green on 26a25e0; guards the user, not the current implementation |
| 71 | `971f393` | fix(protocol): the row spill is bounded, and the page floor tells the truth about it | a live session accumulated every evicted row for its whole life; first_row_id floor added so paging cannot lie |
| 72 | `0d8a2a8` | fix(store): the derived-log roll charges the newlines, superseding 15d2c8b | v1 charged line bytes but not the newline, 8,235 against an 8,192 bound; tree after revert+v2 equals the lane's tested tree |
| 73 | `6fb9566` | test(browser): the command descriptor is 24 commands ahead of the host, and the list is a ratchet | lane's first count of 38 was a line-per-label scan missing multi-label arms |
| 74 | `36395f2` | feat(tool cards): running and failed carry a status header row | lane's evidence on 26a25e0; tip apply clean, digest matched |
| 75 | `14b758a` | test(goldens): 27 re-cut baselines for the tool-card header and the two settings goldens | **also carries the 300ms turn-group collapse and the reduced-motion branch** (reev_motion.dart, turn_group.dart): my git add named the wrong directories and the next add -A swept them in, so the collapse has no commit of its own. Pixel match on this tree unproven until dart-gates renders it |
| 76 | `05cc8c8` | fix(protocol): the catalog tests unwrapped twice, which is why the lib test target did not build | ours, from 02e455d; one unwrap removed at each of two sites, assertions untouched |
| 77 | `f9ab72f` | fix(pane): a failed or stopped turn folds as itself, and a tools-only turn keeps its work | cut against 34bc52b; apply clean at the tip, lane's tests only |
| 78 | `aab21d3` | fix(composer): the landscape composer fits the keyboard block instead of overflowing it by 31px | 143px into a 112px block before; 113px box, zero overflow after |
| 79 | `7a4edde` | fix(app): a queue resume that throws is reported instead of swallowed | one catch, existing toast, no new string key |

## Open, so a wake does not have to rediscover it

- **The browser wave needs a re-cut.** `94c1945` does not compile: `ReevBrowserHost.kt:173` calls `resolver.refuseReason(r.url.host ?: "")` and the function needs `(host, allowlist, now)`. With `emptySet()` it compiles clean, so it is one argument. Reverted at `5fc1dfa`; the UA half is kept.
- **Decided, do not re-litigate: the allowlist is a parameter threaded from host configuration with an empty default**, not a host field and not a literal at the call site, because the preview listener has to add exactly one entry without editing the host. The re-cut must pass it at the call site.
- **overlay126 is next for the engine lane, on 379dc5f.** The base must not move under it. Nothing of mine is queued in front of it.
- **tools-bench-crate** is still unplaced and undecided (0b6a61e5 preferred, 189 lines).
- **No APK builds** until the work is finished, then one build carrying everything.
- **Goldens**: the baseline is whatever the gating environment renders (`7ab35d5`). A local re-cut is never the baseline.

## Gate, as it stands

`linux-gates.yml` jobs: `changes`, `dart-gates`, `rust-gates`, `android-aarch64`, `patch-guard`, `android-host-compile`, `kotlin-overrides`, `emu-demo-apks` (dispatch-only), `emu-screens` (dispatch-only).

`android-host-compile` and `kotlin-overrides` are new tonight and exist because the browser host's Android call sites were compiling nowhere. Both are digest-pinned downloads and both treat an unavailable toolchain as its own outcome (`exit 3`), a harness that printed nothing as `DID NOT RUN`, and zero checks as `exit 4`.

## Revyl, so nobody spends his minutes by accident

The Revyl minutes are **Ahmed's own account**, not a shared lane budget: free plan, 1,200 minutes a month, the minutes sitting on **ahmedelmohands058@gmail.com**, and he asked for them to be rationed and spent mainly on frontend performance and edge-to-edge/visual checks. Not for a smoke test. And a device run needs an APK, which is blocked by the build rule above.

## Patterns worth keeping

- **A design constraint belongs on the function it constrains**, not in a document nobody opens. `bump_epoch` in `backend/crates/reev-protocol/src/hub.rs` carries its own review gate: the facts that make today's behaviour correct, and the condition under which calling it in place would erase a live run from the projection.
- **A signal that looks like success because the failure had nowhere to go.** Four of these in one night: a harness that compiled the wrong files, a cap with no caller, an echo that ran zero tests, and a checkpoint write whose failure was discarded. When a result cannot be distinguished from a success, it is a defect even when the code happens to be right.

- **The engine emits `compact.completed`; the event log carries `payload.kind: "compact_completed"`**, underscore, inside a `session.updated` event. Anything that matches the compaction event by name needs the underscore form - the dotted name matches nothing and reads exactly like an event that never fired. It cost one lane a false negative, so it is written here rather than rediscovered.
- **`HubPaths` is the one shared object for sessions, snapshots and attachments.** A second paths object arriving with another patch - the maintenance pass was named as the next one to touch it - is a defect rather than a style choice, because two objects that both claim to own those paths is how the same disagreement the audit warned about gets built twice.
- **Test the bound, not the feature.** Twice tonight a lane caught its own bug by asserting the bound itself rather than the behaviour around it: the derived-log roll charging line bytes but not newlines, and the feed charging file bytes so a huge result still evicted everything. A bound is a number, and a test that checks the number is the only one that notices when the number is wrong.

## Lane self-corrections, worth more than the thing corrected

- The cdp lane's design note claimed `LocalSocketAddress.Namespace.ABSTRACT` needed API 26 and a raw-socket shim. It has existed since API 1 - the one-argument `LocalSocketAddress(String)` constructor defaults to ABSTRACT - so there is no shim and the socket layer is six lines, not JNI. The minSdk-26 caveat was wrong.

## Pre-existing base red, not ours

- **`reev-protocol`'s lib test target does not compile at this base**, and it is ours: `02e455d` (the companion to `5c084bc`) added tests that call `call(&r, "newSession", ...).unwrap().unwrap()` where `call` already returns `Result<serde_json::Value, (String, String)>`, so the second `.unwrap()` is `E0599: no method named 'unwrap' found for enum 'serde_json::Value'` at `crates/reev-protocol/src/services/mod.rs:1120` and `:1136`. Consequence: `cargo test` for that crate compiles zero test verdicts, and every test module inside the crate is outside every sweep. Not fixed with a fix-up commit on top; recorded here first.
- **`reev-extensions` did not compile at `ef40cf2` and did by `02e455d`** - and the mechanism is in the tree, not inferred: at `ef40cf2` the file carried an `s_` alias with two elided input lifetimes and one elided output lifetime, which is E0106. It was removed at `bd8bfa3` ("drop the s_ alias, rename the local that shadowed s"). So the blanket statement "reev-cli and reev-extensions do not compile at this base" is wrong in both directions: it is true of `reev-extensions` only at bases before `bd8bfa3`, and **`reev-cli` is still unverified** - no commit touched it in that range and no gate has compiled it since.
- The `reev-protocol` test-side mistake at `services/mod.rs:1120` and `:1136` is a **second `.unwrap()` on a value that is already unwrapped** - `call` returns `Result<serde_json::Value, (String, String)>`, so the fix is deleting one `.unwrap()` in the test, not changing `call`'s signature. Nothing lost a `Result` there.
- `clitics::hamza_seat_fold_is_opt_in_and_unifies_both_seats` fails on the untouched base `tree-26a25e0`, verified in a separate pristine copy with its own target dir. Recorded here so the next lane does not spend an hour proving it did not cause it.

- **Assert the harness did the thing it claims, before trusting its output.** Three instances in one night, one rule: `bash -n` on every extracted run block (a missing quote meant a step that ran zero tests); four counts per package with a distinct not-run number (a package that never built was reported as 12 failures); and a guard that a download URL starts with `https://` before it reaches curl (a ":"-split turned the scheme into a host and the compile job exited 3 on every run since it was added, so the browser host was never compiled by the gate built to compile it). A harness error must never be able to look like a verdict.

## Gate verdicts, 2026-12-06 01:55 (run 47584240416 on d75a3a4)

- **android-host-compile is GREEN, and it is the first real compile of the browser host in this repo.** It compiled ReevBrowserHost.kt, ReevBrowserExt.kt, ReevBlockMatch.kt, StealthOverrides.kt, PrivateAddressPolicy.kt, WorkspacePreviewServer.kt and the four cdp/*.kt files against android.jar. Before 4638e72 it never reached kotlinc at all.
- **rust-test-compile (new) is red on exactly one target: `reev-protocol` (lib test), 2 errors** - the double unwrap at services/mod.rs:1120 and :1136. `reev-cli` and `reev-extensions` both build at this tip, which settles the claim that went back and forth all night: only reev-protocol's test target is broken.
- dart-gates does complete: run 47582703107's job ran 18 minutes (23:29:53 to 23:47:57) and concluded failure. Its verdict at 06b855c: `app DOES NOT ANALYSE: 2 errors` (session_adapter_test.dart:212 and :213, since fixed at 7eb1954) and one load failure in the same file; 4,648 tests executed across the packages.

- **After any command that inserts, matches or selects, print the artefact it was supposed to produce.** Three invisible failures in one night: a `git add` that matched no files (so the next `git add -A` swept the change into an unrelated commit), a row insert whose anchor did not exist (the commit went through with no rows), and a `--check` path that named the wrong package directory. An exit code of 0 says the command ran, not that it did anything.

## Standing steps before any placement

- **Symbol resolution, every time.** Before placing a patch, grep the tree for every method and symbol it names and confirm each resolves. Then grep the same file's own `#[cfg(test)]` module for the struct or type it changed. `0f39c1d` made `McpManager.clients` and `.skipped` locks and added three fields; the shipped library was fine and three test literals in `mcp_client.rs` were not, so `reev-agent-tools`' unit tests stopped compiling and no unit test in that crate ran in any gate for two runs while every job reported its build green. A typecheck that covers `--lib` but not the test target misses exactly this, so the test module is part of the symbol pass, not a separate courtesy. An integration test or a Dart file that names something the tree does not have fails to compile and reads as a broken suite; the distinction between "the patch is wrong" and "the tree has a second consumer the lane did not see" is the point of the check.
- **Content over filename, and the patch counts as content.** The three method errors of one night share one root: a filename is not the change, a reverse check proves presence and never absence, and a symbol can be absent from the tree and present in the patch you are about to apply. So a presence claim is made by content in the tree; an absence claim is made by content in the tree *and* in the patch; and a symbol pass greps the patch's own added lines before calling anything missing.
- **A delivered patch with no placement confirmation is not delivered.** A lane that sends six patches and hears nothing back is right to report them delivered and the tree is right not to have them; only an inventory catches the gap, and it caught one tonight. Every patch message gets a one-line receipt naming the file and whether it applied, with the sha, even when nothing else happens with it.
- **The reverse check proves presence; content is the absence test.** `git apply --check -R` failing does not mean a patch is absent from the tree: on this tree a later commit has usually touched the same file, so the reverse patch cannot match even though the work is in. It proves presence when it succeeds and nothing when it fails. An absence claim is made by content - the files the patch creates exist or they do not, and the symbol it adds is live at a call site or it is not. The failure mode this prevents is not a wrong verdict but a confident one.
- **A lane's local run is not CI.** A local typecheck proves the code, a gate proves the pipeline, and neither proves the other. Say which one a result came from.

## Placements, 2026-12-06 02:00-02:12 on batch-rb2

One line each, in the order placed. "run dispatched" means a linux-gates run exists for that sha;
"placed without a run" means the sha is in the tree and only the tip-only run will ever see it.

- `07bfb82` - 2P mode readback: the composer adopts `settings.mode.current` from the snapshot and holds the user's pick as pending against its revision. `pane.ApprovalMode`, `approvalModeFromId`, `ConversationSnapshot.rest`/`.revision` all resolved; the snapshot key is pinned by `cas_and_validation` in `reev-protocol/src/services/mod.rs`. Run dispatched.
- `d640118` - composer slash panel: `/` is one list, commands then skills then subagents, `$` still skills alone, default row is the best fuzzy match across groups. Two of its four files are in reev_design, which the lane did not analyze. Run dispatched.
- `98d762d` - a failed turn keeps an assistant row with Retry in it, rebuilt from the failure the host already holds; `AssistantTextState` gains `failed`, and no switch over it exists anywhere in the tree. Run dispatched.
- `bf7b724` - reev-cli five defects: `skills list` resolves `--cwd`/`--workspace`/process dir, bare version, the reference's wording for unknown command and option, complete help, `doctor` without booting the hub. The lane compiled and ran it (12 passed, 0 failed, rust 1.90.0); one of the twelve is a stale test corrected, checked against `skills_glue.rs:165`. Run dispatched.
- `126ca5e` - composer follow-up: the group assertion is the exact kind sequence rather than a set of group names, and the preview comment matches the code. Run dispatched.
- `a4d3f8a` - bash capture bounded to 64 KiB head plus 1 MiB tail with the gap named and `stdoutBytes` reporting what the command produced; the reader still drains to EOF. The delivered diff also carried a 58-line Cargo.lock addition; left out. Run dispatched.
- `a811eaf` - power card gated on the hub's own echo plus a boot push of the stored value; `hub_http.dart` is the one loopback POST helper. Run dispatched.
- `559e5cd` - js: one fresh kernel per call, timeout path detaches instead of joining a wedged worker. Its Cargo.lock churn was left out, and the tree was then proved byte-identical to the v2 re-cut with `git apply --check -R`. Run dispatched.
- `eef5daf` - sidebar: grouped unread dot leads at 6px iconBlue, `+N`/`-N` change summary, remote badge behind a model flag, four goldens regenerated (real binary payloads; verified PNG signatures after applying). Run dispatched.
- `b439e57` - Android boots the hub on the stored power mode instead of a hard-coded `balanced`. Never compiled anywhere before it was placed: android-host-compile is the first compiler to see it. Run dispatched.
- `f013766` - `FileKvStore` coalesces a burst of sets into one rewrite; 13 encodes and 13 flushed writes became 1 and 1. Run dispatched.
- `eb3400f` - js kernel ceiling: 8 live kernels per tool instance, refused loudly at the ceiling, with the count named. Run dispatched.
- `330ecd0` - the kv prefs contract test plus a `kvFileName` constant, pinning the format the Android reader parses. Placed without a run.
- `2723bf0` - wire `accept()` takes the wire byte length so the assembler stops re-encoding to measure it. Placed without a run.

Twelve runs were stacked at 02:09 (six in progress, six queued), so most of these shas have a run queued
rather than a verdict. Attribution stays per-commit until 04:00; after that, one tip-only run and the
unattributed middle named explicitly.

**Retracted, and recorded here so the wrong version cannot be quoted back:** an earlier entry in this
section said `reev_state` `test/ws/ws_unit_test.dart` had 9 real failures on pristine `f013766`. It does
not. The test defaults its fixture directory to a sibling checkout (`../../reev/...`, ws_unit_test.dart:11)
while the fixtures live in-repo at `backend/crates/reev-protocol/tests/fixtures`, so all nine were
`PathNotFoundException` at the file open on line 12, before any assertion ran - which is why crc32 and
reassembly appeared together: nothing in that group executed. With `REEV_FIXTURES` set, ws_unit_test is
16/16 green on pristine `f013766` and on the patched tree. The gate was green all along because
`linux-gates.yml:48`, `goldens.yml:24` and `db-profile-goldens.yml:23` already set that variable; only a
local run without it goes red. Read `reev_state` normally. The test-side hardening so a local run reads
green rather than nine path errors is with the shell lane.

## Which branch is authoritative

`batch-rb2` is the branch we ship and the branch to cut every patch against. It became the default branch of
`reev-build/reev-app` on 2026-12-06 (API PATCH, confirmed by a fresh GET returning `default_branch:
batch-rb2`). Before that the default was `wip-stack`, which is 260 commits behind `batch-rb2` with
`ahead_by: 0` - it predates everything built tonight.

That default is the reason two lanes cut patches against a base that was hundreds of commits stale: a plain
`git clone`, a bare `git ls-remote`, or reading HEAD all returned `wip-stack`, and their diffs were correct
for the tree they were given. If a patch from outside fails to apply, check the base it names before
suspecting the change - `refs/heads/wip-stack` is what a bare HEAD used to hand back.

`wip-stack` has not been deleted or renamed. It carries nothing unique (`ahead_by: 0`), but removing a
branch is not a decision to take quietly, so it is flagged here instead.

## "Five patches failed" and "five patches were already in" look identical in a run log

The BE lane's maintenance series arrived as six patches. Five of them - bumpnote, ftsrecover, feedcap,
storeroll2, rowspill - were already in `batch-rb2` byte for byte, which it established by reading the tree
file by file rather than by trying to apply them. A lane that tried to apply them would have reported five
failures, and a reader of the run log would have seen five reds and concluded the branch rejected its work.

Before treating a patch that will not apply as a rejected change, check whether the change is already
present: `git apply --check -R` against the tree proves a delivered patch is in place byte for byte, and it
is faster and safer than reading a diff by eye.

### The default-branch change is provably safe, not hopefully safe

`main` in `ahmedabdo29cc-otlobx/reev-app` is an ancestor of `batch-rb2`: compare reports ahead_by 975,
behind_by 0. Nothing exists on `main` that `batch-rb2` does not contain, so pointing the default at
`batch-rb2` cannot hide or strand a commit.

`wip-stack` is different and is the one to be careful with: it diverges by seven commits (behind_by 266,
ahead_by 7), and those seven are a re-cut of the tool-identity series plus a Rust `js_reset` tool and its
registry entry - an engine change `batch-rb2` deliberately does not make. **Do not merge it, do not build it,
do not delete it.** A lane that finds that branch and reasons about it needs to know which of those three it
is; it is none of them.

### `git apply --check` is not sufficient

A patch can apply cleanly and still be wrong. The models lane's first context-breakdown cut had copied its
local copies of two screens over the newer tip, and `git apply --check` would have passed it; the diffstat is
what caught it, showing `state_session_controller.dart` at -92 lines in a patch that was supposed to add a
field.

So: read `git apply --stat` before placing anything, and treat any deletion in a file the patch did not
intend to change as a defect in the patch rather than as a rebase artifact. A patch that legitimately deletes
lines outside its stated scope needs a sentence in its message saying why.

### The two earlier placements that delete lines, and why

Written retroactively, because both predate the rule above and a reader will wonder about them.

`cf0b38b` (reev-maintenance-pass) deletes two lines from `backend/crates/reev-protocol/src/attachments.rs`.
Both are the same expression - `let tag: String = Sha256::digest(r.as_bytes())...` - inlined at two call
sites, replaced by calls to the `materialized_tag(r)` helper the same patch adds. Same computation, same
value, one definition instead of two, and both sites are in the file the patch is about.

`1da81f5` (settings-search-geometry) deletes 31 lines from
`packages/reev_settings/lib/src/widgets/parts.dart`: the old search field's whole `InputDecoration` - an 18px
prefix icon, a suffix `IconButton` for clear, `contentPadding: vertical 12`, and the enabled and focused
borders - replaced by the new geometry in the same widget. The deletions are the change itself, in the file
the patch names.

Neither is out of scope, which is why both went in. The rule exists for the case where the diffstat shows a
deletion in a file the patch was not about.

### A stack is composed before it is forwarded, not after

Each patch in a multi-patch stack can be verified against its own base and the stack still not exist. The MCP
cut is the case: the connect/disconnect pair was cut and checked on its own base, and the lane's own
mcp-list-and-status patch restructures `McpStatus::list` into `decide` and `spawn_attempt`, so the pair does
not apply on top of it - the `user_off` guard had no loop left to sit in. Every individual check passed and
the composition was never built.

So: a multi-patch stack gets composed on a pristine copy of the base, in the order it will be placed, and the
result diffed against the lane's own tree, before the first patch of the stack is forwarded. A stack whose
patches only work in an order nobody wrote down is not a stack.

State of the MCP stack in this tree, recorded so the next person does not have to rediscover it: the
connect/disconnect manager (`0f39c1d`) and live (`dfe423a`) halves are placed, and so are the session surface
(`32e7a55`: `connectLive`/`disconnectLive` on the mcp-pins channel, `McpClient::connect_live`/`disconnect_live`
and `LivePins` over them) and the `/mcp` slash with the `client_action` handler registry (`4bf3bb9`). That is
the whole stack the lanes cut; it is complete and it has never been compiled, so the first tip run is its first
compile. `McpManager`'s unit tests were fixed in `3eac324` after `0f39c1d` left them unbuildable. `mcp-list-and-status` is NOT -
it was never placed. `mcp_status.rs` therefore still has the old shape: `fn list(&self, params)` at :271 with
the `user_off` check inline at :310, and the associated `fn list(servers, mode)` at :382; there is no `decide`
and no `spawn_attempt` anywhere. A delta that assumes those two functions exist cannot apply here, and the
fix is not to re-cut over a placed commit.

To be explicit, because "never placed" and "dropped on purpose" look identical in a log six hours later:
`mcp-list-and-status` was superseded by an earlier cut, held pending a check, and never placed. The
restructure was then **declined**, not forgotten - the placed connect/disconnect pair is internally consistent
with the `list()` shape this tree actually has (`user_off` set at :103-106, checked inline at :310), so the
restructure buys nothing a user can see and is not worth re-cutting a working pair for. If it is ever wanted,
it needs a re-cut against the tip and the guard delta on top of it, composed and diffed before either is
forwarded.

## Where the evidence lives

- `/downloads/placement-log.tsv` - every placement, one line each.
- `/downloads/placement-ledger.tsv` - 420 patch files with content-matched verdicts.
- `/downloads/reconciliation-252.tsv` - the 252 names only main held.
