import 'dart:async';

import 'package:reev_settings/reev_settings.dart' show BudgetExceeded, budgetExceededText;
import '../shell/memory_proposal_dock.dart' show MemoryProposalDockMount;
import '../shell/budget_hub.dart' show budgetProvider;
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart'
    show ReevToaster, ReevToastKind, ReevBanner, ReevBannerKind, ReevContext;
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart' as rs;
import 'package:reev_state/reev_state.dart' show rowTarget;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import '../l10n/app_localization.dart';
import 'session_pane_registry.dart';
import 'quota_text.dart';
import '../router.dart';
import '../shell/model_registry_hub.dart';
import '../shell/db_profile_hub.dart';
import '../shell/app_state.dart';
import '../shell/access_mode.dart';
import '../shell/followup_sync.dart';
import '../shell/cas_command.dart';
import '../shell/hub_error_text.dart';
import '../shell/gen_ui_host.dart';
import '../shell/git_summary.dart';
import '../shell/host_services.dart';
import '../shell/model_switch.dart';
import '../shell/retry_stronger.dart';
import '../shell/workflow_run_rpc.dart' show resumeWorkflowRun;
import '../shell/services.dart';
import '../shell/side_pane_tabs.dart';
import '../shell/speech_output_controller.dart';
import '../shell/markdown_context.dart';
import '../shell/mermaid_wiring.dart';
import '../shell/conversation_composer_style.dart';
import '../sidebar/connected_sidebar.dart'
    show
        markSessionUnread,
        openModelTrajectory,
        renameSession,
        sessionFlagOverridesProvider,
        setSessionFlag;
import '../sidebar/task_context_menu.dart'
    show showTaskActionsSheet, showTaskRenameDialog;
import '../sidebar/conversation_find.dart';
import '../sidebar/conversation_find_bar.dart';
import '../sidebar/search_backend.dart' show HubSearchBackend;
import '../sidebar/sidebar.dart' show sanitizeSessionTitle;
import 'active_composer_base.dart';
import '../shell/no_model_banner.dart';
import 'home_screen.dart' show composerLabels;
import 'state_session_controller.dart';
import 'file_rewind.dart';
import 'file_rewind_dialog.dart';
import 'user_edit_row.dart';
import 'user_input_card.dart';
import '../shell/attach.dart';
import '../widgets/suggested_prompts.dart';
import '../shell/client_actions.dart';

/// Session route body: the pane's chrome (header, task list, permission dock)
/// over reev_state data, rows rendered by reev_timeline_rows with the real
/// markdown renderer, composer from reev_composer.
/// The session the side pane's selection side-chat binds to (original: the
/// focused SessionPane registers the opener for its session). Set by the
/// full-screen session route; embedded panes never touch it.
final activeSessionIdProvider = StateProvider<String?>((_) => null);


/// The draft quote a transcript selection becomes.
///
/// The passage and, when it came from a file, its path: that is all the prompt
/// block carries, so nothing about the sender or the row travels with it
/// (packages/shared/src/conversationSelection.ts:24-36 @ REEV archive
/// 2026-12-01 (copy c7735821, 26,141 files)).
ComposerQuote composerQuoteFromSelection(ConversationSelectionReference s) =>
    ComposerQuote(id: s.id, text: s.text, path: s.path);

/// Puts one transcript selection on the draft the composer holds. The screen is
/// the only place that knows both the pane's reference and the composer's key,
/// so the mapping lives here rather than in either package.
void addSelectionQuoteToDraft(
  WidgetRef ref,
  ComposerKey key,
  ConversationSelectionReference selection,
) {
  ref
      .read(composerFlowProvider(key).notifier)
      .addQuote(composerQuoteFromSelection(selection));
}

class SessionScreen extends ConsumerStatefulWidget {
  const SessionScreen({
    super.key,
    required this.sessionId,
    this.embedded = false,
    this.readOnly = false,
  });
  final String sessionId;

  /// Read-only view of someone else's session (subagent side tabs). The
  /// transcript, its Worked group and scrolling stay; the composer is not
  /// rendered at all and the row actions are not offered. Default false, so
  /// every existing caller is unchanged.
  final bool readOnly;

  /// Hosted in a side-pane tab (selection side chat): bare SessionPane, no
  /// shell chrome callbacks.
  final bool embedded;
  @override
  ConsumerState<SessionScreen> createState() => _SessionScreenState();
}

class _SessionScreenState extends ConsumerState<SessionScreen> {
  late final StateSessionController _c;

  /// The status panel's display mode, owned by the screen so a remount of the
  /// pane keeps the mode the reader chose. The panel's own menu writes here.
  final ReevStatusDisplayModeController _statusDisplayMode =
      ReevStatusDisplayModeController();
  ProviderSubscription<rs.ConversationState>? _sub;
  ProviderSubscription<bool>? _reasoningSub;
  StateController<String?>? _activeSession;

  /// Latest cache hit rate off the snapshot (0..1), null when unknown; read by
  /// the usageFn that builds TaskUsage.
  double? _cacheHitRate;
  /// `usage.contextWindow.source`: `provider` or `estimate`, from the same
  /// snapshot as [_cacheHitRate]. Null until the first usage event.
  String? _usageSource;
  final _tools = tc.ToolRendererRegistry();

  /// A tool card's expanded state, kept outside the widget (reference
  /// ToolLayout's module-level map keyed by toolId). The timeline only mounts
  /// a window of rows and a collapsed group removes its children, so a card
  /// that scrolled away or sat in a folded group used to come back collapsed
  /// even though the user had opened it.
  final _toolOpen = tc.OpenStateStore();

  /// The user row currently open in the inline editor, if any. Editing replaces
  /// the bubble in place; there is no dialog.
  String? _editingRowId;

  /// The row whose rewind preview is being fetched. The entry waits on this
  /// instead of opening a second preview.
  String? _rewindBusyRowId;
  MdContext get _md => markdownContextFor(
    Localizations.localeOf(context).languageCode,
    ref.read(tableSaverProvider),
    mermaid: ref.read(mermaidServiceProvider),
  );

