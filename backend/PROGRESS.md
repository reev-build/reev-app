merged-52: o65 (hub.rs 3-way: thresholdSet + kept model fan-out), o69 (cumulative 66-69) agent-core 222, android 15/15
merged-53: o70 (cumulative 66-70) + mailbox wiring in inproc.rs (root files_dir/agent/mailbox). core 225, android 15
merged-54: o71 sanitizer (core 227); node cargo feature on reev-android+reev-hub (default on, APK --no-default-features); host tests fixed for inproc default (agentMode in cfg, runtime.getState step dropped from selftest). android lib 15, host 5. SubagentPort impl + mailbox deliver still TODO (agent_<ulid> -> sess/run map in subagent_runs store).
merged-55: o72 (core 228) + reev-android subagent_port.rs DevicePort (Agent/Task/SendMessage registered; map files_dir/agent/subagent-agents.json; mailbox deliver+nudge; depth 1). android lib 17, host 5.
merged-56: StorePort (SubagentRunsPort over ext Store files_dir/.zcode/v2) installed as ecfg.subagent_runs. android lib 18. OPEN: DevicePort.launch bypasses engine broker (child uses default model, no policy run registration) - needs engine pub API spawn_subagent.
merged-57: o73 subagent supervision (core 233), workspace check clean, android lib 18
merged-58: supervisor stop() kills whole tree via terminate_process_tree_and_wait (+test), agent-runtime notifyRestarted in all modes + empty setCommandCatalog inproc (+host test). supervisor 13+, host 6
merged-59: o74 spawn_subagent + o75 mentions; DevicePort.launch thinned onto Engine::spawn_subagent (bg result -> parent mailbox + nudge); mailbox accepts ses_ ids; mention_reader.rs wired. core 243, android lib 20, host 6
merged-60: o76 memory propose/approve (core 248); instr_glue.rs: project_instructions + instructions_hash + FileMemoryStore wired in production agent. android lib 22, host 6. Memory extractor NOT wired (none exists on device).
merged-61: nested_instructions + memory_extract.rs (side-call extractor -> memory_propose). android lib 26.
merged-62: o77+o78 (skills_glue), PTY hardening (terminal.rs, services/mod.rs with_conn, hub.rs), bind_policy, browser_bridge + ReevBrowserHost.kt skeleton, manifest hardening, docs/SECURITY_STATUS.md
merged-63: models o29 (adaptive max_tokens, off), browser_tool + JNI browserAttach/Reply + global bridge, engine o79 (breaker), removed stale protocol/src/terminal.rs
merged-64: FGS/runtime Kotlin skeletons (service, CA bundle, plugin), manifest snippet; Rust unchanged from 63
merged-65: o80/81/82/83 (cumulative, applied by content), tools delta15 (3-way mcp_client/lib), delta-53 harness pieces (held_choice, upload/search events, staged_meta, Stop admission)
merged-66: reev-workflow stage6 (script/strip, qjs feature-gated, ports); default 32+14+7+ports tests green; quickjs feature not built here
merged-67: startup fix (fancy-regex compile cache in models rules.rs, builtin() OnceLock; android startup test), models overlay30+31; models 243+3, android lib 32
merged-68: route observe wired (ObservingModelClient around router, set_route_handler, 3 channels, flush on shutdown), OFF default; android lib 33, hub green
merged-69: wf stage7, o84-o88 (85-88 cumulative), models o32+o33 tier_ladder + inproc wiring (ecfg.tier_ladder), tools d16-d18; core 275 models 250 tools 256 android 33
merged-70: tools d19 (jsrepl instrument), overlay89 approval preview, permission-payload riskLevel patch (by hand), nested reev-workflow/reev-workflow deleted, sync notes; core 276 tools 276 protocol lib 119 + suites
merged-71: models overlay34 media parts (270 with --features auth,net), reev-context golden for array tool_result; android 33
