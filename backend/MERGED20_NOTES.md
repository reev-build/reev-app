# merged-20 working tree (w) - applied so far (base merged-19)
APPLIED: services d1; shell d2 backend part (createSelectionSideSession); ws-gate fix (+ --no-default-features ok);
 ext 7,9(->10),12,14 (crate + mcp_client/mcp_remote); models overlay10 -> overlay16 bundle (models crate + core + inproc);
 engine overlay15->16; ws 20,21,22 (cumulative, hand-merged); backend delta-3 (taskgroups/cloud-content);
 R&D A3->F,G,I (context), B bandwidth, D repo_map, E session_search (+registered in inproc); git-checkpoint; remote-projects; highspeed;
 git-conflict (services/git_conflict.rs, methods probe 130); tools d1->d2->d3->d4 (egress, browser backend);
 data s1c->s1d->s1e (reev-search, reev-snapshots); android runtime delta placed in android/runtime-delta (not wired).
 Extra: UreqHttpClient.get_no_redirect + redirect_location in reev-agent-models/web_net.rs; Engine::wire_snapshot restored.
LAST STATE: workspace builds clean (--all-targets). Last full test run rc=124 (timeout) at 522 passing / 0 failed (incomplete).
TODO (newest cumulative per lane): ext16, tools d5 (+K patch), models overlay11, engine overlay17, data s1g, R&D K,N,O,
 a11y6/rtl2/design slim/firstrun/git-ui (frontend: not in Rust tree), reverify test run, package merged-20.

## merged-21 (build-green, built 01:47) = merged-20 interim (sha 6cd4a09f8d13) plus:
git-blame-worktree, review-read, review-write-core, review-commit (methods probe 156), data s1k + s1l (gix feature off), reev-workflow stage1,
R&D Y, Z (sanitize_bidi), share-discovery. NOTE: data deltas s1h-s1l ship under a "skel/" prefix; mapped by hand to repo root (only
reev-snapshots/reev-data/reev-search/reev-highlight files that differed were copied).
NOT applied: engine overlay19 (engine lane rebases), rewinder wiring, SessionSearch current_session, reev-fts hub wiring, android runtime delta wiring,
Y's harness field (refetch_bench example kept at V's version).
TESTS: per-crate counts still pending.