  @override
  void initState() {
    super.initState();
    final id = widget.sessionId;
    if (!widget.embedded) {
      _activeSession = ref.read(activeSessionIdProvider.notifier);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _activeSession?.state = id;
      });
    }
    final transport = ref.read(rs.conversationTransportProvider);
    _c = StateSessionController(
      sessionId: id,
      // Engine banners (session.updated) arrive on the hub event stream.
      events: transport is rs.ReevWsConversationTransport
          ? transport.client.events
              .map((e) => (name: e.name, payload: e.payload))
          : null,
      quotaTextFn: (b) => !mounted
          ? null
          : quotaBannerText(context.r, Localizations.localeOf(context), b),
      quotaActionLabelFn: (b) =>
          !mounted ? null : quotaBannerActionLabel(context.r, b),
      // Approval card: engine option labels arrive in English; map them to
      // the chat.permission.* i18n labels like the original PermissionDialog.
      permOptionLabelFn: (kind, name) =>
          !mounted ? null : permissionOptionLabel(context.r, kind, name),
      showReasoningFn: () => ref.read(showReasoningProvider),
      // The clock a reply's time is stamped from. Production is the wall clock;
      // a golden test overrides the provider so the drawn time is a value the
      // test chose.
      now: ref.read(sessionClockProvider),
      // Composer context ring: the snapshot's `usage` is the only source; it
      // used to be read by nobody, so the ring never had a number or a popover.
      usageCacheFn: (rate) => _cacheHitRate = rate,
      usageSourceFn: (source) => _usageSource = source,
      contextBreakdownFn: contextBreakdownFn(ref.read(hostRpcProvider), id),
      usageFn: (used, size) {
        final b = ref.read(activeComposerBaseProvider);
        if (b == null) return;
        ref
            .read(rs.taskRuntimeProvider(rs.TaskKey(b.workspace, id)).notifier)
            .setUsage(rs.TaskUsage(
                used: used,
                size: size,
                cacheHitRate: _cacheHitRate,
                source: _usageSource));
      },
      loadOlderFn: () =>
          ref.read(rs.conversationProvider(id).notifier).loadOlder(),
      reconnectFn: () =>
          ref.read(rs.conversationProvider(id).notifier).retry(),
      // Model-config error banner: its action opens the same picker sheet the
      // composer's model chip uses (client action, so the sheet is built the
      // one way for both).
      // The banner's action opens the composer's model menu (the model pill
      // menu, where the reasoning levels sit), falling back to the picker
      // sheet when no composer is mounted for this session.
      modelPickerFn: () {
        final b = ref.read(activeComposerBaseProvider);
        final open = b == null
            ? null
            : ref
                .read(composerModelMenuProvider(
                    ComposerKey(b.workspace, b.scope, id)))
                .open;
        if (open != null) {
          open();
          return;
        }
        handleClientAction({'type': 'openModelPicker', 'sessionId': id});
      },
      modelActionLabelFn: () => mounted ? context.r.chatToolbarModelLabel : null,
      // A reasoning-level rejection is the model's own limitation: say it in
      // the user's language and offer the model editor, never echo the
      // engine's English detail into the transcript.
      reasoningLevelTextFn: (code) => !mounted
          ? null
          : code == 'reasoning-level-not-supported'
              ? context.r.chatModelReasoningLevelNotSupported
              : context.r.chatModelReasoningLevelMissing,
      // The spending hard stop: localized text; amounts only if the budget
      // was already loaded (budget.get status row), never from the error.
      budgetExceededTextFn: () => !mounted
          ? null
          : budgetExceededText(context.r,
              BudgetExceeded.from(ref.read(budgetProvider).valueOrNull)),
      stopFn: () async {
        final sid = rs.resolveSessionId(
            ref.read(rs.sessionIdAliasesProvider), id);
        debugPrint('[reev.session] stop tapped $id (resolved $sid)');
        try {
          await ref.read(composerPortProvider).stop(sid);
        } catch (e) {
          debugPrint('[reev.session] stop failed $sid: $e');
          ref.read(rs.conversationProvider(sid).notifier)
              .markStoppedLocally();
          if (mounted) {
            ReevToaster.show(context,
                message: hubErrorText(context, e),
                kind: ReevToastKind.warning);
          }
        }
      },
      resolveFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (i, optionId, text) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              await rs.ReevInteractionCommands(
                t,
              ).resolvePermission(id, i, optionId, freeText: text);
            }
          : null,
      resolveContentFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (i, optionId, text, content) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              await rs.ReevInteractionCommands(t).resolvePermission(
                id,
                i,
                optionId,
                freeText: text,
                content: content,
              );
            }
          : null,
      resolveUserInputFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (i, action, {content, optionId, freeText}) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              await rs.ReevInteractionCommands(t).resolveUserInput(
                id,
                i,
                action: action,
                content: content,
                optionId: optionId,
                freeText: freeText,
              );
            }
          : null,
      queueCommandFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (
              type,
              queueItemId,
              baseRevision, {
              newText,
              beforeQueueItemId,
            }) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: type,
                sessionId: id,
                payload: {
                  'queueItemId': queueItemId,
                  if (newText != null) 'newText': newText,
                  // reorderQueueItem accepts null = move to end.
                  'beforeQueueItemId': ?beforeQueueItemId,
                },
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  '$type ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
            }
          : null,
      editUserQueryFn:
          ref.read(rs.conversationTransportProvider) is rs.CommandTransport
          ? (rowId, entityId, newText, baseRevision,
              {required String workspaceMode,
              required List<Map<String, dynamic>> attachments,
              required List<Map<String, dynamic>> conversationQuotes}) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.CommandTransport;
              // A row id the projection cannot give a number for is not a row: sending it would be
              // refused by the host as proto.invalidPayload (target.rowId must be a u64).
              if (int.tryParse(rowId) == null) return null;
              final ack = await t.sendCommand(
                type: 'editUserQuery',
                sessionId: id,
                payload: editUserQueryPayload(
                  rowId: rowId,
                  entityId: entityId,
                  newText: newText,
                  workspaceMode: workspaceMode,
                  attachments: attachments,
                  conversationQuotes: conversationQuotes,
                ),
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  'editUserQuery ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
              // The host answers disposition "blocked" with a preview when the
              // files cannot be safely reset; the caller turns that into the
              // reset-chat-only choice instead of a failed edit.
              final res = ack.result;
              return res is Map<String, dynamic> ? res : null;
            }
          : null,
      // The read-only half of the rewind split: the preview query. Nothing here
      // can apply a rewind, so the entry that shows files before they change
      // cannot become the thing that changes them.
      previewFileRewindFn:
          ref.read(rs.conversationTransportProvider)
                  is rs.ReevWsConversationTransport
              ? (rowId, entityId, baseRevision) async {
                  final t =
                      ref.read(rs.conversationTransportProvider)
                          as rs.ReevWsConversationTransport;
                  final rid = int.tryParse(rowId);
                  if (rid == null) {
                    throw const rs.FileRewindRefused(
                        rs.FileRewindRefusal.unresolved,
                        'row names no turn');
                  }
                  if (baseRevision == null) {
                    // The query is revision-guarded; with no revision yet there is
                    // nothing to guard against, so it is a retry, not a refusal.
                    throw const rs.FileRewindRefused(
                        rs.FileRewindRefusal.other, 'no revision yet');
                  }
                  return t.previewFileRewind(id,
                      rowId: rid,
                      entityId: entityId,
                      baseRevision: baseRevision);
                }
              : null,
      applyFileRewindFn:
          ref.read(rs.conversationTransportProvider) is rs.CommandTransport
              ? (rowId, entityId, baseRevision) async {
                  final t =
                      ref.read(rs.conversationTransportProvider)
                          as rs.CommandTransport;
                  final rid = int.tryParse(rowId);
                  if (rid == null) return false;
                  final ack = await t.sendCommand(
                    type: 'applyFileRewind',
                    sessionId: id,
                    payload: {
                      'target': rowTarget(rid, entityId),
                    },
                    baseRevision: baseRevision,
                    commandId: rs.newCommandId(),
                  );
                  return ack.isAdmitted;
                }
              : null,
      forkAssistantFn:
          ref.read(rs.conversationTransportProvider) is rs.CommandTransport
          ? (rowId, entityId, baseRevision) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.CommandTransport;
              // Same rule as edit and retry: the host takes a numeric row id and refuses a string.
              final rid = int.tryParse(rowId);
              if (rid == null) return null;
              final ack = await t.sendCommand(
                type: 'forkAssistant',
                sessionId: id,
                payload: {
                  'target': rowTarget(rid, entityId),
                },
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted) {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  'forkAssistant ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
              final r = ack.result;
              return r is Map ? r.cast<String, Object?>() : null;
            }
          : null,
      assistantFeedbackFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (rowId, entityId, feedback, baseRevision) async {
              final t = ref.read(rs.conversationTransportProvider)
                  as rs.ReevWsConversationTransport;
              final rid = int.tryParse(rowId);
              if (rid == null) return;
              final ack = await t.sendCommand(
                type: 'setAssistantFeedback',
                sessionId: id,
                payload: {
                  'target': rowTarget(rid, entityId),
                  'feedback': feedback,
                },
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              // A second tap on the same rating is a normal action, not a
              // failure: CommandAckResult.isAdmitted already counts `duplicate`
              // alongside `accepted` (ws_conversation_transport.dart:35).
              if (!ack.isAdmitted) {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  'setAssistantFeedback ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
            }
          : null,
      retryTurnFn:
          ref.read(rs.conversationTransportProvider) is rs.CommandTransport
          ? (rowId, entityId, baseRevision) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.CommandTransport;
              // The host resolves the target by NUMERIC row id
              // (engine_executor resolve_row reads /target/rowId as u64), so a
              // string is refused as proto.invalidPayload before the engine
              // sees the turn. Row ids are the projection's own integers.
              final rid = int.tryParse(rowId);
              if (rid == null) return;
              final ack = await t.sendCommand(
                type: 'retryTurn',
                sessionId: id,
                payload: {
                  'target': rowTarget(rid, entityId),
                },
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  'retryTurn ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
            }
          : null,
      commandErrorFn: (e) {
        if (!mounted) return;
        ReevToaster.show(
          context,
          message: commandErrorText(context, e),
          kind: ReevToastKind.warning,
        );
      },
      setAutoDrainFn:
          ref.read(rs.conversationTransportProvider) is rs.CommandTransport
          ? (autoDrain, baseRevision) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.CommandTransport;
              // A stale revision on a live session is not something the user
              // can act on: the session moved on between the snapshot and the
              // tap. One retry at the revision the hub decided at, then surface.
              final ack = await sendCasOnce(
                baseRevision: baseRevision,
                send: (rev) => t.sendCommand(
                  type: 'setAutoDrain',
                  sessionId: id,
                  payload: {'autoDrain': autoDrain},
                  baseRevision: rev,
                  commandId: rs.newCommandId(),
                ),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  'setAutoDrain ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
            }
          : null,
      hookCommandFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (type, payload) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: type,
                sessionId: id,
                payload: payload,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  '$type ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
            }
          : null,
      cancelWorkFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (workId) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: 'cancelBackgroundWork',
                sessionId: id,
                payload: {'workId': workId},
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                // The host's own sentence when it wrote one, so the digest shows
                // what the host said instead of a status code.
                return ack.message ?? '${ack.reasonCode ?? ack.status}';
              }
              return null;
            }
          : null,
      modeCommandFn:
          ref.read(rs.conversationTransportProvider)
              is rs.ReevWsConversationTransport
          ? (modeId, baseRevision) async {
              final t =
                  ref.read(rs.conversationTransportProvider)
                      as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: 'switchCollaborationMode',
                sessionId: id,
                payload: {'mode': modeId},
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(
                  rs.TransportErrorKind.other,
                  'switchCollaborationMode ${ack.status} ${ack.reasonCode ?? ''}',
                );
              }
            }
          : null,
      hookGateEnabled: ref.read(hookReviewGateProvider),
      // Crash-recovery ledger: ids of commands sent but never confirmed.
      pendingLedger: ref.read(rs.pendingCommandsLedgerProvider),
    );
    _sub = ref.listenManual(rs.conversationProvider(id), (_, n) {
      _c.update(n);
      _syncFollowupMode(n);
    }, fireImmediately: true);
    _reasoningSub = ref.listenManual(showReasoningProvider, (_, _) {
      _c.refreshView();
    });
  }

  /// Original SessionPane followupMode sync effect: when the app setting and
  /// the projected session mode disagree, re-issue CAS setFollowupMode (once
  /// per revision, so a stale ack cannot loop).
  String? _followupSyncKey;
  void _syncFollowupMode(rs.ConversationState n) {
    final snap = n.snapshot;
    if (snap == null) return;
    final q = snap.rest['queue'];
    if (q is! Map) return;
    final projected = q['followupMode'];
    final desired = ref.read(followupModeProvider);
    if (projected == desired) return;
    final rev = snap.revision;
    if (rev == null) return;
    final key = '${widget.sessionId}:$desired:$rev';
    if (_followupSyncKey == key) return;
    _followupSyncKey = key;
    pushFollowupMode(ref, sessionId: widget.sessionId);
  }

  /// The registry the screen publishes its live pane state through, captured
  /// when it registers so dispose does not have to touch `ref`.
  SessionPaneRegistry? _paneRegistry;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // A side pane is a different widget tree, so it cannot reach this screen's
    // controller by walking up the tree. It looks the session up here instead.
    final registry = ref.read(sessionPaneRegistryProvider);
    _paneRegistry = registry;
    registry.register(widget.sessionId, _c.state);
  }

  @override
  void dispose() {
    _paneRegistry?.unregister(widget.sessionId, _c.state);
    _statusDisplayMode.dispose();
    final active = _activeSession;
    final id = widget.sessionId;
    if (!widget.embedded && active != null) {
      // Clearing here throws "modify a provider while building": dispose runs
      // inside the build/layout phase. Defer to post-frame, mirroring the
      // post-frame set in initState; the identity check stays inside the
      // callback so a newer session screen keeps its claim.
      WidgetsBinding.instance.addPostFrameCallback((_) {
        // The provider container can be torn down before this frame runs
        // (test teardown disposes it right after the widget), and touching a
        // disposed StateController throws. Guard on mounted, keep the
        // identity check so a newer session screen keeps its claim.
        if (active.mounted && active.state == id) active.state = null;
      });
    }
    _sub?.close();
    _reasoningSub?.close();
    _c.dispose();
    super.dispose();
  }

  /// GenUiHost over the hub gen-ui channel; null until a WS transport is
  /// connected (tests/fixtures have none, and the pane hides gen-ui cards'
  /// live shell then).
  GenUiHost? _genUiHost() {
    try {
      final rpc = ref.watch(hostRpcProvider);
      if (rpc == null) return null;
      final t = ref.watch(rs.conversationTransportProvider);
      final events = t is rs.ReevWsConversationTransport
          ? t.client.events.map((e) => (name: e.name, payload: e.payload))
          : null;
      return RpcGenUiHost(
        rpc: rpc,
        events: events,
        workspacePath:
            ref.read(activeComposerBaseProvider)?.workspace.path ?? '',
        sessionId: widget.sessionId,
        canSend: () => _c.state.value.capabilities.canSend,
        online: () => _c.state.value.connection == ConnectionStatus.online,
        sendUserMessage: (prompt, source) async {
          final cmds = ref.read(composerCommandsProvider);
          // v4 sendText: top-level `source` next to `text`
          // ({"kind":"genUi","path":...,"title"?}).
          await cmds.sendText(
            commandId: cmds.newId(),
            sessionId: widget.sessionId,
            text: prompt,
            source: source,
          );
        },
      );
    } on UnimplementedError {
      return null;
    }
  }

  /// Opens [id] (an engine childSessionId) in a subagent side tab. Shared by
  /// the subagent row and by tool cards whose result spawned a child session.
  void _openChildSession(String id) {
    if (id.isEmpty) return;
    // Label the tab with the subagent's own title; a raw childSessionId in
    // the strip reads like an error.
    final title = _c.state.value.rows
            .whereType<SubagentRow>()
            .where((r) => r.id == id)
            .map((r) => r.title)
            .firstOrNull ??
        id;
    ref.read(paneTabsProvider.notifier).open(
        PaneTab('subagent.$id', PaneTabKind.subagent, title, sessionId: id));
    ref.read(chromeProvider.notifier).openSidePane();
  }

  /// Opens [path] (what a tool row named) in the workspace pane's code tab.
  /// The pane takes an absolute path, so a relative one is joined to this
  /// session's workspace root; with no root, nothing opens rather than a tab
  /// that can only fail. Shared by every card that names a file.
  void _openFile(String path) {
    final abs = absoluteFilePath(
        path, ref.read(activeComposerBaseProvider)?.workspace.path ?? '');
    if (abs == null) return;
    ref.read(paneTabsProvider.notifier).open(PaneTab.code(abs));
    ref.read(chromeProvider.notifier).openSidePane();
  }

  ConversationFindController? _find;
  final ValueNotifier<String?> _revealRow = ValueNotifier<String?>(null);
  Map<String, List<(int, int)>> _findMarks = const <String, List<(int, int)>>{};
  String? _findActiveRowId;

  /// Opens find on this conversation. Idempotent: the header button can be
  /// tapped again while the bar is already open.
  void _openFind() {
    if (_find != null) return;
    final created = ConversationFindController(
      backend: () {
        final rpc = ref.read(hostRpcProvider);
        return rpc == null ? null : HubSearchBackend(() => rpc);
      },
      sessionId: widget.sessionId,
    )..addListener(_onFindChanged);
    setState(() => _find = created);
  }

  void _closeFind() {
    final c = _find;
    if (c == null) return;
    c.removeListener(_onFindChanged);
    c.dispose();
    _revealRow.value = null;
    setState(() => _find = null);
  }

  void _onFindChanged() {
    if (!mounted) return;
    setState(() {});
    final c = _find;
    final m = c?.activeMatch;
    if (c == null || m == null) {
      _revealRow.value = null;
      return;
    }
    final id = _findMarks.entries
        .where((e) => e.value.any((r) => r.$1 == m.start && r.$2 == m.end))
        .map((e) => e.key)
        .firstOrNull;
    if (id != null) _revealRow.value = id;
  }

  /// Row id -> the text the row renders, for the exact text pairing.
  Map<String, String> _rowTextById() {
    final out = <String, String>{};
    for (final row in _c.state.value.rows) {
      final raw = _c.rawRow(row.id);
      final text = raw?['text'];
      if (text is String && text.isNotEmpty) out[row.id] = text;
    }
    return out;
  }

  /// Recomputes the marks for the current matches. Called once per build, so
  /// the row builder does a map lookup instead of a scan.
  void _recomputeFind() {
    final c = _find;
    if (c == null || c.matches.isEmpty) {
      _findMarks = const <String, List<(int, int)>>{};
      _findActiveRowId = null;
      return;
    }
    _findMarks = pairMatchesToRows(
      matches: c.matches,
      textByRowId: _rowTextById(),
      query: c.query,
    );
    final m = c.activeMatch;
    _findActiveRowId = m == null
        ? null
        : _findMarks.entries
            .where((e) => e.value.any((r) => r.$1 == m.start && r.$2 == m.end))
            .map((e) => e.key)
            .firstOrNull;
  }

  /// The tint behind a matched row: stronger for the match being shown.
  Color? _markTint(String rowId) => findRowTint(
        marks: _findMarks,
        activeRowId: _findActiveRowId,
        rowId: rowId,
        brand: context.colors.brand,
      );

  Widget? _row(BuildContext context, ConversationRow row, Widget def,
      {int? retryStrongerRowId}) {
    final raw = _c.rawRow(row.id);
    if (raw == null) return null;
    // The reply bar's hook details takes the turn's hook rows plus its id; a
    // row with no turn has neither, so the entry does not draw.
    final turnId = raw['turnId'] as String?;
    // Editing replaces the bubble in place (reference ConversationRowView: the
    // bubble is not rendered while editing).
    if ('${row.id}' == _editingRowId) {
      return UserEditRow(
        key: ValueKey('edit.${row.id}'),
        initialText: '${raw['text'] ?? ''}',
        onCancel: () => setState(() => _editingRowId = null),
        onSend: (text) => _submitEdit('${row.id}', text),
        // The reference's fourth entry: "Reset chat + files" beside cancel and
        // send, gated on the turn's own fileChanges and offering the reason in its
        // tooltip (v4/ConversationRowView.tsx:1132, :1255-1280).
        rewind: widget.readOnly ? null : _c.fileRewindAvailability('${row.id}'),
        onRewind: (text) => _rewindThenEdit(context, '${row.id}', text),
        rewindBusy: _rewindBusyRowId == '${row.id}',
      );
    }
    return ReevConversationRowView(
      row: shippedRowMap(raw),
      // Render-level gate too: a reasoning row that survives the
      // controller filter still respects the setting (default off).
      showReasoning: ref.read(showReasoningProvider),
      // The pencil is offered on the newest real user message only: the host
      // refuses any other target (guard.latestQueryEditOnly), so anywhere else
      // it would promise an editor and deliver a refusal toast.
      onEditUserInput: widget.readOnly ||
              _c.editUserQueryFn == null ||
              '${row.id}' != _c.editableUserRowId
          ? null
          : (rowId) => _editUserMessage(context, '$rowId'),
      onForkAssistant: widget.readOnly || _c.forkAssistantFn == null
          ? null
          : (rowId) => _forkAssistant(context, '$rowId'),
      onSpeakAssistant: widget.readOnly
          ? null
          : (rowId, text) => ref
              .read(speakingReplyProvider.notifier)
              .toggle(widget.sessionId, rowId, text),
      speakingRowId: () {
        final s = ref.read(speakingReplyProvider);
        return s?.sessionId == widget.sessionId ? s!.rowId : null;
      }(),
      // The rating lives on the reply row itself: the leaf action bar lights
      // the thumb at once and puts it back when the dispatch does not land
      // (setAssistantFeedback answers false in that case).
      onAssistantFeedback: widget.readOnly
          ? null
          : (rowId, fb) =>
              _c.setAssistantFeedback('$rowId', AssistantFeedback.parse(fb)),
      // Retry with a stronger model, on the answer the host picked as the
      // target (row 78). Same action the pane host has always carried; the
      // live transcript is reev_timeline_rows, which had no slot for it.
      onRetryStrongerAssistant:
          widget.readOnly || ref.read(hostRpcProvider) == null
              ? null
              : (rowId) => _retryStronger(context, '$rowId'),
      retryStrongerRowId: retryStrongerRowId,
      hookInvocations: turnId == null
          ? const <HookInvocationView>[]
          : [
              for (final h in _c.hookInvocationsFor(turnId))
                HookInvocationView(h),
            ],
      hookTurnId: turnId,
      toolRenderer: (ctx, v) {
        // A permission prompt that expired comes back as a failed tool call.
        // The engine stamps a code on the refusals it produced - a prompt
        // nobody answered is "permission.timeout", a refusal the user made is
        // "permission.denied", a stopped turn is "permission.cancelled"
        // (engine.rs DenyReason) - and the bridge copies it onto the row
        // (v4_bridge.rs:694). Read the code, not the sentence: the sentence is
        // English in every locale, and a rewording of it would silently take
        // this line away without failing anything.
        //
        // An engine old enough to send no code keeps the fallback the bridge
        // itself documents, narrowed to the timeout's own words. The code is
        // what separates the three ways a prompt can end, and only the expiry
        // gets the app's own sentence: a refusal the user made is his own
        // decision and a stopped turn is his too, so both keep the engine's
        // words rather than being relabelled as something nobody decided.
        final rawError = raw['error'];
        final errorMessage = rawError is Map ? '${rawError['message'] ?? ''}' : '';
        final errorCode = rawError is Map ? rawError['code'] : null;
        final timedOut = errorCode == 'permission.timeout' ||
            ((errorCode == null || errorCode == 'tool.failed') &&
                errorMessage.trim() == 'Permission denied: no answer');
        var call = tc.ToolCallRow.fromJson(<String, Object?>{
          ...Map<String, Object?>.from(raw),
          if (timedOut)
            'error': <String, Object?>{
              if (rawError is Map && rawError['code'] != null)
                'code': rawError['code'],
              'message': ctx.r.chatPermissionTimeoutNoAnswer,
            },
        });
        final tctx = tc.ToolContext(
          workspacePath:
              ref.read(activeComposerBaseProvider)?.workspace.path ?? '',
          l10n: tc.ToolStrings(Localizations.localeOf(ctx).languageCode),
          // Read-only child panes: no card action may reach into the session.
          readOnly: widget.readOnly,
          // A child-session card opens the engine's childSessionId in a side
          // tab, the same route a subagent row takes (reference
          // SubagentSessionSidePane). Null in read-only panes.
          openChildSession: widget.readOnly ? null : _openChildSession,
          // A card that names a file opens it in the workspace pane, the same
          // pane the git and files surfaces open. Null in read-only panes, so
          // a child tab never offers a jump it cannot honour.
          openFile: widget.readOnly ? null : _openFile,
        );
        // A prompt that expired with nobody answering it says so on the card
        // itself. It used to be a widget below the card, which a closed group
        // never builds, so the one row that most needs reading vanished the
        // moment cards started closed. The words are the card's own closed-row
        // note now (reev_tool_cards spec.noteText), and the group echoes them on
        // its closed summary line.
        if (timedOut) {
          // The note lives on the row, not only on the card: a closed group
          // builds no children, so the group has to be able to see that this
          // row has something to say before it can decide to open itself
          // (reev_tool_cards' ToolGroupCard).
          call = call.withNote(ctx.r.chatPermissionTimeoutNoAnswer);
        }
        var spec = _tools.build(call, tctx);
        if (call.noteText != null) {
          spec = spec.withNote(
            call.noteText!,
            key: const ValueKey('permission-timeout-note'),
          );
        }
        // Plan / exit-plan cards use the original switch-mode card; "View
        // full plan" opens the plan-detail side-pane tab (original
        // PlanDetailSidePane).
        if (tc.familyOf(call.toolName) == tc.ToolFamily.planGuidance) {
          final md = spec.bodyText?.isNotEmpty == true
              ? spec.bodyText!
              : spec.primaryText;
          if (md.isNotEmpty) {
            return tc.PlanCard(
              key: ValueKey('tool.${row.id}'),
              markdown: md,
              l10n: tctx.l10n,
              // The plan body is markdown and the original draws it with the
              // full markdown renderer (<MessageResponse> at
              // ToolCallBlocks/renderers/switch-mode.tsx:116-126), so a table,
              // a fenced block, a link or a numbered list reads as itself here
              // too. Same renderer as the transcript rows below.
              markdownBuilder: (ctx, m, streaming) =>
                  MarkdownView(text: m, streaming: streaming, context: _md),
              // Read-only: the plan card keeps its body and its copy button
              // and loses the action that opens a detail tab.
              onOpenDetail: widget.readOnly ? null : () {
                ref
                    .read(paneTabsProvider.notifier)
                    .open(
                      PaneTab(
                        'plan.${row.id}',
                        PaneTabKind.plan,
                        tctx.l10n.t('plan'),
                        sessionId: widget.sessionId,
                        toolCallId: row.id,
                        initialMarkdown: md,
                      ),
                    );
                ref.read(chromeProvider.notifier).openSidePane();
              },
            );
          }
        }
        // A background shell row opens its output in a side tab, the same
        // shape the plan row above opens its detail tab (the only other
        // row-type action in this builder): the row names the work, the tab is
        // keyed on that work, and the pane reads the live row back out of the
        // session registry. It follows that precedent deliberately rather than
        // adding a second way for one row type to open a tab.
        //
        // Gated on a work id because that is the join key the pane needs: a
        // shell row without one has nothing to look up, and a control that
        // opens a pane which can only say "no output" is a dead control.
        final workId = '${raw['workId'] ?? ''}';
        final showOutputAction = !widget.readOnly &&
            workId.isNotEmpty &&
            tc.familyOf(call.toolName) == tc.ToolFamily.shell;
        final extras = <Widget>[];
        if (showOutputAction) {
          // The label names the command, because "View output for" with
          // nothing after it is what an empty summary field produces. The
          // card's summary text is empty for a shell row; the command is in
          // the input.
          final cmd = call.input is Map ? (call.input as Map)['command'] : null;
          final label = cmd is String && cmd.trim().isNotEmpty
              ? cmd.trim()
              : call.toolName;
          extras.add(Align(
            alignment: AlignmentDirectional.centerStart,
            child: TextButton.icon(
              // Keyed on the tool call, which is what the action is about; the
              // row id is a grouping detail the caller of this action has no
              // way to know.
              key: ValueKey('bash-output.${call.toolCallId}'),
              icon: const Icon(Icons.terminal, size: 16),
              label: Text(ctx.r.bashOutputOpen(label)),
              onPressed: () {
                ref.read(paneTabsProvider.notifier).open(
                      PaneTab(
                        'bash.$workId',
                        PaneTabKind.bashOutput,
                        label,
                        sessionId: widget.sessionId,
                        // The tool call id, not the row id: the plan tab
                        // passes the row id and its pane accepts either, which
                        // is the ambiguity to clean up later rather than to
                        // copy.
                        toolCallId: call.toolCallId,
                        workId: workId,
                      ),
                    );
                ref.read(chromeProvider.notifier).openSidePane();
              },
            ),
          ));
        }
        // An Agent call that launched a live child opens that child in a
        // side tab, the same route the subagent row takes (reference
        // SubagentSessionSidePane). The id comes from the engine's pairing
        // key, applied on the row by the controller, so a call with no live
        // child shows nothing rather than a dead control. Read-only panes
        // keep no action at all.
        final childId = '${raw['childSessionId'] ?? ''}';
        final showChildAction = !widget.readOnly &&
            childId.isNotEmpty &&
            tc.familyOf(call.toolName) == tc.ToolFamily.agent;
        if (showChildAction) {
          extras.add(Align(
            alignment: AlignmentDirectional.centerStart,
            child: TextButton.icon(
              key: ValueKey('agent-open-child.${call.toolCallId}'),
              icon: const Icon(Icons.open_in_new, size: 16),
              // The reference's own label for this action
              // (chat.toolCall.agent.openInSidePane, agent.tsx:289), ported
              // and until now unreferenced.
              label: Text(tctx.l10n.t('chat.toolCall.agent.openInSidePane')),
              onPressed: () => _openChildSession(childId),
            ),
          ));
        }
        if (extras.isEmpty) {
          // The turn's own store when the row sits inside a turn group, so a
          // rebuild of that turn cannot drop the card's expanded state; the
          // screen's store is the fallback for a row outside any turn.
          return tc.ToolCard(
            key: ValueKey('tool.${row.id}'),
            id: row.id,
            spec: spec,
            store: TurnRowScope.maybeOf(ctx)?.open ?? _toolOpen,
            l10n: tctx.l10n,
            onOpenFile: tctx.openFileIfAllowed,
          );
        }
        return Column(
          key: ValueKey('tool.${row.id}'),
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            tc.ToolCard(
                id: row.id,
                spec: spec,
                store: TurnRowScope.maybeOf(ctx)?.open ?? _toolOpen,
                l10n: tctx.l10n,
                onOpenFile: tctx.openFileIfAllowed),
            ...extras,
          ],
        );
      },
      // The reply's own text, with the gen-ui projection applied: a reply that
      // carries a reference draws the card where the reference was, and a
      // pending or invalid one draws its status there. The reference does this
      // inside the component that draws the reply (GenUiMessageResponse.tsx,
      // mounted at v4/ConversationRowView.tsx:1662-1680), which is why this
      // belongs here and not in a row type of its own. Text segments keep the
      // app's markdown; the projection is handed a renderer rather than the
      // builder it is inside, so it cannot recurse.
      assistantTextBuilder: (ctx, md, streaming) {
        final parts = genUiAssistantParts(
          ctx,
          markdown: md,
          streaming: streaming,
          renderText: (text, s) =>
              MarkdownView(text: text, streaming: s, context: _md),
        );
        return parts.length == 1
            ? parts.single
            : Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: parts);
      },
    );
  }

  /// The turn's provider failure sits directly above the input surface, in the
  /// composer's own column and independent of it (reference:
  /// ConversationComposer.tsx:3035-3039 at upstream zai-org/ZCode 4.2.0 (past our copy's end), the `visibleError` block,
  /// whose `shrink-0` div says the banner is independent of the input surface). It is
  /// not a transcript row: the bridge deletes the raw assistant row, so this is
  /// the only surface a failed turn has.
  Widget _composerWithError(BuildContext context, ComposerSlot slot) {
    final composer = _composer(context, slot);
    // The error and its retryability come from the same control.lastError, so
    // the banner rebuilds on either.
    return AnimatedBuilder(
      animation: Listenable.merge([_c.chatError, _c.chatErrorRetryDisabled]),
      builder: (context, _) {
        final err = _c.chatError.value;
        if (err == null) return composer;
        return Column(mainAxisSize: MainAxisSize.min, children: [
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(10, 0, 10, 6),
            child: ChatErrorBanner(
              key: const Key('turn-provider-error'),
              error: err,
              // Dismiss clears the control's error state, not just the widget:
              // otherwise the next snapshot brings it straight back.
              onDismiss: () {
                _c.dismissChatError();
                ref
                    .read(rs.conversationProvider(widget.sessionId).notifier)
                    .clearLastError();
              },
              // The failed turn's retry. The reference puts retry on the
              // message rather than in this banner, but the rows this build
              // draws come from the raw wire rows (ReevConversationRowView),
              // which carry no failed state or retry action - the pane's own
              // row_view has one, and the app does not render it. So until the
              // message-level version is built, the banner is the only surface
              // that can carry it, and it is wired only when the transport can
              // actually send the command: no dead button on a fixture.
              onRetry: _c.retryTurnFn == null ? null : () => _c.retry(),
              // A permanent or explicitly non-retryable failure gets no live
              // Retry: the engine stamped it as one a retry cannot fix, and a
              // button that re-runs the identical failing request is worse than
              // no button at all. The parameter was already here; nothing ever
              // passed it.
              retryDisabled: _c.chatErrorRetryDisabled.value,
            ),
          ),
          composer,
        ]);
      },
    );
  }

  Widget _composer(BuildContext context, ComposerSlot slot) {
    // Read-only: no composer widget at all. A disabled one still says "you
    // could type here if only", which is the dead control we keep rejecting.
    if (widget.readOnly) return const SizedBox.shrink();
    final ask = _c.userInput;
    if (ask != null && ask.kind == rs.InteractionKind.userInput) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
        child: UserInputCard(
          key: ValueKey(ask.interactionId),
          interaction: ask,
          onAnswer: (a) async => _c.resolveUserInputFn?.call(
            ask,
            a.action,
            content: a.content,
            optionId: a.optionId,
            freeText: a.freeText,
          ),
        ),
      );
    }
    final base = ref.watch(activeComposerBaseProvider);
    if (base == null) return const SizedBox.shrink();
    return Column(mainAxisSize: MainAxisSize.min, children: [
      const NoModelBanner(),
      // Flexible so the block can be squeezed into the slot the pane hands
      // down (a ceiling, not a fixed height). Loose: a composer that fits
      // keeps its natural height exactly.
      Flexible(child: _composerBody(context, slot, base)),
    ]);
  }

  Widget _composerBody(BuildContext context, ComposerSlot slot,
      dynamic base) {
    // Reference geometry (packages/ui/src/v4/ConversationComposer.tsx:
    // 2283-2287): the dock sits at the transcript's floor - 8px from the
    // sides and 10px below the input on a phone, 16px and 1rem from @md -
    // plus the safe-area inset in both. The numbers this replaces (7.5 left,
    // 21.7 right, 26.4 below) came from a video of the old app and left the
    // input 26.4 above the edge and 7px off centre; the reference is the
    // authority. The inset is not double-counted: the shell puts the side
    // panel in a SafeArea, not the session route.
    final wide = MediaQuery.sizeOf(context).width >= 768;
    final side = wide ? 16.0 : 8.0;
    final below = (wide ? 16.0 : 10.0) + MediaQuery.paddingOf(context).bottom;
    // One label set for both the composer and the ring popup's loader below: the
    // source names have to come from the same catalog as the rest of the popup,
    // or an Arabic popup lists its sources in English.
    final labels = composerLabels(context.r, hint: ComposerHintKind.followUp);
    return _ComposerFit(
      padding: EdgeInsetsDirectional.fromSTEB(side, 4, side, below),
      child: ReevComposerView(
        cardStyle: conversationComposerCardStyle(context),
        composerKey: ComposerKey(base.workspace, base.scope, widget.sessionId),
        labels: labels,
        // Rows 28/29: the session's card, so the toolbar can draw one the host
        // already holds. Created and loaded once per session by the provider.
        highspeed: ref.watch(highspeedCardControllerProvider(widget.sessionId)),
        onAttach: () => pickComposerAttachment(context, ref,
            ComposerKey(base.workspace, base.scope, widget.sessionId)),
        // A pasted image arrives as bytes, not as a picked file; it becomes an
        // attachment through the same registry (report row 13).
        onContentInserted: (content) => pasteIntoComposer(
            context,
            ref,
            ComposerKey(base.workspace, base.scope, widget.sessionId),
            content),
        onClientAction: (a) {
          // A host-handled slash command's answer belongs in this session's
          // transcript, not in a toast that vanishes. Anything else, including
          // an unknown type, goes where it always went.
          if (a['type'] == 'commandResponse') {
            final text = a['text'];
            if (text is String) _c.addNotice(text);
            return;
          }
          handleClientAction(a);
        },
        onManageModels: () => openModelSetup(context),
        // Row 16: a connection failure in this session's send offers Reconnect,
        // which re-opens the socket on demand (state_session_controller
        // .reconnect, the same action the offline banner uses).
        onReconnect: () => unawaited(_c.reconnect()),
        // The ring's popup gets its breakdown lazily: the loader fires when
        // the popup opens, so an uninspected session never makes the RPC.
        contextBreakdown: () async {
          final b = await contextBreakdownFn(
            ref.read(hostRpcProvider),
            widget.sessionId,
          )();
          if (b == null) return null;
          return [
            for (final r in b.rows)
              ContextBreakdownRowView(
                key: r.key,
                label: labels.contextSourceLabel(r.key),
                tokens: r.tokens,
              ),
          ];
        },
        // Levels saved in the model editor land in the live registry catalog;
        // re-read it when the menu opens so no restart is needed.
        onModelMenuOpened: () =>
            ref.invalidate(registryModelCatalogProvider),
        accessControl: AccessModeDropdown(
          key: const Key('access-mode'),
          current: _shownMode(slot, base),
          twopAvailable: ref.watch(twopAvailableProvider),
          onSelected: (m) => _onModeSelected(context, slot.controller, base, m),
          tooltip: PaneStrings.of(context).t('mode'),
          child: AccessModeTrigger(
            semanticLabel: PaneStrings.of(context).t('mode'),
            shieldColor: conversationShieldColor(context),
          ),
        ),
      ),
    );
  }

  /// The control's mode.
  ///
  /// A session with a revision owns its mode: switchCollaborationMode is the
  /// authority, and a refusal drops the pick back to the confirmed mode. A
  /// session with no revision cannot commit a switch at all (the command CASes
  /// on it), so the pick lives in the composer draft - the thing the next send
  /// freezes - and the control reads it back from there. Showing the session's
  /// mode in that case would show a mode the send will not carry.
  ApprovalMode _shownMode(ComposerSlot slot, dynamic base) {
    final rev =
        ref.watch(rs.conversationProvider(widget.sessionId)).snapshot?.revision;
    if (rev != null) return slot.state.mode;
    return draftModeOr(
        ref.watch(rs.composerDraftProvider(base.scope)), slot.state.mode);
  }

  /// The local choice is optimistic; a rejected command (e.g. a hub that has
  /// not implemented switchCollaborationMode yet) surfaces as a toast, never
  /// an unhandled async error.
  ///
  /// A session with no revision is not sent a command at all: the pick goes
  /// into the composer draft, which is what the next send freezes. The CAS
  /// refusal itself is untouched - a session that has a revision keeps
  /// dropping a refused pick.
  void _onModeSelected(
    BuildContext context,
    SessionPaneController controller,
    dynamic base,
    ApprovalMode m,
  ) {
    if (ref
            .read(rs.conversationProvider(widget.sessionId))
            .snapshot
            ?.revision ==
        null) {
      writeDraftMode(ref, base.scope, m);
      return;
    }
    controller.setMode(m).catchError((Object e) {
      if (context.mounted) {
        ReevToaster.show(
          context,
          message: commandErrorText(context, e),
          kind: ReevToastKind.warning,
        );
      }
    });
  }

  /// User-row edit (editUserQuery). The original opens an inline editor with
  /// attachments/quotes; on the phone shell this is a pre-filled dialog
  /// (icon-approximation flag). CAS rejection surfaces as a toast.
  /// Opens the inline editor on a user row. The editor replaces the bubble;
  /// there is no dialog and no Save - the action is Send, because the host
  /// truncates the conversation here and reruns from this message.
  void _editUserMessage(BuildContext context, String rowId) {
    if (_c.rawRow(rowId) == null) return;
    setState(() => _editingRowId = rowId);
  }

  Future<void> _submitEdit(String rowId, String text,
      {String workspaceMode = 'preserve'}) async {
    final ctx = context;
    try {
      await _c.editUser(rowId, text, workspaceMode: workspaceMode);
      if (mounted) setState(() => _editingRowId = null);
    } catch (e) {
      if (!mounted) return;
      ReevToaster.show(
        ctx,
        message: commandErrorText(ctx, e),
        kind: ReevToastKind.warning,
      );
    }
  }

  /// The composer's rewind entry: read the preview, then decide.
  ///
  /// The reference sends the edit with `workspaceMode: "rewind"` and lets the host
  /// answer "blocked" with a preview (v4/ConversationRowView.tsx:1104-1119). Ours
  /// asks the read-only query first, so the safety is in the arrangement of the two
  /// calls and not in the host remembering not to apply: an all-safe turn sends the
  /// edit with the rewind, and a turn with unsafe files opens the conflict dialog,
  /// where the only send left is the conversation-only one.
  Future<void> _rewindThenEdit(
      BuildContext context, String rowId, String text) async {
    if (_rewindBusyRowId != null) return;
    final r = context.r;
    setState(() => _rewindBusyRowId = rowId);
    rs.FileRewindPreview preview;
    try {
      preview = await _c.previewFileRewind(rowId);
    } on rs.FileRewindRefused catch (e) {
      if (!mounted) return;
      setState(() => _rewindBusyRowId = null);
      ReevToaster.show(
        context,
        message: fileRewindRefusalText(r, e.refusal),
        kind: ReevToastKind.warning,
      );
      return;
    } catch (_) {
      if (!mounted) return;
      setState(() => _rewindBusyRowId = null);
      ReevToaster.show(
        context,
        message: r.chatChangeSummaryRewindDialogError,
        kind: ReevToastKind.warning,
      );
      return;
    }
    if (!mounted) return;
    setState(() => _rewindBusyRowId = null);
    if (preview.canApply) {
      await _submitEdit(rowId, text, workspaceMode: 'rewind');
      return;
    }
    final outcome = await showFileRewindDialog(
      context: context,
      variant: FileRewindDialogVariant.editConflict,
      known: preview,
    );
    if (outcome == FileRewindDialogResult.conversationOnly) {
      await _submitEdit(rowId, text, workspaceMode: 'preserve');
    }
  }

  /// The change-summary card's rewind entry: the read-only preview, then the apply
  /// the user confirms in the dialog.
  Future<void> _previewAndRewind(BuildContext context, String rowId) =>
      showFileRewindDialog(
        context: context,
        variant: FileRewindDialogVariant.fileRewind,
        preview: () => _c.previewFileRewind(rowId),
        apply: () => _c.applyFileRewind(rowId),
      );

  /// "Reev" with no active workspace, else project name, else folder label.
  String _headerTitle() {
    // Old app: the header shows the session's own title; fall back to the
    // workspace/project label while it is still untitled.
    final base0 = ref.watch(activeComposerBaseProvider);
    if (base0 != null) {
      try {
        for (final s
            in ref.watch(rs.sessionsIndexProvider(base0.workspace)).ordered) {
          if ('${s['sessionId']}' == widget.sessionId) {
            final t = sanitizeSessionTitle('${s['title'] ?? ''}').trim();
            if (t.isNotEmpty) return t;
          }
        }
      } on UnimplementedError {
        // Sessions transport not wired (bare harness): use the label below.
      }
    }
    final id = ref.watch(activeWorkspaceIdProvider);
    if (id == null) return 'Reev';
    final ws = ref
        .watch(workspaceEntriesProvider)
        .where((w) => w.workspaceKey == id)
        .firstOrNull;
    if (ws == null) return 'Reev';
    final picked = ref.watch(activeComposerBaseProvider)?.workspace.path;
    if (picked != null && picked.isNotEmpty && picked != ws.workspacePath) {
      final leaf = picked.split('/').where((x) => x.isNotEmpty).lastOrNull;
      if (leaf != null) return leaf;
    }
    for (final p in ref.watch(projectEntriesProvider)) {
      if (p.roots.any((r) => r.rootPath == ws.workspacePath)) return p.name;
    }
    return ws.label;
  }

  @override
  Widget build(BuildContext context) {
    final chrome = ref.read(chromeProvider.notifier);
    ref.watch(speakingReplyProvider);
    _recomputeFind();
    _c.headerTitle = _headerTitle();
    if (!widget.embedded) {
      final real = ref.watch(rs.sessionIdAliasesProvider
          .select((m) => m[widget.sessionId]));
      if (real != null && real != widget.sessionId) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) context.go(Routes.session(real));
        });
      }
    }
    // Pending session model switch (overlay49): show it above the pane with
    // a cancel affordance until model.switchApplied lands.
    final ms = ref.watch(modelSwitchProvider(widget.sessionId));
    final pane = _pane(context, chrome);
    final find = _find;
    final body = find == null
        ? pane
        : Column(children: [
            ConversationFindBar(controller: find, onClose: _closeFind),
            Expanded(child: pane),
          ]);
    if (ms.pending == null) return body;
    return Column(children: [
      ReevBanner(
        kind: ReevBannerKind.info,
        message:
            '${context.r.chatToolbarModelSwitchStageSettingModel} ${ms.pending}',
        action: TextButton(
          onPressed: () => ref
              .read(modelSwitchProvider(widget.sessionId).notifier)
              .cancelPending(),
          child: Text(context.r.screensCancel),
        ),
      ),
      Expanded(child: body),
    ]);
  }

  /// Last completed assistant answer, only while nothing is streaming and the
  /// engine has not said the session is at its top tier.
  ///
  /// Row 78: this used to keep the row only `if (r.timeLabel != null)`, and
  /// nothing in production ever sets AssistantTextRow.timeLabel (only tests
  /// do), so the target was always null and the retry entry never drew on any
  /// reply. The reference offers retry from the reply's own complete-only bar
  /// (ConversationAssistantTextActions `onRetry`,
  /// v4/ConversationRowView.tsx:1726), so the last complete answer is
  /// the target, which is what the loop's streaming guard already gives us.
  String? _retryStrongerRowId(SessionPaneState st) {
    if (widget.embedded || !st.capabilities.canSend) return null;
    String? last;
    for (final r in st.rows) {
      if (r is AssistantTextRow) {
        if (r.streaming) return null;
        last = r.id;
      }
    }
    if (last == null) return null;
    final ok = ref.read(retryStrongerVerifiedRowProvider(widget.sessionId));
    if (ok != last) {
      _probeTier(last);
      return null;
    }
    return last;
  }

  String? _probing;
  void _probeTier(String rowId) {
    if (_probing == rowId) return;
    _probing = rowId;
    nextTierAvailable(ref.read(hostRpcProvider), widget.sessionId).then((v) {
      if (!mounted || _probing != rowId) return;
      if (v) {
        ref.read(retryStrongerVerifiedRowProvider(widget.sessionId).notifier)
            .state = rowId;
      }
    });
  }

  /// forkAssistant: switches to the child session in place when the ack carries result.type == 'forkAssistant'.
  Future<void> _forkAssistant(BuildContext context, String rowId) async {
    try {
      final child = await _c.forkAssistant(rowId);
      if (child != null && mounted) {
        // ignore: use_build_context_synchronously
        context.go(Routes.session(child));
      }
    } catch (e) {
      if (!mounted) return;
      // ignore: use_build_context_synchronously
      ReevToaster.show(context,
          message: commandErrorText(context, e),
          kind: ReevToastKind.warning);
    }
  }

  Future<void> _retryStronger(BuildContext context, String rowId) async {
    final raw = _c.rawRow(rowId);
    final res = await retryStronger(
      ref.read(hostRpcProvider),
      sessionId: widget.sessionId,
      retriedTurnId: raw == null ? null : '${raw['turnId'] ?? ''}',
      markRpc: ref.read(hostRpcArgsProvider),
    );
    if (!mounted) return;
    switch (res.status) {
      case RetryStrongerStatus.accepted:
        break;
      case RetryStrongerStatus.alreadyTopTier:
        ref.read(retryStrongerVerifiedRowProvider(widget.sessionId).notifier)
            .state = null;
      case RetryStrongerStatus.unavailable:
      case RetryStrongerStatus.failed:
        // ignore: use_build_context_synchronously
        ReevToaster.show(context,
            message: hubErrorText(context, 'fault.service.unavailable'),
            kind: ReevToastKind.warning);
    }
  }

  /// Reference ConversationStatusPanel, mounted above the composer dock.
  /// In-flow, never floating: the reference floats it at the pane's top edge,
  /// which in a single-column phone layout would draw over the timeline.
  /// Sections tonight: working/idle, goal, queued count, background works.
  /// File changes are absent: their source is the workspace git state, which
  /// this route does not carry (the reference reads gitWorktreeChangeSummary,
  /// not the conversation snapshot), and a guessed summary is worse than none.
  Widget? _statusPanel(
      BuildContext context, SessionPaneState st, GitWorktreeSummary? git) {
    // A banner does not hide the panel: the rate-limit and paused-queue
    // banners sit above the composer, the panel sits at the top of the pane,
    // so the two no longer compete for the same space (d236).
    // Reference: `if (!model.hasContent) return null`. Without this every idle
    // session would carry a permanent "Idle" card above the composer.
    final hasContent = st.running ||
        st.goalObjective != null ||
        st.queued > 0 ||
        st.tasks.isNotEmpty ||
        st.backgroundWorks.isNotEmpty ||
        git != null;
    if (!hasContent) return null;
    final panel = ReevStatusPanel(
      // Only offer Stop when the transport can actually send the command;
      // the row additionally requires a running, cancellable work.
      onCancelWork: _c.cancelWorkFn == null ? null : _c.cancelBackgroundWork,
      running: st.running,
      goalObjective: st.goalObjective,
      goalIteration: st.goalIteration,
      queued: st.queued,
      workingSince: _workingSince(st),
      // Reference ConversationStatusPanel plan section: the todo list lives at
      // the top of the pane, not only in the header chip.
      // Reference SessionPlansStatusSection: a directory of this session's
      // plans, newest first, each opening the plan detail tab. Read-only panes
      // keep the rows and lose the action.
      sessionPlans: [
        for (final p in st.sessionPlans)
          ReevSessionPlanItem(
            rowId: 0,
            toolCallId: p.toolCallId,
            markdown: p.markdown,
            title: p.title,
          ),
      ],
      onOpenSessionPlan: widget.readOnly
          ? null
          : (item) {
              ref.read(paneTabsProvider.notifier).open(
                    PaneTab(
                      'plan.${item.toolCallId}',
                      PaneTabKind.plan,
                      item.title ?? context.r.chatStatusPanelPlanFallback,
                      sessionId: widget.sessionId,
                      toolCallId: item.toolCallId,
                      initialMarkdown: item.markdown,
                    ),
                  );
              ref.read(chromeProvider.notifier).openSidePane();
            },
      plan: [
        for (final t in st.tasks)
          ReevPlanItem(
            t.id,
            t.title,
            switch (t.status) {
              TaskStatus.done => ReevPlanStatus.completed,
              TaskStatus.inProgress => ReevPlanStatus.inProgress,
              TaskStatus.pending => ReevPlanStatus.pending,
            },
          ),
      ],
      // Read-only Git line, and absent when the repo could not be read:
      // "0 changes" and "could not read the repo" are different claims.
      files: git?.files,
      additions: git?.added,
      deletions: git?.removed,
      // Terminals only: the Workflows section owns the workflow runs, so a
      // run is not counted twice in one card.
      works: [
        for (final w in st.backgroundWorks)
          if (w.kind != 'workflow')
            ReevBackgroundWorkItem(
              workId: w.workId,
              title: w.title,
              kind: w.kind,
              settled: w.settled,
              total: w.total,
              cancellable: w.cancellable,
              startedAt: w.startedAt,
            ),
      ],
      goalStatus: st.goalStatus,
      runningBash: st.runningBash,
      runningSubagent: st.runningSubagent,
      sessionPlanTitle: st.sessionPlanTitle,
      workflowRuns: [
        for (final w in st.workflowRuns)
          ReevWorkflowRunItem(
            w.workId,
            w.title,
            settled: w.settled,
            total: w.total,
            workId: w.cancellable ? w.workId : null,
            cancellable: w.cancellable,
          ),
      ],
      runningAgents: [
        for (final a in st.runningAgents)
          ReevRunningAgentItem(
            a.id,
            a.title,
            startedAt: a.startedAt,
            workId: a.workId,
            cancellable: a.cancellable,
          ),
      ],
      endedAgents: st.endedAgents,
      endedWorkflows: _endedWorkflowCount(st),
    );
    return ReevStatusDisplayModeScope(
      controller: _statusDisplayMode,
      child: panel,
    );
  }

  /// Workflow runs that have finished: the card's ended-run count. The capsule
  /// keeps its entry visible after a run ends, so the count has to come from
  /// the run projection, not from the live works list.
  int _endedWorkflowCount(SessionPaneState st) {
    final runs = _c.lastSnapshot?.workflowRuns?['runs'];
    if (runs is! List) return 0;
    var n = 0;
    for (final r in runs) {
      if (r is! Map) continue;
      final status = '${r['status'] ?? ''}';
      if (status.isNotEmpty && status != 'running' && status != 'pending') n++;
    }
    return n;
  }

  /// Start of the running turn, for the live working duration: the running
  /// work group carries `control.activeWorks[0].startedAt` (o125). Null when
  /// the projection has not said, and then the indicator shows no duration.
  DateTime? _workingSince(SessionPaneState st) {
    for (final r in st.rows) {
      if (r is WorkedForRow && r.running && r.startedAt != null) {
        return r.startedAt;
      }
    }
    return null;
  }

  /// The header's more action (row 125). Same sheet, same commands as the
  /// sidebar row's long-press: rename, pin, archive, mark unread, copy session
  /// id and copy workspace path. Restart is not here because this app has no
  /// restart command - it is registered against the hub, not drawn as a dead
  /// control.
  void _openTaskActions(
      BuildContext context, SessionPaneState st, String wsPath) {
    final flags = ref.read(sessionFlagOverridesProvider)['${widget.sessionId}'] ??
        const <String, bool>{};
    showTaskActionsSheet(
      context: context,
      taskId: widget.sessionId,
      title: st.title,
      pinned: flags['pinned'] ?? false,
      onRename: (newTitle) => renameSession(ref, widget.sessionId, newTitle),
      onPin: (v) =>
          setSessionFlag(ref, widget.sessionId, 'setSessionPinned', 'pinned', v),
      onArchive: () => setSessionFlag(
          ref, widget.sessionId, 'setSessionArchived', 'archived', true),
      onMarkUnread: () => markSessionUnread(ref, widget.sessionId),
      // Row 105's two live entries: the workspace in the Files tab and the
      // provider configuration. The other four reference entries have no
      // implementation in the app yet (see showTaskActionsSheet's note).
      onOpenInFileManager: _showWorkspaceInFiles,
      onGoToConfig: () => context.push(Routes.settingsModels),
      // The reference's row lives in TaskActionMenuContent, the component both
      // doors render (TaskListItemContextMenu.tsx:68), so the header's menu gets
      // it too rather than opening a sheet one row shorter than the sidebar's.
      onModelTrajectory: () => openModelTrajectory(ref, context, widget.sessionId),
      workspacePath: wsPath.isEmpty ? null : wsPath,
    );
  }

  /// The workspace in the app's file manager: the Files tab, whose root is the
  /// workspace. Nothing opens without one - that tab could only show its empty
  /// state.
  void _showWorkspaceInFiles() {
    final ws = ref.read(activeComposerBaseProvider)?.workspace.path;
    if (ws == null || ws.isEmpty) return;
    ref
        .read(paneTabsProvider.notifier)
        .open(const PaneTab('files', PaneTabKind.files, ''));
    ref.read(chromeProvider.notifier).openSidePane();
  }

  Widget _pane(BuildContext context, ChromeNotifier chrome) {
    return ValueListenableBuilder<SessionPaneState>(
      valueListenable: _c.state,
      builder: (context, st, _) {
        final body = _paneBody(context, chrome, st);
        // Esc stops the running turn from anywhere in the pane, not only from
        // the composer's own field: the reference installs a window-level
        // listener authorized by pane ownership (v4/SessionPane.tsx:5612-5631),
        // so a stop stays reachable after focus moves to a row action or the
        // permission dock's field (report row 33). The composer's binding is
        // still the nearer one while the field has focus, so a stop fires once
        // either way.
        final base = ref.read(activeComposerBaseProvider);
        if (base == null) return body;
        return ReevEscapeStopScope(
          composerKey:
              ComposerKey(base.workspace, base.scope, widget.sessionId),
          // An unanswered permission prompt owns Escape: stopping the turn
          // under it is not a stop the user asked for, and the reference's
          // dialog takes the key first (v4/composer/escapeStop.ts:2-23).
          enabled: st.permission == null,
          child: body,
        );
      },
    );
  }

  Widget _paneBody(
      BuildContext context, ChromeNotifier chrome, SessionPaneState st) {
    ref.watch(retryStrongerVerifiedRowProvider(widget.sessionId));
    // Status card Git line. Watched here, in build, and handed to the panel
    // builder: the builder runs during another widget's build, where watch is
    // not allowed.
    final wsPath = ref.read(activeComposerBaseProvider)?.workspace.path ?? '';
    final gitSummary = wsPath.isEmpty
        ? null
        : ref.watch(gitWorktreeSummaryProvider(wsPath)).valueOrNull;
    // Read once per build: the probe inside has a side effect, and both the
    // pane host and the row builder need the same answer.
    final retryTarget = _retryStrongerRowId(st);
    // A selection in the transcript lands in this session's draft. The pane
    // owns no draft, so the screen supplies the seam and the destination.
    final selectionBase = ref.read(activeComposerBaseProvider);
    final selectionActions = selectionBase == null
        ? null
        : TimelineSelectionActions(
            sessionId: widget.sessionId ?? '',
            onAdd: (selection) {
              final key = ComposerKey(
                  selectionBase.workspace, selectionBase.scope, widget.sessionId);
              addSelectionQuoteToDraft(ref, key, selection);
            },
          );
    return SessionPane(
      controller: _c,
      selectionActions: selectionActions,
      // Per-session reading position for the timeline (row 88): the session id
      // is the key, so leaving and reopening this conversation comes back to
      // the row he was reading instead of the newest one.
      memoryKey: widget.sessionId,
      genUiHost: _genUiHost(),
      genUiWorkspacePath:
          ref.read(activeComposerBaseProvider)?.workspace.path ?? '',
      genUiSessionId: widget.sessionId,
      rowBuilder: (ctx, row, def) {
        final view = _row(ctx, row, def,
            retryStrongerRowId: int.tryParse(retryTarget ?? ''));
        if (view == null) return null;
        final tint = _markTint(row.id);
        return tint == null ? view : ColoredBox(color: tint, child: view);
      },
      revealRow: _revealRow,
      // A memory write the engine is holding for a yes or no docks above the composer, in
      // the same slot as the turn-error banner (backend wire.rs memory.proposed). A refused
      // answer keeps the dock and shows the host's own words; silence is the defect this
      // closes.
      composerBuilder: (ctx, slot) => LayoutBuilder(
        builder: (ctx, c) {
          // The dock is a guest in the composer slot, so the slot is budgeted rather than shared
          // by a Column that lets the composer grow: a Column hands its children unbounded height,
          // and the composer only fits landscape-with-keyboard (112pt) because it is laid out
          // against a bound. So the composer keeps its floor and the dock gets what is left, up to
          // its own cap, scrolling inside it. Below one line of leftover there is no room and the
          // dock does not mount at all: the field he types in wins that space, and the proposals
          // stay answerable from Settings, whose sheet spans every session.
          const composerFloor = 140.0;
          const dockCap = 160.0;
          final dock = MemoryProposalDockMount(sessionId: widget.sessionId);
          final composer = _composerWithError(ctx, slot);
          final h = c.maxHeight;
          if (!c.hasBoundedHeight) {
            return Column(
              mainAxisSize: MainAxisSize.min,
              children: [dock, composer],
            );
          }
          final leftover = h - composerFloor;
          final dockSpace = leftover > dockCap ? dockCap : leftover;
          if (dockSpace < 44) return composer;
          return Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              ConstrainedBox(
                constraints: BoxConstraints(maxHeight: dockSpace),
                child: SingleChildScrollView(child: dock),
              ),
              ConstrainedBox(
                constraints: BoxConstraints(maxHeight: h - dockSpace),
                child: composer,
              ),
            ],
          );
        },
      ),
      // An empty session is a draft: the reference draws its suggested
      // prompts inside it (SessionPane.tsx:6641-6655 at upstream zai-org/ZCode 4.2.0, past our copy's end). They live in the
      // timeline's empty state, not in the composer slot - the composer slot
      // lays them out but the pane's overlay stack swallows the tap, and
      // under the card they would lift the composer by their own height on
      // every new session (keyboard_inset_test guards that 26.4pt float).
      emptyStateBuilder: (ctx, st) => const SuggestedPrompts(
        listKey: ValueKey('session.suggestions'),
      ),
      statusPanelBuilder: (ctx, st) => _statusPanel(ctx, st, gitSummary),
      // A command sent but never confirmed is worse than a dead control when
      // the user does not know it exists: say so, let them dismiss. No resend
      // until the payload is persisted (see the morning list). The pane puts
      // this below the header, inside the conversation area.
      topNoticeBuilder: (ctx, st) => st.pendingRecoveryCount == 0
          ? null
          : ReevPendingCommandRecoveryBanner(
              onDismiss: () => _c.dismissPendingRecovery(),
            ),
      embedded: widget.embedded,
      headerStyle: conversationHeaderStyle(context),
      markdownBuilder: (ctx, md, streaming) =>
          MarkdownView(text: md, streaming: streaming, context: _md),
      host: widget.embedded
          ? const SessionPaneHost()
          : SessionPaneHost(
              onToggleSidebar: chrome.toggleSidebar,
              onFind: _openFind,
              // A subagent row's id is the engine's childSessionId; open that
              // child session in a side tab (reference
              // SubagentSessionSidePane -> SessionPane(childSessionId)).
              onOpenSubagent: _openChildSession,
              // The failed turn's row carries its own Retry (the bridge deletes
              // the engine's failed assistant row, so the host rebuilds it);
              // the retry command is the same one the user row's button sends.
              onRetryMessage: (_) => _c.retry(),
              // The rating lands on the assistant row itself; the row reverts
              // when this answers false.
              onAssistantFeedback: _c.setAssistantFeedback,
              onNewTask: () {
                chrome.closeOverlays();
                final base = ref.read(activeComposerBaseProvider);
                if (base != null) {
                  ref.read(rs.composerDraftProvider(base.scope).notifier).update(
                      (d) => rs.ComposerDraft(
                          text: '',
                          projectId: d.projectId,
                          taskGroupId: d.taskGroupId,
                          mode: d.mode,
                          planEnabled: d.planEnabled,
                          modelSelection: d.modelSelection));
                  ref.invalidate(draftSessionProvider);
                  ref.read(homeDraftResetProvider.notifier).state++;
                }
                context.go(Routes.home);
              },
              onToggleSidePane: chrome.toggleSidePane,
              onToggleTerminal: chrome.toggleTerminal,
              onOpenWorkspace: chrome.openSidePane,
              // Row 126: the title names the task and renames it. It must not
              // swap in the workspace pane - the folder button beside it is the
              // workspace entry point (reference WorkspaceHeaderSections.tsx
              // :468-560 keeps the two apart).
              onRenameTask: () => showTaskRenameDialog(
                    context: context,
                    initial: st.title,
                    onConfirm: (newTitle) =>
                        renameSession(ref, widget.sessionId, newTitle),
                  ),
              // Row 125: the header's more action opens the task-action sheet
              // the sidebar's long-press opens, so rename, pin, archive, mark
              // unread and copy session id are reachable from the chat header
              // (reference WorkspaceHeaderSections.tsx:583-600 puts the same
              // actions behind the header ellipsis).
              onTaskActions: () => _openTaskActions(context, st, wsPath),
              onEditUserMessage: _c.editUserQueryFn == null
                  ? null
                  : (rowId) => _editUserMessage(context, rowId),
              // The turn's change-summary card carries the other rewind entry: it
              // previews through the read-only query and applies only on confirm
              // (v4/ConversationFileSummaryPanel.tsx:184-214).
              onRewindFiles: _c.previewFileRewindFn == null
                  ? null
                  : (rowId) => _previewAndRewind(context, rowId),
              // The summary card draws its rewind entry only for a turn whose header
              // claims it; a turn that changed nothing claims nothing.
              canRewindFiles: (rowId) => _c.fileRewindAvailability(rowId) != null,
              onRetryStronger: ref.read(hostRpcProvider) == null
                  ? null
                  : (rowId) => _retryStronger(context, rowId),
              // Resume a stopped run through the workflow channel. The digest draws
              // the control only when the run's own `resumable` flag is true, and the
              // host answers with its own reason (already live, already settled, no
              // journal, changed script) rather than a bare failure.
              onResumeWorkflow: ref.read(hostRpcArgsProvider) == null
                  ? null
                  : (runId) =>
                      resumeWorkflowRun(ref.read(hostRpcArgsProvider)!, runId),
              // Stop a live run. The digest shares this slot with resume and draws the
              // control only when it is given (run_digest.dart:283-288), so leaving it
              // null hid it entirely. It goes through the same v4
              // `cancelBackgroundWork {workId}` the status panel's cancel uses: a
              // workflow run's workId is its runId (state_session_controller.dart:1303).
              onCancelWorkflow:
                  _c.cancelWorkFn == null ? null : _c.cancelBackgroundWork,
              retryStrongerRowId: retryTarget,
            ),
    );
  }
}

