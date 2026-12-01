# reev_state: Zustand to Riverpod mapping

Pure Dart package (`riverpod` only, no Flutter import) so the whole state layer runs under `dart test` and can be used from Flutter via `flutter_riverpod` (same `ProviderContainer`). Follows `foundations/state-architecture.md`: server truth in one repository per session, Rust owns server-list caches, UI state in Notifiers, one `PrefsRepository`, `WorkspaceKey` family args, `autoDispose` per session, one publish per frame.

Run: `dart pub get && dart analyze && dart test` (92 tests).

## Ported (web store -> Dart)

| Web | Dart | File |
|---|---|---|
| ConversationProjectionStore | `conversationProvider(sessionId)` + `ConversationRepository`, `applyDelta` | conversation/ |
| SessionDataLayer + row pool | provider registry (autoDispose family); row identity = `(rowId, revision)` compare in UI | conversation_providers.dart |
| SessionsIndexStore | `sessionsIndexProvider(WorkspaceKey)` | sessions/sessions_index.dart |
| zcodeSessionStore (split) | `taskRuntimeProvider`, `pendingInterventionsProvider`, `activeTaskProvider`, `taskNavHistoryProvider`, `ComposerCommandBus`, `workspaceConfigProvider` | runtime/ |
| TaskQueryCacheStore | `taskListProvider(descriptor)`, `taskMetaProvider` (entities + unread overlay) | tasks/task_list.dart |
| TabStore | `tabsProvider` | tabs/tabs.dart |
| WorkbenchGroupStore + PaneLayoutStore | `paneLayoutProvider` (tablet only; phone = single pane) | shell/misc.dart |
| ComposerDraftStore | `composerDraftProvider(scope)`, `PendingTaskDrafts` | composer/composer.dart |
| ComposerAttachmentUploadStore | `attachmentUploadsProvider(scope)` | composer/composer.dart |
| HighspeedTurnStore | `highspeedFromRows` (derived, not a store) | shell/misc.dart |
| McpStore | `mcpServersProvider` + `addServer(McpSource, ...)` (6 triples -> 1) | resources/ |
| PluginManagementStore + PluginStore | `pluginsProvider` (merged) | resources/ |
| HooksStore, SkillStore, CommandsStore | `hooksProvider`, `skillsProvider`, `commandsProvider` | resources/ |
| SubagentsStore + SubagentsContextStore | `subagentsProvider` (merged) | resources/ |
| AutomationManagementStore | `automationsProvider` (form fields = widget state) | resources/ |
| OffPeakTaskStore | `offPeakTasksProvider` | resources/ |
| SavedWorkflowStore, WorkflowRunSavedStore, workflowRunAckStore | `savedWorkflowsProvider`, `workflowRunMatchProvider`, `workflowRunAckProvider` | resources/, shell/misc.dart |
| DynamicWorkflowAvailabilityStore | `featureFlagsProvider` | shell/shell.dart |
| WorkspaceHookReviewStore | `PendingInterventions.hookReviews` | runtime/ |
| ConfirmDialogStore + AlertDialogStore | `dialogQueueProvider` (merged) | shell/shell.dart |
| GlobalNoticeStore | `noticesProvider` | shell/shell.dart |
| FeedbackStore | `feedbackUiProvider` | shell/misc.dart |
| connectionHealth | `connectionHealthProvider` | shell/shell.dart |
| LiveClockStore | `liveClockProvider` | shell/shell.dart |
| StartPlanQuotaReminderStore, SessionQuotaBannerDismissalStore | `bannersProvider` | shell/shell.dart |
| CodeCommentPreviewStore | `codeCommentsProvider(bucket)` | shell/misc.dart |
| ConversationShareSelectionStore | `shareSelectionProvider(session)` | shell/misc.dart |
| plain localStorage keys | `PrefsRepository` + `PrefsKeys` (names byte-identical) + `settingsProvider`, `PromptHistory`, `TaskOrderPrefs`, `PendingCommandsLedger` | prefs/, shell/ |

Dropped as the report says: SourceSettingsServiceStore, RemoteWorkspaceSessionStore, CuaPermissionStatusStore, EmbeddedBrowserPermissionStore, ModelTrajectoryStore (route argument). Settings `*-intent` keys become route arguments (not stored).

## Deliberate deviations from web (all documented, all tested)
1. Locale is `en | ar | null(system)` only. Old `zh*` values load as system; `setLocale('zh')` is rejected.
2. `DialogQueue` queues a second dialog instead of rejecting it with "dismiss" (a phone must not lose an alert). Same `intent` still coalesces.
3. Typed `TransportError` (kind) replaces brand-name string matching; `TransportError.fromMessage` keeps every legacy marker so old CLIs classify the same.
4. Task list uses one list endpoint (`TaskListSource`), no shard bookkeeping. Cold-start snapshot cache (`zcode-task-snapshot-cache:v1`) is kept, bounded to 12 lists.
5. Composer draft keeps `text` + `mention`; `editorStateJson` (Lexical) becomes `documentJson` for the Flutter composer. Legacy-claim migration dropped (fresh app).
6. `v4ClientId` generated with `Random.secure`.

## Behavior kept (9 "tricky" items from the report, test per item)
Snapshot replaces / delta only if `fromSeq == seq` / gap -> recovery then forced snapshot; backoff 250/1000/3000/8000 then manual retry; content fault never retries; 2 s accepted-input grace recovers, never replays; one publish per frame tick (50 delta frames -> 1 publish); never-trust-persisted-layout; unread overlay survives refresh; draft scope keys + version 1; pending-command ledger for crash recovery.

## Assumptions to confirm (not in the report, I picked a default)
- Row/snapshot JSON field names beyond those read in `apply.ts` are passed through untouched. `workflowRun.updated/removed` are now a faithful port of `workflow-runs-delta.ts` (`conversation/workflow_runs_delta.dart`), verified against the 226 projection oracles (`tool/projection_conformance.dart`, `tool/wire_conformance.dart`, `test/oracle_conformance_test.dart` with `REEV_ORACLE_DIR`).
- Plan/turn-navigator revision bumps are approximated (`ExitPlanMode` tool name / `isPlan`). Check against `shouldInvalidatePlanDirectory` in the source when the plan page lands.
- `TabsNotifier` persists under a new key `zcode-tabs-restore:v1` (web used a host-side restore API).
- Whiteboard, marketing touch, plugin UI host stores are not ported (report default: drop/defer). Remote ssh/wsl/docker stub not created.
- `loadOlder` window cap (800) evicts from the oldest side after prepend, matching web `evictExcessOlderRows`.

## Not done / next
- No real transport: `ConversationTransport`, `SessionsIndexTransport`, `TaskListSource`, `ResourceRepository`s are interfaces; wire them to the Rust WebSocket client (JSON). Providers throw `UnimplementedError` until overridden.
- Persistence adapter: `KvStore` has only the in-memory impl; Flutter adapter over SharedPreferences is ~20 lines, to be added in the app package (kept out so this package stays Flutter-free).
- Not wired into the `skel/` Cargo/pubspec workspace (skel root pubspec lists only `app`); add `packages/reev_state` to `workspace:` and `resolution: workspace` when the app package exists.
- Not run against the web conversationProjectionStore tests (oracle) or recorded V4 transcripts; PH0.4 captures from the Node agent should be fed to `ConversationRepository` as the next conformance step.