/// Lays the composer block out once at its natural height, then decides what
/// it can have of the slot the pane handed down.
///
/// The block sits in a Column, which gives it unbounded height, so it cannot
/// see its slot through ordinary constraints. Two things follow when the
/// keyboard leaves little room (measured on 915x412 with a 300 keyboard: slot
/// 112, natural block 143): the 4 + 26.4 bottom padding is float the box does
/// not need when it is already against the keyboard, and the composer cannot
/// shrink below its one-line height. So: keep the padding when the block fits
/// (portrait stays at 588.6, the regression guard), drop it when it does not,
/// and when even the padding-free height is not enough, lay the composer out at
/// its natural height and let it overlap upward rather than collapse into
/// something that cannot be typed into.
///
/// The fit test reads the natural height from this same pass rather than from a
/// constant, because that height follows the text scale (113 at scale 1.0 here).
class _ComposerFit extends SingleChildRenderObjectWidget {
  const _ComposerFit({required this.padding, super.child});

  final EdgeInsetsGeometry padding;

  @override
  _RenderComposerFit createRenderObject(BuildContext context) =>
      _RenderComposerFit(padding: padding.resolve(Directionality.of(context)));

  @override
  void updateRenderObject(
          BuildContext context, _RenderComposerFit renderObject) =>
      renderObject.padding = padding.resolve(Directionality.of(context));
}

class _RenderComposerFit extends RenderBox
    with RenderObjectWithChildMixin<RenderBox> {
  _RenderComposerFit({required EdgeInsets padding}) : _padding = padding;

  EdgeInsets _padding;
  set padding(EdgeInsets value) {
    if (value == _padding) return;
    _padding = value;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! BoxParentData) child.parentData = BoxParentData();
  }

  @override
  void performLayout() {
    final child = this.child!;
    final maxH = constraints.hasBoundedHeight ? constraints.maxHeight : null;

    // Pass one: what the block wants, at whatever text scale it is drawn at.
    child.layout(BoxConstraints(maxWidth: constraints.maxWidth - _padding.horizontal),
        parentUsesSize: true);
    final natural = child.size.height;
    final fits = maxH == null || natural + _padding.vertical <= maxH;
    final pad = fits ? _padding : _padding.copyWith(bottom: 0);
    final available = maxH == null ? double.infinity : maxH - pad.vertical;

    if (!fits) {
      // Pass two: clamp to the slot, floored at the natural height so the
      // composer never collapses below one line.
      child.layout(
          BoxConstraints(
              maxWidth: constraints.maxWidth - pad.horizontal,
              maxHeight: natural > available ? natural : available),
          parentUsesSize: true);
    }
    final h = child.size.height;
    final overlay = h > available;
    final top = overlay ? maxH! - pad.bottom - h : pad.top;
    (child.parentData as BoxParentData).offset = Offset(pad.left, top);
    size = constraints.constrain(
        Size(constraints.maxWidth, top + h + (overlay ? 0 : pad.bottom)));
  }

  /// Hit testing follows the child, not the box.
  ///
  /// RenderBox's own hitTestChildren answers false, and this box lays the child
  /// out at an offset of its own, so without this the composer is painted and
  /// untappable: the field cannot be focused, and the send circle, attach and
  /// the model pickers are all dead while they look alive. The overlay branch
  /// paints the child above the box too, so the strip of card above the box
  /// stays unreachable; at the squeezes this pane reaches (the card sits 1 to
  /// 31 above its box) that strip is top padding and border, no control.
  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) {
    final child = this.child;
    if (child == null) return false;
    final data = child.parentData as BoxParentData;
    return result.addWithPaintOffset(
        offset: data.offset,
        position: position,
        hitTest: (result, transformed) =>
            child.hitTest(result, position: transformed));
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final child = this.child;
    if (child == null) return;
    context.paintChild(
        child, offset + (child.parentData as BoxParentData).offset);
  }
}

/// The map the shipped row is built from.
///
/// A kind the shipped row knows is passed through untouched. A kind it does not
/// know - a backend that ships a row kind this build predates - is rewritten to
/// `unreadable`, so [ReevUnreadableRow] draws its one neutral line instead of
/// the row vanishing. The reference splits this case in two
/// (ConversationRowView.tsx:258-281 @82a618d4): a kind the protocol knows and a
/// build cannot read gets UnreadableRowView, a kind nothing knows returns null.
/// The controller's default branch cannot tell those apart, so both land here,
/// and this build chooses the line over the gap: a silent skip reads as a lost
/// message, and nothing drawn is a claim that there was no row.
///
/// The rewrite is a copy, so the controller's raw map - which other code keys on
/// for behaviour - is never touched, and the row keeps its place in the list
/// because its rowId is unchanged.
Map<String, dynamic> shippedRowMap(Map<String, dynamic> raw) =>
    ReevConversationRowView.kinds.contains('${raw['kind']}')
        ? raw
        : {...raw, 'kind': 'unreadable'};
