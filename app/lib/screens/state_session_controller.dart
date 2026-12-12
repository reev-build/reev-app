import 'dart:async';
import 'dart:developer' show log;
import '../shell/context_breakdown_hub.dart';
// Re-exported so session_screen.dart gains the popup's helper without a second
// import line in a file that is only cleared for a one-line change.
export '../shell/context_breakdown_hub.dart';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_settings/reev_settings.dart' show BudgetExceeded;
import 'package:reev_state/reev_state.dart' as rs;
import 'package:reev_state/reev_state.dart'
    show FileRewindPreview, FileRewindRefused, FileRewindRefusal, rowTarget;
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show expandBotGroupRows, isBotGroupBatchRow, sessionPlanItems;

import '../shell/access_mode.dart';
import 'file_rewind.dart';
import '../shell/workflow_permission_header.dart';
import '../shell/hub_boot.dart';

String _normOptionName(String s) =>
    s.trim().toLowerCase().replaceAll(RegExp(r'\s+'), ' ');

/// Reference `getPermissionOptionDisplayKind` (permissionRequest.ts).
String _permissionDisplayKind(String kind) {
  final k = kind.trim().toLowerCase();
  final allow = k.contains('allow') || k.contains('approve');
  final reject = k.contains('reject') || k.contains('deny');
  if (allow && k.contains('always')) return 'allowAlways';
  if (allow) return 'allowOnce';
  if (reject && k.contains('always')) return 'rejectAlways';
  if (reject) return 'rejectOnce';
  return 'custom';
}

/// Reference `GENERIC_PERMISSION_OPTION_NAMES`.
const _genericOptionNames = <String, Set<String>>{
  'allowOnce': {'allow', 'allow once', 'approve'},
  'allowAlways': {'always allow', 'allow always', 'approve always'},
  'rejectOnce': {'deny', 'deny once', 'reject', 'reject once'},
  'rejectAlways': {'always deny', 'deny always', 'always reject', 'reject always'},
};

/// Localized label for an engine permission option, a phone port of the
/// original's PermissionDialog label resolution:
/// 1. known engine option NAMES map to i18n (GLOBAL_PERMISSION_OPTION_NAME_LABELS);
/// 2. custom-kind or non-generic names keep the engine's own name verbatim
///    (e.g. switch_mode options, which share the allow_always kind);
/// 3. generic kinds localize (Allow / Always allow / Deny / Always deny).
/// The scope==command allowCommand variant needs the preview scope, which the
/// wire payload does not carry to the phone; skipped on purpose.
String? permissionOptionLabel(ReevL10n r, String kind, String engineName) {
  final name = _normOptionName(engineName);
  final known = switch (name) {
    'full access' => r.chatPermissionFullAccess,
    'always allow in this project' => r.chatPermissionAllowForProject,
    'always allow computer use in this project' =>
      r.chatPermissionCuaAllowForProject,
    'always allow in this session' => r.chatPermissionWorkflowAllowForSession,
    _ => null,
  };
  if (known != null) return known;
  final dk = _permissionDisplayKind(kind);
  if (name.isNotEmpty &&
      (dk == 'custom' || !(_genericOptionNames[dk]!.contains(name)))) {
    return engineName;
  }
  return switch (dk) {
    'allowOnce' => r.chatPermissionApprove,
    'allowAlways' => r.chatPermissionApproveAlways,
    'rejectOnce' => r.chatPermissionDeny,
    'rejectAlways' => r.chatPermissionDenyAlways,
    _ => engineName,
  };
}

/// Adapts a reev_state conversation to the session pane's controller.
///
/// The pane gets a light row skeleton (ids, kinds, text for user and assistant
/// rows, so its grouping and header logic work). The real rendering of every
/// row goes through [rawRow] + reev_timeline_rows in the pane's rowBuilder,
/// and the composer through reev_composer in composerBuilder. So this class
/// only owns state mapping and the few commands the pane itself triggers.
/// The dock renders detail verbatim as a one-line meta row: keep only short
/// single-line text (cap 80, ellipsis when longer); drop multi-line / JSON-ish.
String? dockDetail(Object? raw) {
  if (raw is! String) return null;
  final t = raw.trim();
  if (t.isEmpty || t.contains('\n') || t.contains('\r')) return null;
  if (t.startsWith('{') || t.startsWith('[')) return null;
  return t.length <= 80 ? t : '${t.substring(0, 79)}\u2026';
}

class StateSessionController implements pane.SessionPaneController {
  StateSessionController({
    required this.sessionId,
    required this.loadOlderFn,
    required this.stopFn,
    this.resolveFn,
    this.resolveContentFn,
    this.resolveUserInputFn,
    this.queueCommandFn,
    this.hookCommandFn,
    this.cancelWorkFn,
    this.modeCommandFn,
    this.editUserQueryFn,
    this.previewFileRewindFn,
    this.applyFileRewindFn,
    this.retryTurnFn,
    this.assistantFeedbackFn,
    this.forkAssistantFn,
    this.setAutoDrainFn,
    this.commandErrorFn,
    this.reconnectFn,
    this.modelPickerFn,
    this.modelActionLabelFn,
    this.reasoningLevelTextFn,
    this.budgetExceededTextFn,
    this.quotaTextFn,
    this.quotaActionLabelFn,
    this.quotaActionFn,
    this.permOptionLabelFn,
    this.showReasoningFn,
    this.usageFn,
    this.usageCacheFn,
    this.usageSourceFn,
    this.contextBreakdownFn,
    this.hookGateEnabled = false,
    this.pendingLedger,
    this.events,
    DateTime Function()? now,
  }) : _now = now ?? DateTime.now {
    _evSub = events?.listen(_onHubEvent);
  }

  /// Persisted ids of commands sent but never confirmed. Null in tests.
  final rs.PendingCommandsLedger? pendingLedger;

  /// Receives the session's context usage whenever the snapshot carries it.
  /// The composer's ring reads `TaskRuntime.usage`, and nothing ever called
  /// `setUsage`, so the ring was permanently empty (no arc, no number, no
  /// popover). Null in tests.
  final void Function(int used, int size)? usageFn;

  /// The session's average cache hit rate as a 0..1 ratio, called just before
  /// [usageFn] on every snapshot that carries usage. Null means the provider
  /// reported none: unknown, not 0%. Separate from [usageFn] so its (int, int)
  /// shape stays as it is.
  final void Function(double? hitRate)? usageCacheFn;

  /// `usage.contextWindow.source` from the same snapshot, pushed just before
  /// [usageFn] so the sink never builds a usage object from a stale label.
  /// `provider` means the provider counted the last request; `estimate` means a
  /// compaction rewrote the view and the engine estimated it. Null when the
  /// host sent no label, which the composer reads as an estimate.
  final void Function(String? source)? usageSourceFn;

  /// Opens the context breakdown popup: the hub call, resolved when the config
  /// was built (never a WidgetRef, which throws once the widget is gone). Null
  /// on a host with no hub, which the popup shows as one "unavailable" line.
  final Future<ContextBreakdown?> Function()? contextBreakdownFn;

  /// Hub event stream (WS client events). Engine banners arrive here as
  /// `session.updated` (payload.kind context_cleared | history_context).
  final Stream<({String name, Object? payload})>? events;

  StreamSubscription<({String name, Object? payload})>? _evSub;

  /// Engine payload banners by id (spec: payload.detail.banner
  /// {id, level, code, text:{ar,en}, params, dismissible}).
  final Map<String, pane.SessionBanner> _engineBanners = {};

  /// The retry the running turn is waiting on, as the control object carries it
  /// (`control.apiRetry`). The bridge sets it from model.retry before the sleep
  /// and clears it on the next attempt's first content, so this only ever
  /// mirrors what the engine says: replaced on every control patch, never
  /// cleared locally, or the notice would outlive or predecease the wait.
  pane.ApiRetryInfo? _apiRetry;

  /// One banner id for the engine's model-config failure, so the two events
  /// it sends for the same failure (session.updated kind model_error, then
  /// turn.failed) collapse into one banner instead of stacking twice.
  static const _modelConfigBannerId = 'model_config';

  /// The model the banner was raised for. When the session's saved model
  /// changes, the banner's whole point is gone: the user picked another one.
  String? _modelConfigBannerModel;

  /// The engine's own instruction for a model-config failure
  /// (engine.rs:1257, wire.rs:612-625). The safe discriminator is this
  /// prefix: detail.kind "config" is shared with other config errors, and a
  /// turn.failed message carries it behind "model error (config): ".
  static String? _chooseModelMessage(String raw) {
    const prefix = 'Choose a model:';
    var m = raw.trim();
    const wrapped = 'model error (config): ';
    final i = m.indexOf(wrapped);
    if (i >= 0) m = m.substring(i + wrapped.length).trim();
    return m.startsWith(prefix) ? m : null;
  }

  /// Codes for the reasoning-level rejections. The engine names them in the
  /// message it sends (`model error (reasoning-level-missing: ...)` on
  /// turn.failed, `reasoning-level-missing: ...` on session.updated kind
  /// model_error). They are structured tokens, not prose: the banner is
  /// localized here instead of echoing the engine's English detail (device,
  /// f4f0693: a raw `reasoning-level-missing: ... allowed: disabled, enabled`
  /// reached the transcript).
  static const _levelCodes = <String>[
    'reasoning-level-missing',
    'reasoning-level-not-supported',
  ];

  /// The engine puts the code in `detail.kind`, never in the message
  /// (engine.rs:1486 -> wire.rs:623-625). Matching the message was the reason
  /// the banner never fired on a real payload: only the fixtures carried the
  /// code there. turn.failed is rebuilt without a kind, so the message stays
  /// as a fallback for that path.
  static String? _levelCode(String? kind, String raw) {
    final k = (kind ?? '').trim();
    if (_levelCodes.contains(k)) return k;
    for (final c in _levelCodes) {
      if (raw.contains(c)) return c;
    }
    return null;
  }

  /// "providerId/modelId" of the session's saved model, or null when the
  /// snapshot carries no settings yet.
  String? _currentModelRef() {
    final rest = _lastConv?.snapshot?.rest;
    if (rest == null) return null;
    final settings = rest['settings'];
    if (settings is! Map) return null;
    final model = settings['model'];
    if (model is! Map) return null;
    final cur = model['current'];
    if (cur is! Map) return null;
    final refRaw = cur['ref'];
    final ref = refRaw is Map ? refRaw : cur;
    final pid = '${ref['providerId'] ?? ''}';
    final mid = '${ref['modelId'] ?? ''}';
    if (pid.isEmpty && mid.isEmpty) return null;
    return '$pid/$mid';
  }

  /// Drops the model-config banner once the saved model is a different one.
  /// The first snapshot after the banner (settings not loaded when it
  /// arrived) only records the baseline; it never clears the banner it just
  /// could not compare against.
  void _clearModelConfigOnModelChange() {
    if (!_engineBanners.containsKey(_modelConfigBannerId) &&
        !_engineBanners.containsKey(_reasoningLevelBannerId)) {
      return;
    }
    final now = _currentModelRef();
    if (now == null) return;
    final was = _modelConfigBannerModel;
    if (was == null) {
      _modelConfigBannerModel = now;
      return;
    }
    if (now == was) return;
    _engineBanners.remove(_modelConfigBannerId);
    _engineBanners.remove(_reasoningLevelBannerId);
    _modelConfigBannerModel = null;
  }

  void _setModelConfigBanner(String message) {
    _modelConfigBannerModel = _currentModelRef();
    _engineBanners[_modelConfigBannerId] = pane.SessionBanner(
      _modelConfigBannerId,
      message,
      isError: true,
      dismissible: true,
      iconDismiss: true,
      modelConfig: true,
      modelActionLabel: modelActionLabelFn?.call(),
    );
    _refresh();
  }

  /// A reasoning-level rejection gets its own banner id: it is fixed by
  /// changing the level (or the model), and its copy is ours, not the
  /// engine's English detail.
  static const _reasoningLevelBannerId = 'model_reasoning_level';

  void _setReasoningLevelBanner(String code) {
    final text = reasoningLevelTextFn?.call(code);
    if (text == null || text.isEmpty) return;
    _modelConfigBannerModel = _currentModelRef();
    _engineBanners[_reasoningLevelBannerId] = pane.SessionBanner(
      _reasoningLevelBannerId,
      text,
      isError: true,
      dismissible: true,
      iconDismiss: true,
      // Same affordance as the model-config banner: the action opens the
      // model editor, where the level and the model are both set.
      modelConfig: true,
      modelActionLabel: modelActionLabelFn?.call(),
    );
    _refresh();
  }

  /// The spending hard stop. Before this, neither event below handled it:
  /// turn.failed only matched model-config / reasoning-level text and
  /// session.updated model_error did the same, so a budget stop fell through
  /// as a raw error. Own banner id: the fix is Settings > Usage, not a model.
  static const _budgetBannerId = 'budget_exceeded';

  void _setBudgetBanner() {
    final text = budgetExceededTextFn?.call();
    if (text == null || text.isEmpty) return;
    _engineBanners[_budgetBannerId] = pane.SessionBanner(
      _budgetBannerId,
      text,
      isError: true,
      dismissible: true,
      iconDismiss: true,
    );
    _refresh();
  }

  /// The turn's provider failure, for the app's ChatErrorBanner.
  ///
  /// A failed provider call is a banner above the transcript, never transcript
  /// text (reference: ConversationComposer.tsx wraps ChatErrorBanner from
  /// `snapshot.control.lastError` with phase "error", SessionPane.tsx). The
  /// banner is fed the engine's structured kind: its one-line summary comes
  /// from the pane's business table and the provider's own body stays behind
  /// Details/Copy.
  final ValueNotifier<pane.PaneUiError?> chatError =
      ValueNotifier(null);

  /// Whether the banner may offer Retry, from the same `control.lastError`:
  /// `retryable` and `permanent` as the engine stamped them on turn.error
  /// (engine.rs errorKind/errorRetryable/errorPermanent, forwarded by
  /// v4_bridge.rs), read by the controller because PaneUiError has no room for
  /// them and the pane package is another lane's.
  ///
  /// Absence is not a claim that retrying is useless - an older hub, or a path
  /// that does not stamp the flags - so only an explicit `retryable: false` or
  /// a `permanent: true` disables the affordance. With neither flag it stays
  /// live, exactly as it behaved before this field existed.
  final ValueNotifier<bool> chatErrorRetryDisabled = ValueNotifier(false);

  /// Engine `ModelError` kind -> the pane banner's business code. Kinds are
  /// the engine's own (`crates/reev-agent-models/src/types.rs`, `code()`); the
  /// table is `chat_error.dart` `providerBusinessErrorMessageKeys`. A kind
  /// with no line here keeps the engine's message.
  static const _providerErrorCodes = <String, String>{
    'bad_request': '3001', // invalid request parameters
    'auth': '1006', // sign in again
    'rate_limited': '429', // too many requests
    'unavailable': '2007', // upstream service unavailable
  };

  /// Signature of the failure on screen, and of the one the user dismissed:
  /// the same failure does not come back on the next snapshot, a new one does.
  String? _chatErrorSig;
  String? _dismissedChatError;

  /// The user row of the turn whose failure is the session's current one.
  ///
  /// The retry lives on the message, not in the banner: the reference hands
  /// `onRetry` to the assistant message's actions (ConversationRowView.tsx:1722-1725
  /// from SessionPane.tsx:5989) and its ChatErrorBanner has the same dead
  /// `onRetry` prop it never fills. Our bridge deletes the failed assistant
  /// row, so the row that survives the turn is the user's own query, and
  /// marking it failed is what makes row_view's existing `retry-send-<id>`
  /// button live. It targets the user message, which is what the host's
  /// retryTurn resolves (engine_executor resolve_row -> ops.rs user_index:
  /// "a user message, or an assistant message whose turn started at the
  /// previous user message").
  String? _failedUserRowId;

  /// The failed turn's id and the line the user should see for it. The bridge
  /// deletes the failed assistant row, so the host rebuilds it from these: the
  /// reference keeps that row and puts Retry in its own action row, and a user
  /// row flagged "Failed" with nothing above it reads as if the answer was
  /// eaten rather than refused.
  String? _failedTurnId;
  String? _failedTurnText;

  /// Mark the failed turn's user row, or clear the mark when the session has
  /// no live failure. Runs after the raw rows are in place, because the mark
  /// is resolved against them.
  void _markFailedTurnRow(Object? control) {
    _failedUserRowId = null;
    _failedTurnId = null;
    _failedTurnText = null;
    if (control is! Map || '${control['phase'] ?? ''}' != 'error') return;
    final last = control['lastError'];
    if (last is! Map) return;
    // A cancelled turn is the user's own stop, not a failure.
    if ('${last['kind'] ?? ''}' == 'cancelled') return;
    final turnId = '${last['turnId'] ?? ''}';
    _failedUserRowId =
        turnId.isEmpty ? _userRowId() : _userRowId(turnId: turnId);
    // The row the user sees. Same message/detail fallback the error banner
    // uses, so the row and the banner never tell two different stories.
    final message = '${last['message'] ?? ''}'.trim();
    final detail = '${last['detail'] ?? ''}'.trim();
    final text = message.isNotEmpty ? message : detail;
    if (text.isEmpty) return;
    _failedTurnId = turnId.isEmpty ? null : turnId;
    _failedTurnText = text;
  }

  /// The newest realUser row, or the newest one belonging to [turnId].
  String? _userRowId({String? turnId}) =>
      newestRealUserRowId(_raw, turnId: turnId);

  /// The only user row the edit affordance may appear on.
  ///
  /// The host truncates the conversation at the edited message and reruns from
  /// there, and it refuses any target that is not the latest real user query
  /// (guard.latestQueryEditOnly). Offering the pencil on an older row would
  /// therefore produce a refusal toast instead of an editor.
  ///
  /// A row that came out of a Feishu/Lark batch is never editable: the host
  /// replaces the whole batch, so editing one message in it would rewrite
  /// messages the user did not touch.
  String? get editableUserRowId => editableUserRowIdIn(_raw);

  /// `control.lastError` is the bridge's field for a turn that ended in error.
  /// The failures this app already claims with their own banner (model config,
  /// reasoning level, spending stop) keep that banner; everything else becomes
  /// the turn's error banner.
  /// The retry line's input, converted once from the wire's own vocabulary.
  /// Everything that makes a notice undrawable is null here (see
  /// ApiRetryInfo.fromControl), so the renderer only ever sees a line it can
  /// print.
  void _mapApiRetry(Object? control) =>
      _apiRetry = pane.ApiRetryInfo.fromControl(control);

  void _mapProviderError(Object? control) {
    if (control is! Map) return;
    final last = control['lastError'];
    // lastError is a fact about the session, not a field of an error-phase control. The reference
    // derives the composer's error from control.lastError alone (SessionPane.tsx: the only thing that
    // suppresses it is a dismissal keyed by the error itself) and never consults phase. Gating on
    // phase here did two wrong things: it hid a failure raised mid-turn, where the phase is
    // "running" while the turn is still alive, and it cleared the banner on the next routine patch -
    // a retry notice, the first content of the next attempt - because those republish a running
    // phase. Clearing is the bridge's job: it drops lastError when a turn starts or ends cleanly, so
    // the app follows the projection instead of second-guessing it.
    if (last is! Map) {
      if (chatError.value != null) chatError.value = null;
      chatErrorRetryDisabled.value = false;
      return;
    }
    final kind = '${last['kind'] ?? ''}';
    // The user stopped the turn themselves: not a failure to report.
    if (kind == 'cancelled') return;
    final rawMessage = '${last['message'] ?? ''}'.trim();
    final rawDetail = '${last['detail'] ?? ''}'.trim();
    // The bridge may send the body only in detail: the one line then falls back
    // to it (a mapped kind gets its business line anyway).
    final detail = rawDetail.isNotEmpty ? rawDetail : rawMessage;
    final message = rawMessage.isNotEmpty ? rawMessage : detail;
    if (message.isEmpty) return;
    if (_chooseModelMessage(message) != null ||
        _levelCode(kind, message) != null ||
        BudgetExceeded.tryParse(message) != null) {
      return;
    }
    final traceId = '${last['turnId'] ?? ''}';
    final sig = '$kind|$message';
    _chatErrorSig = sig;
    // The engine's own verdict on whether a retry could help. Only an explicit
    // false, or a permanent error, suppresses the affordance; a payload without
    // the flags keeps it live.
    // The engine's verdict, plus the turn's own state: a failure raised between attempts explains a
    // turn that is still alive, and a live retry there would start a second turn over the running
    // one. The phase is the only thing that tells the two apart, so it disables the affordance
    // without touching the reason the banner shows.
    chatErrorRetryDisabled.value = last['retryable'] == false ||
        last['permanent'] == true ||
        '${control['phase'] ?? ''}' != 'error';
    if (sig == _dismissedChatError) return;
    chatError.value = pane.PaneUiError(
      code: _providerErrorCodes[kind],
      message: message,
      detail: detail,
      traceId: traceId.isEmpty ? null : traceId,
    );
  }

  void dismissChatError() {
    _dismissedChatError = _chatErrorSig;
    chatError.value = null;
  }

  void _onHubEvent(({String name, Object? payload}) e) {
    if (e.name == 'turn.failed') {
      // The same failure's second event: a turn error whose message carries
      // the model-config instruction. Anything else on turn.failed is left
      // alone (the conversation's own error state owns those).
      final p = e.payload;
      if (p is! Map) return;
      final err = p['error'];
      if (err is! Map) return;
      final raw = '${err['message'] ?? ''}';
      if (BudgetExceeded.tryParse(raw) != null) {
        _setBudgetBanner();
        return;
      }
      final lvl = _levelCode(null, raw);
      if (lvl != null) {
        _setReasoningLevelBanner(lvl);
        return;
      }
      final m = _chooseModelMessage(raw);
      if (m != null) {
        _setModelConfigBanner(m);
        return;
      }
      return;
    }
    if (e.name != 'session.updated') return;
    final p = e.payload;
    if (p is! Map) return;
    // The banner itself is the signal, not the kind: context_cleared and
    // history_context are the two the reference shipped with, but the engine
    // also reports a model-config error this way, and a kind whitelist here
    // dropped it before anyone read detail.banner.
    final detail = p['detail'];
    if (detail is! Map) return;
    if (p['kind'] == 'model_error') {
      final raw = '${detail['message'] ?? ''}';
      // detail.kind == "budget_exceeded" is the structured form of the same
      // stop; the message phrase is the same text turn.failed carries.
      if (detail['kind'] == 'budget_exceeded' ||
          BudgetExceeded.tryParse(raw) != null) {
        _setBudgetBanner();
        return;
      }
      // detail.kind carries the engine's code (reasoning-level-missing and
      // friends); p['kind'] is the envelope ('model_error').
      final lvl = _levelCode('${detail['kind'] ?? ''}', raw);
      if (lvl != null) {
        _setReasoningLevelBanner(lvl);
        return;
      }
      final m = _chooseModelMessage(raw);
      if (m != null) {
        _setModelConfigBanner(m);
        return;
      }
      return;
    }
    final banner = detail['banner'];
    if (banner is! Map) return;
    final id = banner['id'];
    if (id is! String || id.isEmpty) return;
    final text = banner['text'];
    final t = text is Map ? text : const {};
    // Spec: message = text.ar (engine ships Arabic-first copy).
    var message = '${t['ar'] ?? t['en'] ?? ''}';
    final params = banner['params'];
    if (params is Map) {
      for (final en in params.entries) {
        message = message.replaceAll('{${en.key}}', '${en.value}');
      }
    }
    if (message.isEmpty) return;
    final code = '${banner['code'] ?? ''}';
    _engineBanners[id] = pane.SessionBanner(
      id,
      message,
      isError: banner['level'] == 'error',
      dismissible: banner['dismissible'] != false,
      iconDismiss: true,
      // Structured code only (the reference's rule): a model-config error is
      // the user's cue to pick another model, so the banner gets that action.
      // No readable-text matching - a wrapped error could contain the words.
      modelConfig: code.toLowerCase().contains('model'),
      modelActionLabel: code.toLowerCase().contains('model')
          ? modelActionLabelFn?.call()
          : null,
    );
    _refresh();
  }

  /// Rebuilds pane state from the last conversation state, or a light copy
  /// when no conversation state has arrived yet.
  void _refresh() {
    final conv = _lastConv;
    if (conv != null) {
      update(conv);
      return;
    }
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: s.title,
        apiRetry: s.apiRetry,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: s.mode,
        banners: _engineBanners.values.toList(),
        connecting: s.connecting,
        subscriptionError: s.subscriptionError,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission,
        hookAdmission: s.hookAdmission,
        question: s.question,
        running: s.running,
        goalObjective: s.goalObjective,
        goalIteration: s.goalIteration,
        queued: s.queued,
        backgroundWorks: s.backgroundWorks);
  }
  final DateTime Function() _now;
  final String sessionId;
  final Future<void> Function() loadOlderFn;
  final Future<void> Function() stopFn;

  /// Sends a queue command (deleteQueueItem / sendQueuedNow / editQueueItem /
  /// reorderQueueItem) with the current snapshot revision as CAS base. Null
  /// when the transport is not the WS one.
  final Future<void> Function(String type, String queueItemId, int? baseRevision,
      {String? newText, String? beforeQueueItemId})? queueCommandFn;

  /// Sends a workspace-hook command (requestWorkspaceHookReview). No CAS
  /// baseRevision (not in commandsRequiringBaseRevision). Null when the
  /// transport is not the WS one.
  final Future<void> Function(String type, Map<String, dynamic> payload)?
      hookCommandFn;

  /// Sends switchCollaborationMode (CAS: baseRevision). Payload {mode: id}.
  final Future<void> Function(String modeId, int? baseRevision)?
      modeCommandFn;

  /// v4 `cancelBackgroundWork {workId}`. Null when the transport is not WS.
  /// Returns the host's sentence when it refused, null when it accepted.
  final Future<String?> Function(String workId)? cancelWorkFn;

  /// Not on [pane.SessionPaneController]: the status panel gets this as its
  /// onCancelWork callback directly (session_screen.dart), so there is nothing
  /// to override and the annotation that used to sit here was stale.
  Future<String?> cancelBackgroundWork(String workId) async {
    final f = cancelWorkFn;
    if (f == null) return null;
    try {
      return await f(workId);
    } catch (e) {
      // The server's ack is the truth, so a refused cancel changes nothing on
      // screen - which is exactly why it has to be said out loud. debugPrint
      // compiles out in release, so the record is the log below (which does not)
      // and the sentence the row shows.
      final sentence = e is rs.TransportError ? e.message : '$e';
      log('cancelBackgroundWork $workId refused: $sentence', name: 'reev.session');
      return sentence;
    }
  }

  /// Sends editUserQuery (CAS: baseRevision). Null when not the WS transport.
  /// Returns the ack's result so the caller can read the host's disposition.
  final Future<Map<String, dynamic>?> Function(
    String rowId,
    String entityId,
    String newText,
    int? baseRevision, {
    required String workspaceMode,
    required List<Map<String, dynamic>> attachments,
    required List<Map<String, dynamic>> conversationQuotes,
  })? editUserQueryFn;

  /// Reads the rewind preview for a row's turn (`v4/conversation/fileRewindPreview`).
  /// Null when not the WS transport. Returns the engine's answer, whose `preview`
  /// member [FileRewindPreview.fromAnswer] reads.
  ///
  /// This is the read-only half. Nothing here can apply a rewind: the host reaches
  /// the rewinder's `preview`, and the restore loop is only in `rewind`
  /// (reev-hub/src/rewind.rs:150-181).
  final Future<Map<String, dynamic>> Function(String rowId, String entityId,
      int? baseRevision)? previewFileRewindFn;

  /// Applies the rewind the preview described (`applyFileRewind`, row-targeted
  /// CAS). Called only after the user confirms in the dialog.
  final Future<bool> Function(String rowId, String entityId, int? baseRevision)?
      applyFileRewindFn;

  /// Sends retryTurn (CAS: baseRevision). Payload {target: {rowId, entityId}}.
  /// Protocol capability only: the original product UI renders no retry row
  /// action, so nothing calls this yet. Null when not the WS transport.
  final Future<void> Function(String rowId, String entityId, int? baseRevision)?
      retryTurnFn;

  /// Sends setAssistantFeedback (CAS: baseRevision; row-targeting). Payload
  /// {target: {rowId, entityId}, feedback: 'like' | 'dislike' | null}. Null
  /// when not the WS transport, which leaves the pair unrendered.
  final Future<void> Function(
      String rowId, String entityId, String? feedback, int? baseRevision)?
  assistantFeedbackFn;

  /// Sends forkAssistant (CAS: baseRevision). Payload {target: {rowId,
  /// entityId}}; returns the ack result map (the original navigates to the
  /// child session when result.type == 'forkAssistant'). Null when not the
  /// WS transport.
  final Future<Map<String, Object?>?> Function(
      String rowId, String entityId, int? baseRevision)? forkAssistantFn;

  /// Sends setAutoDrain (CAS: baseRevision). Payload {autoDrain}.
  final Future<void> Function(bool autoDrain, int? baseRevision)?
      setAutoDrainFn;

  /// A command the user started failed and nothing else will say so. The
  /// screen turns this into the same warning toast every other recovery
  /// action uses; a controller has no context of its own.
  final void Function(Object error)? commandErrorFn;

  /// Quota banner (original ConversationQuotaBanner). The hub publishes an
  /// optional snapshot key `quotaBanner` {kind, dismissKey?, dismissible?,
  /// modelName?, mcpServerName?, remainingTokens?, remainingPercent?,
  /// message?}; the host resolves l10n text (chatQuota* keys) and the action
  /// label. No quota data is on the wire today, so the banner stays hidden.
  final String? Function(Map<String, dynamic> banner)? quotaTextFn;
  final String? Function(Map<String, dynamic> banner)? quotaActionLabelFn;
  final void Function(Map<String, dynamic> banner)? quotaActionFn;

  /// Resolves a localized label for an engine permission option (kind +
  /// engine name); null falls back to the engine's raw label.
  final String? Function(String kind, String engineName)? permOptionLabelFn;

  /// Settings > General > "Show reasoning" (reference
  /// isConversationReasoningRowVisible): when false, only each turn's FIRST
  /// loose reasoning row renders. Reasoning inside a WorkedForRow is already
  /// collapsed and unaffected.
  final bool Function()? showReasoningFn;
  final Set<String> _quotaDismissed = {};
  Map<String, dynamic>? _quotaRaw;

  pane.QuotaBannerInfo? _quotaInfo(Object? raw) {
    if (raw is! Map || quotaTextFn == null) {
      _quotaRaw = null;
      return null;
    }
    final m = Map<String, dynamic>.from(raw);
    final key = '${m['dismissKey'] ?? m['kind'] ?? ''}';
    if (key.isEmpty || _quotaDismissed.contains(key)) {
      _quotaRaw = null;
      return null;
    }
    final text = quotaTextFn!(m);
    if (text == null || text.isEmpty) {
      _quotaRaw = null;
      return null;
    }
    _quotaRaw = m;
    return pane.QuotaBannerInfo(
      message: text,
      dismissKey: key,
      actionLabel: quotaActionLabelFn?.call(m),
      dismissible: m['dismissible'] != false,
    );
  }

  @override
  void dismissQuotaBanner() {
    final m = _quotaRaw;
    if (m == null) return;
    _quotaDismissed.add('${m['dismissKey'] ?? m['kind'] ?? ''}');
    _quotaRaw = null;
    final last = _lastConv;
    if (last != null) update(last);
  }

  @override
  void quotaBannerAction() {
    final m = _quotaRaw;
    if (m != null) quotaActionFn?.call(m);
  }

  /// User ruling 7:34: no hook review gate by default; the v35 banner stays
  /// dormant unless the host enables it.
  final bool hookGateEnabled;
  pane.ApprovalMode _mode = pane.ApprovalMode.normal;
  /// A pick whose command is still in flight, and the projection revision it
  /// was sent against. The pick wins over the snapshot until the snapshot either
  /// reports it or moves past that revision, so a snapshot already on its way
  /// cannot flip the control back to the old mode mid-switch and a refused
  /// command does not leave the control stuck on a mode the engine never took.
  pane.ApprovalMode? _pendingMode;
  int? _pendingBaseRevision;
  int? _revision;

  /// Original semantics: dismiss is renderer-local, keyed
  /// `sessionId:bundleDigest`, never persisted. A new digest re-shows it.
  final Set<String> _dismissedHookBundles = {};
  pane.SessionHookAdmission? _hookAdmission;

  /// The engine's mode from the session snapshot (`settings.mode.current`, next
  /// to `settings.model.current`), or null when the snapshot carries none yet.
  pane.ApprovalMode? _confirmedMode(rs.ConversationSnapshot? snap) {
    final settings = snap?.rest['settings'];
    if (settings is! Map) return null;
    final mode = settings['mode'];
    if (mode is! Map) return null;
    final cur = mode['current'];
    if (cur is! String) return null;
    return approvalModeFromId(cur);
  }

  pane.SessionHookAdmission? _mapHookAdmission(rs.ConversationSnapshot? snap) {
    if (!hookGateEnabled) return null;
    final a = snap?.rest['workspaceHookAdmission'];
    if (a is! Map) return null;
    final count = a['pendingCount'];
    final digest = a['bundleDigest'];
    if (count is! int || count <= 0 || digest is! String) return null;
    if (_dismissedHookBundles.contains('$sessionId:$digest')) return null;
    final wi = a['workspaceIdentity'];
    return pane.SessionHookAdmission(
        pendingCount: count,
        bundleDigest: digest,
        workspaceIdentity: wi is String ? wi : null);
  }

  /// Ledger entries for this session with no proof either way: sent, never
  /// confirmed, and absent from the snapshot. Entries the snapshot proves are
  /// settled here, using the same comparison the optimistic-command reconcile
  /// uses (rs.commandConfirmation) rather than a second one.
  int _reconcilePendingRecovery(rs.ConversationSnapshot? snap) {
    final ledger = pendingLedger;
    if (ledger == null) return 0;
    final entries = ledger.forSession(sessionId);
    if (entries.isEmpty) return 0;
    if (snap != null) {
      final (:acked, :inputIds) = rs.commandConfirmation(snap);
      final unknown = <Map<String, dynamic>>[];
      for (final e in entries) {
        final id = '${e['commandId']}';
        if (acked.contains(id) || inputIds.contains(id)) {
          ledger.settle(id);
        } else {
          unknown.add(e);
        }
      }
      _pendingRecovery = unknown.length;
      return _pendingRecovery;
    }
    _pendingRecovery = entries.length;
    return _pendingRecovery;
  }

  int _pendingRecovery = 0;

  /// The user has seen the banner: forget these ids rather than nag forever.
  Future<void> dismissPendingRecovery() async {
    final ledger = pendingLedger;
    if (ledger != null) {
      for (final e in ledger.forSession(sessionId)) {
        ledger.settle('${e['commandId']}');
      }
    }
    _pendingRecovery = 0;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: s.title,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: s.mode,
        banners: s.banners,
        connecting: s.connecting,
        subscriptionError: s.subscriptionError,
        hookAdmission: s.hookAdmission,
        pendingRecoveryCount: 0);
  }

  @override
  Future<void> reviewWorkspaceHooks() async {
    final a = _hookAdmission;
    final f = hookCommandFn;
    if (a == null || f == null) return;
    await f('requestWorkspaceHookReview', {
      'sessionId': sessionId,
      'bundleDigest': a.bundleDigest,
      if (a.workspaceIdentity != null) 'workspaceIdentity': a.workspaceIdentity,
    });
  }

  @override
  Future<void> dismissWorkspaceHooks() async {
    final a = _hookAdmission;
    if (a == null) return;
    _dismissedHookBundles.add('$sessionId:${a.bundleDigest}');
    _hookAdmission = null;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: s.title,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: s.mode,
        banners: s.banners,
        connecting: s.connecting,
        subscriptionError: s.subscriptionError,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission,
        running: s.running,
        goalObjective: s.goalObjective,
        goalIteration: s.goalIteration,
        queued: s.queued,
        backgroundWorks: s.backgroundWorks);
  }

  /// Resolves a permission through ReevInteractionCommands. Null when the
  /// transport is not the WS one (tests, fixtures).
  final Future<void> Function(rs.PendingInteraction i, String optionId, String? freeText)? resolveFn;

  /// Same answer, plus the workflow confirmation's adjusted settings
  /// ({subagent_model, max_concurrency}) as `content`. Null = the workflow
  /// settings block is not shown (hide-by-default when unwired).
  final Future<void> Function(rs.PendingInteraction i, String optionId,
      String? freeText, Map<String, dynamic> content)? resolveContentFn;

  /// Workflow confirmation draft per prompt id: only set while the user's
  /// settings differ from the request (null content = nothing changed).
  final Map<String, Map<String, dynamic>> _wfContent = {};

  /// Prompt ids whose picked subagent model is unavailable: allowOnce and
  /// allowAlways stay disabled until another pick (deny/custom never gated).
  final Set<String> _wfBlocked = {};

  void _onWorkflowSettings(String id, pane.WorkflowAskSettingsContent? c) {
    final json = c?.toJson();
    if (json == null || json.isEmpty) {
      _wfContent.remove(id);
    } else {
      _wfContent[id] = Map<String, dynamic>.from(json);
    }
  }

  void _onWorkflowBlocked(String id, bool blocked) {
    final changed = blocked ? _wfBlocked.add(id) : _wfBlocked.remove(id);
    if (!changed) return;
    // The block reports from its own build/update; republish after the frame.
    scheduleMicrotask(() {
      final c = _lastConv;
      if (c != null) update(c);
    });
  }
  /// Resolves a userInput through ReevInteractionCommands.resolveUserInput.
  final Future<void> Function(rs.PendingInteraction i, String action,
      {Map<String, dynamic>? content, String? optionId, String? freeText})? resolveUserInputFn;
  final Map<String, rs.PendingInteraction> _interactions = {};

  /// First pending userInput interaction (AskUserQuestion / elicitation).
  /// Replaces the composer; never stored in a draft.
  rs.PendingInteraction? userInput;

  String _headerTitle = 'Reev';
  String get headerTitle => _headerTitle;
  set headerTitle(String v) {
    if (v == _headerTitle) return;
    _headerTitle = v;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: v,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: s.mode,
        banners: s.banners,
        connecting: s.connecting,
        subscriptionError: s.subscriptionError,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission,
        hookAdmission: s.hookAdmission,
        question: s.question,
        running: s.running,
        goalObjective: s.goalObjective,
        goalIteration: s.goalIteration,
        queued: s.queued,
        backgroundWorks: s.backgroundWorks);
  }
  final _state = ValueNotifier<pane.SessionPaneState>(
      const pane.SessionPaneState(connecting: true));
  final Map<String, rs.Row> _raw = {};

  /// When this client first saw each reply row. The wire carries no row
  /// timestamps (the same reason `_turnStartMs` exists), so a reply's time is
  /// the moment it arrived here; keeping it per row id means a later update
  /// cannot move a reply's time, and a row that scrolls out and back keeps the
  /// time it first had.
  final Map<String, int> _rowFirstSeenMs = {};
  List<String> _queueOrder = const [];

  @override
  ValueListenable<pane.SessionPaneState> get state => _state;

  /// The original wire row behind a pane row id.
  rs.Row? rawRow(String id) => _raw[id];

  /// The turn's hook invocations in wire order: the reply bar's hook details
  /// takes exactly rows + turnId, the way the reference hands it
  /// (ConversationRowView.tsx:1547). Empty for a turn that ran no hooks.
  List<rs.Row> hookInvocationsFor(String turnId) => [
        for (final r in _raw.values)
          if (r['kind'] == 'hookInvocation' && r['turnId'] == turnId) r,
      ]..sort((a, b) =>
          ((a['rowId'] as num?) ?? 0).compareTo((b['rowId'] as num?) ?? 0));

  /// The last conversation snapshot, for host-side reads the pane state does
  /// not carry (the status card's ended-run count).
  rs.ConversationSnapshot? get lastSnapshot => _lastConv?.snapshot;

  /// Called on every conversation state change.
  rs.ConversationState? _lastConv;

  void update(rs.ConversationState st) {
    _lastConv = st;
    _clearModelConfigOnModelChange();
    final snap = st.snapshot;
    _revision = snap?.revision ?? _revision;
    // The control shows the engine's own mode, not the last local pick: a
    // session reopened in 2P, yolo or guarded used to render "Ask before
    // changes" while the engine was in another mode.
    final confirmed = _confirmedMode(snap);
    if (_pendingMode != null) {
      final rev = snap?.revision;
      final settled = confirmed == _pendingMode ||
          (rev != null && _pendingBaseRevision != null && rev > _pendingBaseRevision!);
      if (settled) {
        _pendingMode = null;
        _pendingBaseRevision = null;
      }
    }
    _mode = _pendingMode ?? confirmed ?? _mode;
    _hookAdmission = _mapHookAdmission(snap);
    // Engine `<system-reminder>` blocks are stripped here, once, before the
    // rows are grouped and before they are kept as the raw wire rows the host
    // row view renders from. Sanitizing only inside the pane left the host
    // painting the block (device: a restored conversation showed it as a user
    // bubble after a force-stop), and a row that was only a block has to go
    // entirely rather than become an empty bubble.
    final rows = _cleanReminderRows(
            snap?.rows.window ?? const <rs.Row>[])
        .toList();
    // The engine's own pairing key, applied once, before grouping: an Agent
    // tool call that launched a live child is annotated with that child's
    // childSessionId, so the host can offer the action that opens it. The key
    // is `parentToolCallId` on the subagent projection (reference
    // rows.ts:266, conversationAssistantWorkItems.ts:203/229/233) - the tool
    // call that spawned the child - never the title and never spawn order.
    _attachChildSessions(rows, snap);
    final control = snap?.rest['control'];
    _mapProviderError(control);
    _mapApiRetry(control);
    final rawCanStop = control is Map && control['canStop'] == true;
    final workStartMs = _firstActiveWorkStart(control);
    // No local staleness judgement. Before the server acks there is nothing to judge (the pane shows
    // connecting); after the ack, `control.phase` is the only input. The rule this replaces compared a
    // turn's start against APP start and therefore called every turn that outlived the app stale, which
    // is the case the foreground service exists for.
    final acked = conversationAcked(snap);
    final phase = control is Map ? '${control['phase'] ?? ''}' : '';
    // Guides are not queued input: the engine admitted them to steer the
    // running turn, and the reference pulls them out of the queue projection
    // for exactly that reason (pendingGuideProjection.ts:19). They are
    // excluded from the order, the cards, the count and the paused banner, so
    // a message waiting to steer never looks like a message waiting its turn.
    final queueItems = snap?.queueItems ?? const <Map<String, dynamic>>[];
    _queueOrder = [
      for (final q in queueItems)
        if (!_isPendingGuide(q)) '${q['queueItemId']}'
    ];
    // Reference ConversationAssistantTextActions: a turn is one reply, so
    // only the turn's TAIL assistant segment shows the action bar and its
    // copy carries the turn's merged text. Grouped turns keep only the
    // tail top-level anyway; multi-segment tool-less turns need the
    // hideActions/copyText annotations (wire maps are copied, never
    // mutated).
    final annotated = stampReplyTimes(
        _annotateTurnTails(rows), _rowFirstSeenMs, _now().millisecondsSinceEpoch);
    // A Feishu/Lark batch is one turn carrying several group messages; it
    // expands to one row per message so a reader can point at a single one.
    // A row with no bot-group source comes through untouched.
    final expanded = expandBotGroupRows(annotated);
    final canStop = acked && rawCanStop;
    // Rows of a turn that is over must not keep saying they are live; the
    // settled copy feeds both the pane groups and the raw store the host row
    // view renders from, so the two never disagree about a card's state.
    final settled = _settleFinishedTurnRows(expanded, live: canStop);
    // Reference chatLoadingVisibility.ts: a prompt or work already on screen
    // is the progress feedback, so the turn's "Working" line is suppressed
    // while one is pending. Computed once from the settled rows, then handed
    // to both places that build a live group.
    final loadingBlocked = _loadingBlockedBy(snap, settled);
    _raw
      ..clear()
      ..addEntries(settled.map((r) => MapEntry('${r['rowId']}', r)));
    _markFailedTurnRow(control);
    _pushUsage(snap);
    _activeWorkStartMs = workStartMs;
    // The status panel's Plans section: settled plan tool calls, newest first,
    // each opening the plan tab. The capsule's title is the newest one's.
    final plans = sessionPlanItems(settled);
    _state.value = pane.SessionPaneState(
      title: _headerTitle,
      apiRetry: _apiRetry,
      connecting: !acked && st.status != rs.ConversationStatus.error,
      hasOlder: snap != null && snap.rows.totalCount > rows.length,
      capabilities: pane.SessionCapabilities(
        runtimeReady: st.status != rs.ConversationStatus.closed,
        canStop: canStop,
      ),
      mode: _mode,
      // The session's plan (snapshot `plan.items`). Nothing mapped it before,
      // so both the header chip and the status panel's Progress section were
      // permanently empty: the engine was sending the todo list and the app
      // dropped it. Wire order is the authority (reference
      // buildPlanModel keeps `plan.items` as-is).
      tasks: _planTasks(snap),
      rows: _applyReasoningVisibility(_lastTimelineRows = _withNotices([
        ..._withFailedAssistantRow(
            _withChangeSummaries(
                _withWorkflowDigests(
                    _groupedRows(settled, live: canStop, loadingBlocked: loadingBlocked),
                    settled,
                    snap),
                settled)),
        // Live child sessions from the v4 subagent projection. The row id IS
        // the engine's childSessionId, so the tap opens the session the
        // engine mounted (never a host-side run id).
        for (final a in _subagentRows(snap)) a,
        // Queued (not yet sent) user messages render as cards after the
        // timeline rows, like the original bottom-dock queue panel.
        for (final q in queueItems)
          if (!_isPendingGuide(q))
            pane.QueuedInputRow('queue:${q['queueItemId']}',
                text: '${q['text'] ?? ''}'),
      ])),
      // An approval prompt is shown exactly when the server says one is pending. It is never suppressed
      // locally: a prompt that vanishes while the run still waits on it is how a turn hangs for hours.
      permission: permissionPrompt(snap?.pendingInteractions ?? const []),
      question: questionPrompt(),
      hookAdmission: _hookAdmission,
      pendingRecoveryCount: _reconcilePendingRecovery(snap),
      // A failed subscription replaces the conversation (reference
      // SessionSubscriptionErrorPanel). Only a real error text shows it; the
      // connection bar owns the transient case.
      subscriptionError:
          st.status == rs.ConversationStatus.error && st.lastError != null
              ? st.lastError
              : null,
      // Original queue panel: paused banner only while items wait.
      queuePaused: (snap?.rest['queue'] is Map &&
              (snap!.rest['queue'] as Map)['autoDrain'] == false) &&
          queueItems.any((q) => !_isPendingGuide(q)),
      // Engine payload banners (session.updated), merged on every rebuild.
      banners: _engineBanners.values.toList(),
      quotaBanner: _quotaInfo(snap?.rest['quotaBanner']),
      running: acked && phase == 'running',
      goalObjective: _goalObjective(snap),
      goalIteration: _goalIteration(snap),
      queued: queueItems.where((q) => !_isPendingGuide(q)).length,
      backgroundWorks: _backgroundWorkItems(snap),
      goalStatus: _goalStatus(snap),
      runningBash: _runningBashCount(snap),
      runningSubagent: _runningSubagentCount(snap),
      // The saved-plan line is named from the plan's own title, which the
      // projection carries (plans.first.title, the next field below). Up to
      // v3.18.2 the reference read the session's plan tool-call rows
      // (conversationStatusPanelModel.ts:205, `ExitPlanMode`) and took a title
      // from their markdown; at 82a618d4 that model is gone and the panel
      // builds its plan from `PlanState` (`buildPlanModel`,
      // v4/conversationStatusPanelModel.ts:162). What has not changed is the
      // rule: a plan with no title shows no name rather than a guessed one, so
      // the line is null when there is no plan at all.
      sessionPlans: [
        for (final p in plans)
          pane.SessionPlanItem(
            toolCallId: p.toolCallId,
            markdown: p.markdown,
            title: p.title,
          ),
      ],
      sessionPlanTitle: plans.isEmpty ? null : plans.first.title,
      workflowRuns: [
        for (final w in _backgroundWorkItems(snap))
          if (w.kind == 'workflow') w,
      ],
      runningAgents: [
        for (final a in _subagentRows(snap))
          if (!a.ended) a,
      ],
      endedAgents: _endedSubagentCount(snap),
    );
  }

  /// childSessionId per Agent tool call, from the engine's pairing key.
  /// A row with no live child carries nothing, so a settled, reloaded or
  /// plain-path row (whose launch carries no tool-call id at all) offers no
  /// action instead of a control that opens an empty pane.
  static void _attachChildSessions(
      List<rs.Row> rows, rs.ConversationSnapshot? snap) {
    if (snap == null) return;
    final byCall = <String, String>{};
    for (final a in snap.runningSubagents) {
      final child = '${a['childSessionId'] ?? ''}';
      final parent = '${a['parentToolCallId'] ?? ''}';
      if (child.isEmpty || parent.isEmpty) continue;
      byCall[parent] = child;
    }
    if (byCall.isEmpty) return;
    for (var i = 0; i < rows.length; i++) {
      final r = rows[i];
      if (r['kind'] != 'toolCall') continue;
      final child = byCall['${r['toolCallId'] ?? ''}'];
      if (child == null) continue;
      // Copied, never mutated: these maps are the snapshot's own.
      rows[i] = {...r, 'childSessionId': child};
    }
  }

  /// Titles seen while a child was running, so its row keeps the same label
  /// after it ends (the projection only carries titles for live children).
  final Map<String, String> _childTitles = {};

  /// Child sessions as timeline rows, one per childSessionId: the ones that
  /// have ended first (oldest to newest), then the live ones, so the strip
  /// reads in time order and a finished child stays reachable (reference: the
  /// agent summary row persists after the run).
  List<pane.SubagentRow> _subagentRows(rs.ConversationSnapshot? snap) {
    if (snap == null) return const [];
    final out = <pane.SubagentRow>[];
    final live = <pane.SubagentRow>[];
    final running = <String>{};
    for (final a in snap.runningSubagents) {
      final id = '${a['childSessionId'] ?? ''}';
      if (id.isEmpty || !running.add(id)) continue;
      final title = '${a['title'] ?? a['subagentType'] ?? ''}';
      final label = title.isEmpty ? id : title;
      _childTitles[id] = label;
      live.add(pane.SubagentRow(
        id,
        title: label,
        startedAt: _startedAt(a),
        // Ours: the background work id a child is cancelled by is read from
        // our own projection, both spellings it might use; absent means no
        // Stop. The reference at 82a618d4 has no `subagent.controlWorkId` in
        // ConversationStatusPanel.tsx, so there is nothing to cite for it.
        workId: _workIdOf(a),
        cancellable: a['cancellable'] != false,
      ));
    }
    // Ended children: ids the engine has mounted that are not running now.
    // Capped so a long session cannot bury the conversation in stale rows.
    final ended = snap.subagentChildSessionIds
        .where((id) => !running.contains(id))
        .toList();
    // The newest six, kept in the order the engine mounted them (oldest
    // first): the strip reads in time order like the timeline above it, with
    // the live children, the newest, last. Newest at the bottom is Ahmed's
    // standing display rule; it beats the old comment above that listed the
    // live ones first and the ended ones newest-first, so the order ran
    // backwards.
    final endedRecent =
        ended.length > 6 ? ended.sublist(ended.length - 6) : ended;
    // A title is read only for a running child or one of the newest six ended
    // ones. The ended list is in mount order and only grows at its end, so a
    // child that has fallen out of the newest six never re-enters it. Its title
    // is dead weight and is dropped here, so the map is bounded by the live
    // children plus six, not by every child the session ever spawned.
    final needed = {...running, ...endedRecent};
    if (_childTitles.length > needed.length) {
      _childTitles.removeWhere((id, _) => !needed.contains(id));
    }
    for (final id in endedRecent) {
      // A child whose title was never observed would render as an engine id,
      // which no user should ever see. Suppressed until the projection carries
      // titles for ended children (BE ask filed with Main, delta 185); when it
      // lands this branch is dead code and the row returns with its real title.
      final title = _childTitles[id];
      if (title == null) continue;
      out.add(pane.SubagentRow(id, title: title, ended: true));
    }
    return [...out, ...live];
  }

  /// `startedAt` on a running child, when the projection carries one. Accepts
  /// epoch milliseconds or an ISO-8601 string; anything else is null, so the
  /// card shows no elapsed time rather than a wrong one.
  static DateTime? _startedAt(Map<String, dynamic> a) {
    final v = a['startedAt'] ?? a['started_at'];
    if (v is int) {
      return DateTime.fromMillisecondsSinceEpoch(v, isUtc: true).toLocal();
    }
    if (v is String && v.isNotEmpty) return DateTime.tryParse(v)?.toLocal();
    return null;
  }

  static String? _workIdOf(Map<String, dynamic> a) {
    for (final k in const ['controlWorkId', 'workId']) {
      final v = a[k];
      if (v is String && v.isNotEmpty) return v;
    }
    return null;
  }

  /// `snapshot.goal.status` (v4 GoalState). Absent hides the status word; the
  /// capsule reads a null status as an open goal, like the reference.
  static String? _goalStatus(rs.ConversationSnapshot? snap) {
    final g = snap?.rest['goal'];
    if (g is! Map) return null;
    final st = g['status'];
    return st is String && st.trim().isNotEmpty ? st.trim() : null;
  }

  /// Running terminal works. The capsule's fallback count needs the same
  /// truth the Terminals section shows, so both read one builder.
  static int _runningBashCount(rs.ConversationSnapshot? snap) =>
      _backgroundWorkItems(snap).where((w) => w.kind != 'workflow').length;

  /// Live child sessions, de-duplicated by childSessionId (the projection can
  /// repeat one across pushes).
  static int _runningSubagentCount(rs.ConversationSnapshot? snap) {
    if (snap == null) return 0;
    final ids = <String>{};
    for (final a in snap.runningSubagents) {
      final id = '${a['childSessionId'] ?? ''}';
      if (id.isNotEmpty) ids.add(id);
    }
    return ids.length;
  }

  /// Children the engine has mounted that are not running now.
  static int _endedSubagentCount(rs.ConversationSnapshot? snap) {
    if (snap == null) return 0;
    final running = <String>{
      for (final a in snap.runningSubagents)
        if ('${a['childSessionId'] ?? ''}'.isNotEmpty) '${a['childSessionId']}',
    };
    return snap.subagentChildSessionIds.where((id) => !running.contains(id)).length;
  }

  /// `snapshot.goal.objective` (v4 GoalState). Empty/absent hides the line.
  static String? _goalObjective(rs.ConversationSnapshot? snap) {
    final g = snap?.rest['goal'];
    if (g is! Map) return null;
    final o = g['objective'];
    if (o is! String || o.trim().isEmpty) return null;
    return o.trim();
  }

  static int? _goalIteration(rs.ConversationSnapshot? snap) {
    final g = snap?.rest['goal'];
    if (g is! Map) return null;
    final i = g['iteration'];
    return i is int ? i : null;
  }

  /// Running background works for the status panel, joined to
  /// `workflowRuns.runs` by workId ≡ runId (v4 protocol: the workflow work's
  /// workId *is* the run's runId). Rows follow the projection's order and keep
  /// its active statuses (pending counts as active: the run started, the first
  /// node has not dispatched). A running work with no run row (a CLI old
  /// enough not to send `workflowRuns`) still shows, appended after the joined
  /// rows; a work that is neither joined nor running is not shown at all.
  /// No open target, but not read-only: the panel draws Stop on a cancellable
  /// work and sends `cancelBackgroundWork {workId}` (cancelBackgroundWork
  /// below).
  static List<pane.BackgroundWorkItem> _backgroundWorkItems(
      rs.ConversationSnapshot? snap) {
    if (snap == null) return const [];
    final worksById = <String, Map<String, dynamic>>{
      for (final w in snap.backgroundWorks)
        if (w['workId'] != null) '${w['workId']}': w
    };
    final out = <pane.BackgroundWorkItem>[];
    final joined = <String>{};
    final runs = snap.workflowRuns?['runs'];
    if (runs is List) {
      for (final r in runs) {
        if (r is! Map) continue;
        final status = '${r['status'] ?? ''}';
        if (status != 'running' && status != 'pending') continue;
        final runId = '${r['runId'] ?? ''}';
        if (runId.isEmpty) continue;
        final w = worksById[runId];
        if (w != null) joined.add(runId);
        // An absent title stays absent: the row decides what to draw for an
        // unnamed work (the reference's `title == workId` test, surfaces.dart
        // _rowUnnamed). Filling the id in here would erase the only signal the
        // widget has, and the reader would see a run id where a name goes.
        final title = _workTitle(w) ?? _workTitle(r) ?? '';
          out.add(pane.BackgroundWorkItem(runId, title,
            kind: w?['kind'] is String ? w!['kind'] as String : 'workflow',
            settled: r['nodesSettled'] is int ? r['nodesSettled'] as int : null,
            total: r['nodesTotal'] is int ? r['nodesTotal'] as int : null,
            // Cancellable only while the WORK is running and the wire did not
            // say otherwise. A pending or completed run is not cancellable.
            cancellable: w != null &&
                '${w['status'] ?? ''}' == 'running' &&
                w['cancellable'] != false,
            startedAt: _workStartedAt(w)));
      }
    }
    for (final w in snap.backgroundWorks) {
      final id = '${w['workId'] ?? ''}';
      if (id.isEmpty || joined.contains(id)) continue;
      if ('${w['status'] ?? ''}' != 'running') continue;
      out.add(pane.BackgroundWorkItem(id, _workTitle(w) ?? '',
          kind: w['kind'] is String ? w['kind'] as String : null,
          cancellable: w['cancellable'] != false,
          startedAt: _workStartedAt(w)));
    }
    return out;
  }

  /// The wire's `startedAt` (epoch ms) for a background work, or null when it
  /// carries none. Used as is: a work without one shows no elapsed time.
  static DateTime? _workStartedAt(Map? m) {
    final v = m?['startedAt'];
    return v is num ? DateTime.fromMillisecondsSinceEpoch(v.toInt()) : null;
  }

  static String? _workTitle(Map? m) {
    final t = m?['title'];
    if (t is! String || t.trim().isEmpty) return null;
    return t.trim();
  }

  /// First pending `permission` interaction as the pane's dock prompt.
  /// userInput interactions are mapped by [questionPrompt]; workspaceHookReview
  /// interactions are not mapped yet.
  pane.PermissionPrompt? permissionPrompt(List<Map<String, dynamic>> pending) {
    _interactions.clear();
    userInput = null;
    pane.PermissionPrompt? first;
    for (final i in pending.parseInteractions()) {
      if (i.kind == rs.InteractionKind.userInput) userInput ??= i;
      if (i.kind != rs.InteractionKind.permission) continue;
      _interactions[i.interactionId] = i;
      if (first != null) continue;
      String labelFor(String kind, String name) =>
          permOptionLabelFn?.call(kind, name) ?? name;
      final wfRequest = resolveContentFn != null &&
              i.detail is Map &&
              !isSaveWorkflowPermissionToolName(i.toolName) &&
              isWorkflowPermissionToolName(i.toolName)
          ? i
          : null;
      final wfBlocked = wfRequest != null && _wfBlocked.contains(i.interactionId);
      final opts = <pane.PermissionOption>[
        for (final o in i.permissionOptions)
          pane.PermissionOption(o.optionId, labelFor(o.kind, o.label),
              kind: o.kind,
              freeText: o.kind == 'custom' && i.allowsFreeText,
              enabled: !(wfBlocked &&
                  (o.kind == 'allowOnce' || o.kind == 'allowAlways'))),
      ];
      final full = i.fullAccessOption;
      if (full != null && !opts.any((o) => o.id == full.optionId)) {
        opts.add(pane.PermissionOption(
            full.optionId, labelFor(full.kind, full.label),
            kind: full.kind));
      }
      if (opts.isEmpty) continue;
      final d = i.detail;
      // Engine reason is "title: detail"; summary/detail win when present.
      final reason = i.reason ?? '';
      final cut = reason.indexOf(': ');
      final reasonTitle = cut > 0 ? reason.substring(0, cut) : reason;
      final reasonDetail = cut > 0 ? reason.substring(cut + 2) : null;
      final originMap = i.origin;
      final origin = originMap == null
          ? null
          : pane.PermissionOrigin(
              kind: originMap['kind'] as String?,
              description: (originMap['description'] as String?)?.trim(),
              agentType: originMap['agentType'] as String?,
            );
      first = pane.PermissionPrompt(i.interactionId,
          origin: origin,
          subject: i.summary ??
              (reasonTitle.isNotEmpty ? reasonTitle : null) ??
              i.toolName ??
              '',
          detail: dockDetail(d is String ? d : reasonDetail),
          header: isSaveWorkflowPermissionToolName(i.toolName) && d is Map
              // SaveWorkflow is a write to disk: its own block (location,
              // metadata, script), never the run-confirm one. No settings
              // draft, so nothing to gate the allow options on.
              ? pane.SaveWorkflowPermissionBlock(
                  key: ValueKey('wf-save-${i.interactionId}'),
                  input: d,
                  resetKey: i.interactionId,
                )
              : wfRequest == null
              ? null
              : WorkflowPermissionHeader(
                  key: ValueKey('wf-perm-${i.interactionId}'),
                  sessionId: sessionId,
                  request: pane.WorkflowPermissionRequest(
                    requestId: i.interactionId,
                    input: d,
                    kind: i.toolName,
                    title: reasonTitle.isNotEmpty ? reasonTitle : i.summary,
                    // Raw display payload (create_workflow etc.); the pane
                    // parses and validates it, the shell knows no schema.
                    displayPayload: i.payload['display'] is Map
                        ? (i.payload['display'] as Map).cast<String, dynamic>()
                        : null,
                  ),
                  onSettingsChange: (c) => _onWorkflowSettings(i.interactionId, c),
                  onSettingsBlockedChange: (b) =>
                      _onWorkflowBlocked(i.interactionId, b),
                ),
          risk: switch (i.riskLevel) {
            'high' => pane.PermissionRisk.high,
            'low' => pane.PermissionRisk.low,
            _ => pane.PermissionRisk.medium,
          },
          options: opts);
    }
    return first;
  }

  /// First pending userInput interaction (AskUserQuestion / elicitation) as
  /// the pane's question dock.
  pane.QuestionPrompt? questionPrompt() {
    final i = userInput;
    if (i == null) return null;
    _interactions[i.interactionId] = i;
    // Row 102: the engine's own deadline for answering this question, when it
    // has one (`pendingInteraction.autoResolution`, the same three fields the
    // sidebar's badge ring reads). Absent means the question waits for the user.
    final auto = i.autoResolution;
    final autoVisible = (auto?['visibleAt'] as num?)?.toInt();
    final autoDeadline = (auto?['deadlineAt'] as num?)?.toInt();
    final resolution = autoVisible == null || autoDeadline == null
        ? null
        : pane.QuestionAutoResolution(
            visibleAtMs: autoVisible,
            deadlineAtMs: autoDeadline,
            snoozed: '${auto?['state']}' == 'snoozed',
          );
    final qs = i.questions;
    if (qs.isEmpty) {
      // Plain elicitation: one free-text item.
      return pane.QuestionPrompt(i.interactionId,
          autoResolution: resolution,
          items: [
            pane.QuestionItem('q0', i.prompt ?? '', options: const []),
          ]);
    }
    return pane.QuestionPrompt(i.interactionId,
        autoResolution: resolution,
        items: [
      for (var n = 0; n < qs.length; n++)
        pane.QuestionItem('q$n', qs[n].question,
            header: qs[n].header.isEmpty ? null : qs[n].header,
            multiSelect: qs[n].multiSelect,
            options: [
              for (final o in qs[n].options)
                pane.QuestionOption(o.value, o.label, description: o.description),
            ]),
    ]);
  }

  // Per-turn work-group timing (client-side; the wire carries no turn
  // timestamps). _turnStartMs records when a turn's group first appears while it
  // runs - a turn that was already finished when this client first saw it has no
  // start and needs none, because its header carries durationMs; _turnFrozenSec
  // freezes the elapsed seconds once the turn stops running.
  final Map<String, int> _turnStartMs = {};
  final Map<String, int> _turnFrozenSec = {};

  /// How many turns of timing are kept. The wire carries no turn timestamps, so
  /// these two maps are the only record of how long a turn took: dropping a
  /// turn's entry loses a duration that cannot be recovered, and the turn reads
  /// "Worked for 0s" if it comes back into view. So nothing is dropped until
  /// there are more than this many turns, and a turn in the current window is
  /// never dropped.
  static const int turnTimingCap = 512;

  /// Drops the oldest turns' timing once more than [turnTimingCap] are held.
  /// Maps keep insertion order, so the oldest-first walk is the oldest turn
  /// first. Turns in [inWindow] stay whatever their age.
  @visibleForTesting
  void boundTurnTiming(Set<String> inWindow) {
    if (_turnStartMs.length <= turnTimingCap &&
        _turnFrozenSec.length <= turnTimingCap) {
      return;
    }
    void trim(Map<String, int> m) {
      var excess = m.length - turnTimingCap;
      if (excess <= 0) return;
      final drop = <String>[];
      for (final k in m.keys) {
        if (excess == 0) break;
        if (inWindow.contains(k)) continue;
        drop.add(k);
        excess--;
      }
      drop.forEach(m.remove);
    }

    trim(_turnStartMs);
    trim(_turnFrozenSec);
  }

  @visibleForTesting
  Map<String, String> get childTitlesForTest => _childTitles;

  @visibleForTesting
  List<pane.SubagentRow> subagentRowsForTest(rs.ConversationSnapshot? snap) =>
      _subagentRows(snap);

  @visibleForTesting
  int get turnTimingEntries => _turnStartMs.length;

  @visibleForTesting
  int get turnFrozenEntries => _turnFrozenSec.length;

  @visibleForTesting
  int? turnSecondsForTest(String turn, bool running) =>
      _turnSeconds(turn, running);

  /// o125 (optional): control.activeWorks[0].startedAt in epoch ms, or null.
  int? _activeWorkStartMs;
  /// `snapshot.usage.contextWindow` -> the composer ring. Wire shape per the
  /// reference (`V4ComposerToolbar.tsx:1161-1170`: `usage.contextWindow` with
  /// `usedTokens` / `maxTokens`, plus optional `cache` and `breakdown`, which
  /// this ring does not draw). Anything else is left alone rather than guessed
  /// into a number: an empty ring beats a wrong one.
  void _pushUsage(rs.ConversationSnapshot? snap) {
    final fn = usageFn;
    if (fn == null) return;
    final u = snap?.rest['usage'];
    if (u is! Map) return;
    final w = u['contextWindow'];
    if (w is! Map) return;
    final used = w['usedTokens'], size = w['maxTokens'];
    // A window the host could not resolve arrives as maxTokens 0 (engine: `win.unwrap_or(0)`) while
    // usedTokens is still the provider's own count. Dropping that pair left the ring with nothing to say
    // and no number behind it, so the badge answered no press at all. Keep the count; the ring draws no
    // arc without a window and the popup says how much is used instead of inventing a denominator.
    if (used is! num || size is! num || used < 0 || size < 0) return;
    if (size <= 0 && used <= 0) return;
    // Reference `usage.cache.hitRate` is nullable and null when unknown. Absent,
    // null or non-finite stays null; a value above 1 is a percentage.
    final cache = u['cache'];
    final raw = cache is Map ? cache['hitRate'] : null;
    double? rate;
    if (raw is num && raw.toDouble().isFinite) {
      final d = raw.toDouble();
      rate = d > 1 ? d / 100 : (d < 0 ? 0 : d);
    }
    usageCacheFn?.call(rate);
    // The label travels with the number it describes. `context.estimate` (a
    // compaction that rewrote the view) stamps the window `estimate`; the
    // provider's own usage event stamps it `provider` (v4_bridge.rs:1007-1015).
    final src = w['source'];
    usageSourceFn?.call(src is String ? src : null);
    fn(used.toInt(), size.toInt());
  }

  /// A queue item the engine admitted as a guide - a message sent to steer the
  /// turn that is already running. Wire shape: `delivery { requested, admitted,
  /// fallbackReasonCode? }` (zcode-protocol-v4/input-intent.ts:40), minted
  /// engine-side at engine.rs:175-184.
  ///
  /// Read `delivery.admitted`, never `delivery`: the field is an object on the
  /// wire this contract describes and a bare string on today's, so while the
  /// object is absent this returns false for every item and the whole filter is
  /// a no-op - which is today's behaviour, and correct the day the object lands.
  /// A filter written against the bare string would work today and break
  /// silently on the switch.
  static bool _isPendingGuide(Map<String, dynamic> item) {
    final delivery = item['delivery'];
    return delivery is Map && delivery['admitted'] == 'guide';
  }

  /// `snapshot.plan.items` -> pane tasks: `{id, content, status}` with
  /// status `pending` | `inProgress` | `completed`.
  static List<pane.TaskItem> _planTasks(rs.ConversationSnapshot? snap) {
    final plan = snap?.rest['plan'];
    if (plan is! Map) return const [];
    final items = plan['items'];
    if (items is! List) return const [];
    final out = <pane.TaskItem>[];
    for (var i = 0; i < items.length; i++) {
      final it = items[i];
      if (it is! Map) continue;
      final title = '${it['content'] ?? it['title'] ?? ''}'.trim();
      if (title.isEmpty) continue;
      final status = switch ('${it['status']}') {
        'completed' => pane.TaskStatus.done,
        'inProgress' || 'in_progress' => pane.TaskStatus.inProgress,
        _ => pane.TaskStatus.pending,
      };
      out.add(pane.TaskItem('${it['id'] ?? 'plan-$i'}', title, status));
    }
    return out;
  }

  /// Settle rows left running by a turn that died with the process: the pane
  /// already renders `cancelled` as "interrupted", so the wire statuses are
  /// rewritten rather than the rows dropped. Rows are copied, never mutated
  /// (the raw wire map is shared with the host row view).

  /// Whether the live turn's "Working" indicator must stay hidden because a
  /// surface on screen already says what the turn is waiting for.
  ///
  /// Port of chatLoadingVisibility.ts (reference 82a618d4): a pending
  /// permission or AskUserQuestion, an active compact or goal-verifier work,
  /// a tool row awaiting approval, or a running compact / goalVerify marker.
  /// The snapshot's pendingInteractions and activeWorks are the authority; the
  /// row checks are the fallback for a restored or out-of-order window where
  /// only the rows say so yet, which is the case the reference's comment
  /// describes. ExitPlanMode and other userInput semantics stay out, exactly
  /// as the reference keeps them out.
  static bool _loadingBlockedBy(
      rs.ConversationSnapshot? snap, List<rs.Row> rows) {
    for (final i in snap?.pendingInteractions ??
        const <Map<String, dynamic>>[]) {
      final p = i['payload'];
      if (p is! Map) continue;
      final kind = '${p['kind'] ?? ''}';
      if (kind == 'permission') return true;
      if (kind == 'userInput' && '${p['toolName'] ?? ''}' == 'AskUserQuestion') {
        return true;
      }
    }
    final control = snap?.rest['control'];
    if (control is Map) {
      final works = control['activeWorks'];
      if (works is List) {
        for (final w in works) {
          if (w is! Map) continue;
          final kind = '${w['kind'] ?? ''}';
          if (kind == 'compact' || kind == 'goalVerifier') return true;
        }
      }
    }
    for (final r in rows) {
      final kind = '${r['kind']}';
      if (kind == 'toolCall' && '${r['status'] ?? ''}' == 'pendingApproval') {
        return true;
      }
      if (kind != 'timelineMarker') continue;
      final m = r['marker'];
      if (m is! Map) continue;
      final type = '${m['type'] ?? ''}';
      if (type == 'compact' && '${m['status'] ?? ''}' == 'running') return true;
      if (type == 'goalVerify' && '${m['outcome'] ?? ''}' == 'running') {
        return true;
      }
    }
    return false;
  }

  static int? _firstActiveWorkStart(Object? control) {
    if (control is! Map) return null;
    final w = control['activeWorks'];
    if (w is! List || w.isEmpty || w.first is! Map) return null;
    final v = (w.first as Map)['startedAt'];
    return v is num ? v.toInt() : null;
  }

  static const _workKinds = {'toolCall', 'reasoning', 'assistantText'};

  /// Copies wire rows so that a turn's copy is the turn's whole visible answer:
  /// every assistantText segment joined, plus the plan body of a plan tool call
  /// in that turn (reference `resolveAssistantCopyText`, ConversationTurnRow.tsx
  /// - the plan markdown is appended when the same text is not already one of
  /// the segments). Only the turn's tail segment carries the action bar and the
  /// merged copyText; every other segment carries hideActions: true.
  ///
  /// The tail is the turn's last segment with no work after it. A segment that
  /// a tool call or a thought follows is not the end of the reply: the engine
  /// settles the open text row to `complete` the moment the next tool call
  /// starts (v4_bridge `close_open` on tool_input_start), so `complete` alone
  /// cannot mean the reply ended, and an action bar there draws the end of a
  /// message in the middle of one turn - the 2:49 build, where the intro text
  /// carried copy/anchor/timestamp and then Explore and Terminal of the same
  /// turn continued below it. The group scan in [_groupedRows] leaves only the
  /// turn's answer outside the work group; that answer is the one row that may
  /// carry the bar, so the two rules agree by construction.
  static List<rs.Row> _annotateTurnTails(List<rs.Row> rows) {
    final byTurn = <String, List<int>>{};
    final plans = <String, List<String>>{};
    for (var i = 0; i < rows.length; i++) {
      final turn = '${rows[i]['turnId']}';
      final kind = rows[i]['kind'];
      if (kind == 'assistantText') {
        byTurn.putIfAbsent(turn, () => []).add(i);
        continue;
      }
      if (kind != 'toolCall') continue;
      if (rows[i]['toolName'] != 'ExitPlanMode' && rows[i]['isPlan'] != true) {
        continue;
      }
      final md = _planMarkdown(rows[i]);
      if (md != null) plans.putIfAbsent(turn, () => []).add(md);
    }
    if (byTurn.isEmpty) return rows;
    final out = List<rs.Row>.of(rows);
    for (final entry in byTurn.entries) {
      final idxs = entry.value;
      final tail = idxs.last;
      // The reply ends at its last segment only when the turn has nothing after
      // it. A turn that stops at a tool call has no answer row, so it shows no
      // action bar at all: the group header is its boundary.
      final endsReply = !_hasWorkLater(rows, tail);
      final segments = [
        for (final i in idxs)
          if ('${rows[i]['text'] ?? ''}'.isNotEmpty) '${rows[i]['text']}'
      ];
      final extra = [
        for (final p in plans[entry.key] ?? const <String>[])
          if (!segments.contains(p)) p
      ];
      if (endsReply && (idxs.length > 1 || extra.isNotEmpty)) {
        final merged = [...segments, ...extra].join('\n\n');
        if (merged.isNotEmpty) {
          out[tail] = {...rows[tail], 'copyText': merged};
        }
      }
      for (final i in idxs) {
        if (i == tail && endsReply) continue;
        out[i] = {...rows[i], 'hideActions': true};
      }
    }
    return out;
  }

  /// True when the row at [i] has work after it inside its own turn: a tool
  /// call or a thought. Both are things the turn does after that text, so the
  /// text is not where the reply ended.
  static bool _hasWorkLater(List<rs.Row> rows, int i) {
    final turn = '${rows[i]['turnId']}';
    for (var j = i + 1; j < rows.length; j++) {
      if ('${rows[j]['turnId']}' != turn) return false;
      final k = rows[j]['kind'];
      if (k == 'toolCall' || k == 'reasoning') return true;
      if (k == 'userInput' || k == 'turnHeader') return false;
    }
    return false;
  }

  /// The plan body a plan tool call carries, if any. Reference
  /// `extractPlanToolCallContent` (lib/planToolCall.ts): the markdown sits on
  /// the input under `plan`, `text` or `content`, and while the call is still
  /// streaming it is inside the partial JSON of `inputText`.
  static String? _planMarkdown(rs.Row r) {
    Object? src = r['input'];
    if (src is String && src.trim().isNotEmpty) {
      src = _tryDecode(src);
    }
    if (src is! Map) {
      final text = r['inputText'];
      if (text is String && text.trim().isNotEmpty) src = _tryDecode(text);
    }
    if (src is! Map) return null;
    for (final k in const ['plan', 'text', 'content']) {
      final v = src[k];
      if (v is String && v.trim().isNotEmpty) return v.trim();
    }
    return null;
  }

  static Object? _tryDecode(String raw) {
    try {
      return jsonDecode(raw);
    } catch (_) {
      return null;
    }
  }

  bool _hasToolLater(List<rs.Row> rows, int i) {
    final turn = '${rows[i]['turnId']}';
    for (var j = i + 1; j < rows.length; j++) {
      if ('${rows[j]['turnId']}' != turn) return false;
      final k = rows[j]['kind'];
      if (k == 'toolCall') return true;
      if (k == 'userInput' || k == 'turnHeader') return false;
    }
    return false;
  }

  /// A turn is over once its turnHeader closed (completedSuccess /
  /// completedInterrupted / failed), once a later turn exists in the window
  /// (turns are sequential: the bridge closes one before the next starts),
  /// or whenever the session cannot be stopped (no live work at all). The
  /// engine settles open text and reasoning rows on close (v4_bridge
  /// close_open), but a tool row whose result never arrived keeps status
  /// running on the wire forever - after an interrupt, a crash, or in a
  /// session stored before turn headers existed - and a row that says
  /// running holds its work group open and spins forever. Such rows are
  /// rewritten here, on copies (the raw wire maps are shared, never
  /// mutated): a running/pending tool call becomes cancelled, which the
  /// tool card renders as "Stopped" (builders.dart:761), and a stuck
  /// streaming text or reasoning row becomes complete. Rows waiting on the
  /// user (awaitingApproval and the like) are NEVER touched: an unanswered
  /// approval must stay actionable, and a failed row is already terminal.
  /// A late result still wins: the next snapshot carries the true status
  /// and nothing here rewrites a success.
  static List<rs.Row> _settleFinishedTurnRows(List<rs.Row> rows,
      {required bool live}) {
    if (rows.isEmpty) return rows;
    final closed = <String>{};
    for (final r in rows) {
      if ('${r['kind']}' != 'turnHeader') continue;
      final s = '${r['state'] ?? ''}';
      if (s == 'completedSuccess' ||
          s == 'completedInterrupted' ||
          s == 'failed') {
        closed.add('${r['turnId']}');
      }
    }
    final lastTurn = '${rows.last['turnId']}';
    bool over(String turn) => closed.contains(turn) || turn != lastTurn || !live;
    List<rs.Row>? out;
    for (var i = 0; i < rows.length; i++) {
      final r = rows[i];
      final kind = '${r['kind']}';
      if (kind != 'toolCall' && kind != 'reasoning' && kind != 'assistantText') {
        continue;
      }
      if (!over('${r['turnId']}')) continue;
      if (kind == 'toolCall') {
        final status = '${r['status'] ?? ''}';
        if (status != 'running' && status != 'pending') continue;
        out ??= List<rs.Row>.of(rows);
        out[i] = {...r, 'status': 'cancelled'};
      } else {
        if (r['state'] != 'streaming') continue;
        out ??= List<rs.Row>.of(rows);
        out[i] = {...r, 'state': 'complete'};
      }
    }
    return out ?? rows;
  }

  /// Seconds the group shows. While the turn runs that is wall time since it
  /// started; once it is over it is the turn's own stored duration when the
  /// header carries one, because a clock that starts when the row is first
  /// drawn makes "Worked for 0 s" an artefact of when the screen painted, and
  /// a restored session has no paint history at all.
  int? _turnSeconds(String turn, bool running, [int? storedMs]) {
    if (!running && storedMs != null && storedMs >= 0) {
      return (storedMs / 1000).floor();
    }
    final start = _turnStartMs[turn];
    // No start, no duration. A turn this app never saw begin - a session restored
    // mid-turn, or a close from a bridge that never saw its turn.started - has no
    // measurement behind it, and inventing one (a start of "now", which reads as
    // 0 s) reports a fast turn that nobody timed.
    if (start == null) return null;
    final nowMs = _now().millisecondsSinceEpoch;
    if (running) return ((nowMs - start) / 1000).floor();
    return _turnFrozenSec.putIfAbsent(
        turn, () => ((nowMs - start) / 1000).floor());
  }

  /// Original behavior (user ruling 8:44/8:46): ONE work group per reply. The
  /// assistant's intro text, reasoning and tool rows of a turn collapse into a
  /// single WorkedForRow; the turn's final assistant text stays outside as
  /// the answer. Turns with no tool calls are never grouped.
  /// Grouped + queued rows of the last snapshot, BEFORE the reasoning
  /// visibility filter, so refreshView() can re-apply on a setting toggle.
  List<pane.ConversationRow>? _lastTimelineRows;

  /// Host statements shown in the transcript, such as the answer to a slash
  /// command the host handled itself (clientAction commandResponse). Session
  /// local: they are not on the wire, so they last as long as this controller.
  /// Each one sits after the row that was last when it arrived. If that row is
  /// no longer in the list it falls to the end rather than disappearing, and
  /// with no rows yet it sits at the start.
  final List<({String? after, pane.TimelineMarkerRow row})> _notices = [];
  int _noticeSeq = 0;

  /// The most notices kept; the oldest is dropped past this. A choice, not a
  /// measurement.
  static const int noticeCap = 20;

  /// Shows [text] as a transcript notice. Empty or whitespace-only text shows
  /// nothing and records nothing.
  void addNotice(String text) {
    final t = text.trim();
    if (t.isEmpty) return;
    String? after;
    final last = _lastTimelineRows;
    if (last != null) {
      for (var i = last.length - 1; i >= 0; i--) {
        final r = last[i];
        // Queue cards and subagent rows are transient; anchoring to one would
        // send the notice to the end the moment it goes.
        if (r is pane.QueuedInputRow || r is pane.SubagentRow) continue;
        after = r.id;
        break;
      }
    }
    _notices.add((
      after: after,
      row: pane.TimelineMarkerRow('notice:${_noticeSeq++}',
          type: pane.MarkerType.notice, label: t),
    ));
    if (_notices.length > noticeCap) _notices.removeAt(0);
    final g = _lastTimelineRows;
    if (g == null) return;
    _lastTimelineRows = _withNotices(g);
    refreshView();
  }

  static bool _isNotice(pane.ConversationRow r) =>
      r is pane.TimelineMarkerRow && r.type == pane.MarkerType.notice;

  /// [rows] with the recorded notices placed. Idempotent: notices already in
  /// [rows] are removed first, so a row list that has been through this once
  /// can go through it again.
  List<pane.ConversationRow> _withNotices(List<pane.ConversationRow> rows) {
    final base = [
      for (final r in rows)
        if (!_isNotice(r)) r
    ];
    if (_notices.isEmpty) return base;
    final ids = {for (final r in base) r.id};
    final head = <pane.ConversationRow>[];
    final tail = <pane.ConversationRow>[];
    final by = <String, List<pane.ConversationRow>>{};
    for (final n in _notices) {
      if (n.after == null) {
        head.add(n.row);
      } else if (ids.contains(n.after)) {
        (by[n.after!] ??= []).add(n.row);
      } else {
        tail.add(n.row);
      }
    }
    return [
      ...head,
      for (final r in base) ...[r, ...?by[r.id]],
      ...tail,
    ];
  }

  @visibleForTesting
  int get noticeCount => _notices.length;

  /// With "show reasoning" off, NO loose reasoning rows render. The user
  /// wants only the reply summary / final answer (device finding: the
  /// reference's first-per-turn rule still left a collapsed thinking row
  /// between every step, one per turn).
  ///
  /// Default OFF: a controller without the settings wiring hides reasoning
  /// too (device finding on 894ebcf: فكّر rows rendered because the CI-kept
  /// session_screen lost the showReasoningFn hunk and `?? true` let every
  /// loose reasoning row through). Reasoning absorbed into a WorkedForRow
  /// is stripped from its items as well: the pane renders non-tool items
  /// below the collapsed group, so leaving them re-shows the same rows.
  List<pane.ConversationRow> _applyReasoningVisibility(
      List<pane.ConversationRow> rows) {
    if (showReasoningFn?.call() ?? false) return rows;
    return [
      for (final r in rows)
        if (r is pane.WorkedForRow)
          pane.WorkedForRow(r.id,
              seconds: r.seconds,
              running: r.running,
              // The live duration anchor: dropping it here left the status
              // panel's Working indicator with nothing to tick from, so the
              // timer froze at the snapshot's own seconds.
              startedAt: r.startedAt,
              // The turn's terminal state and whether an answer renders
              // outside the group are what the group's open rule reads. This
              // rebuild exists only to strip reasoning rows; dropping these
              // two here silently reset every turn to "completed, answered",
              // so a failed turn folded like a clean one and a tools-only
              // turn folded to a bare line.
              end: r.end,
              answered: r.answered,
              loadingBlocked: r.loadingBlocked,
              items: [
                for (final i in r.items)
                  if (i is! pane.ReasoningRow) i
              ])
        else if (r is! pane.ReasoningRow)
          r
    ];
  }

  /// Re-applies view-only row transforms after a display setting toggles,
  /// without waiting for the next snapshot event.
  void refreshView() {
    final g = _lastTimelineRows;
    if (g == null) return;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
      connection: s.connection,
      apiRetry: s.apiRetry,
      title: s.title,
      rows: _applyReasoningVisibility(g),
      tasks: s.tasks,
      capabilities: s.capabilities,
      mode: s.mode,
      banners: s.banners,
      connecting: s.connecting,
      subscriptionError: s.subscriptionError,
      hasOlder: s.hasOlder,
      modelLabel: s.modelLabel,
      contextUsage: s.contextUsage,
      permission: s.permission,
      hookAdmission: s.hookAdmission,
      question: s.question,
      queuePaused: s.queuePaused,
      quotaBanner: s.quotaBanner,
      running: s.running,
      goalObjective: s.goalObjective,
      goalIteration: s.goalIteration,
      queued: s.queued,
      backgroundWorks: s.backgroundWorks,
    );
  }

  /// [live] is the session's own `control.canStop`: the turn is still the
  /// live one. A group's own `running` flag alone is NOT a turn boundary - it
  /// drops to false between two tool rounds (a tool finishes before the next
  /// assistant delta arrives), and every consumer of it (the group's collapse
  /// state, the Working indicator, the live duration) must not flap with it.
  List<pane.ConversationRow> _groupedRows(List<rs.Row> rows,
      {bool live = false, bool loadingBlocked = false}) {
    final out = <pane.ConversationRow>[];
    // A turn can hold more than one group (a marker, a background prompt or a
    // user row between two tool rounds ends the first). Two rows with one id
    // share state and keys in the lazy list, so the Nth group of a turn gets a
    // numbered id; the first keeps the plain one, so existing ids do not move.
    final groupIds = <String, int>{};
    // How each turn ended, read from its header row. The header itself is not
    // drawn (it is only a hairline marker), but it is the row that carries the
    // turn's terminal state, and the group's open rule needs it: a turn that
    // failed or was interrupted opens so the partial work is visible instead
    // of folding away like a clean one.
    final endByTurn = <String, pane.WorkedTurnEnd>{};
    // The turn's own duration, from the same header row. Absent while it runs.
    final durationByTurn = <String, int>{};
    // Turns whose header has closed. A closed header outranks anything its
    // rows say: the turn can never be live again.
    final closedTurns = <String>{};
    for (final r in rows) {
      if ('${r['kind']}' != 'turnHeader') continue;
      final state = '${r['state'] ?? ''}';
      endByTurn['${r['turnId']}'] = state == 'failed'
          ? pane.WorkedTurnEnd.failed
          : state == 'completedInterrupted'
              ? pane.WorkedTurnEnd.interrupted
              : pane.WorkedTurnEnd.completed;
      final ms = r['durationMs'];
      if (ms is num) durationByTurn['${r['turnId']}'] = ms.toInt();
      if (state == 'completedSuccess' ||
          state == 'completedInterrupted' ||
          state == 'failed') {
        closedTurns.add('${r['turnId']}');
      }
    }
    var i = 0;
    while (i < rows.length) {
      final r = rows[i];
      final kind = r['kind'];
      // The old app's work group opens with the turn's first Thought row,
      // so a reasoning row that precedes tool calls starts the group too.
      final startsGroup = kind == 'toolCall' ||
          ((kind == 'assistantText' || kind == 'reasoning') &&
              _hasToolLater(rows, i));
      if (!startsGroup) {
        // The old app draws no "turn . ." boundary line; the header row is
        // only a hairline marker, so it is not emitted.
        if (kind == 'turnHeader') {
          i++;
          continue;
        }
        out.add(skeleton(r));
        i++;
        continue;
      }
      final turn = '${r['turnId']}';
      final items = <pane.ConversationRow>[];
      var j = i;
      for (; j < rows.length; j++) {
        final rj = rows[j];
        if ('${rj['turnId']}' != turn) break;
        final k = rj['kind'];
        if (k == 'userInput' || k == 'turnHeader') break;
        if (k == 'assistantText') {
          final lastOfTurn =
              j + 1 >= rows.length || '${rows[j + 1]['turnId']}' != turn;
          if (lastOfTurn && rj['state'] != 'streaming') {
            break; // the final answer stays outside the group
          }
        }
        if (!_workKinds.contains(k)) break;
        items.add(skeleton(rj));
      }
      // A group may be live only in a turn that can still be live: the
      // window's tail turn, in a session that can be stopped, whose header
      // has not closed. A "running" row anywhere else is stale - its result
      // never came or the session was restored - and the settle pass has
      // already rewritten it; this gate keeps the forced-tail rule from
      // reviving a turn the header already closed, and keeps an old turn's
      // group from ticking off the new turn's activeWorks start. Row-level
      // liveness is deliberately NOT read here: trusting it is the defect
      // this gate fixes.
      final running = live && j >= rows.length && !closedTurns.contains(turn);
      // A running turn takes its start from the server's activeWorks entry
      // when present (also what the frozen duration is measured from).
      final aw = _activeWorkStartMs;
      if (running && aw != null) _turnStartMs[turn] = aw;
      final nth = groupIds[turn] = (groupIds[turn] ?? 0) + 1;
      // The scan above stops at the turn's final answer and leaves it outside
      // the group. When it stopped for any other reason - the turn changed, the
      // list ended, a user row or a marker came next - the group is all the
      // user has of that turn, and a turn with nothing else to show must not
      // fold to a bare "Worked for" line.
      final answered = j < rows.length &&
          '${rows[j]['kind']}' == 'assistantText' &&
          '${rows[j]['turnId']}' == turn &&
          rows[j]['state'] != 'streaming';
      // A live turn's clock starts when its group first appears; a finished turn has no clock
      // to start, which is why this is only recorded while it runs.
      if (running) _turnStartMs.putIfAbsent(turn, () => _now().millisecondsSinceEpoch);
      out.add(pane.WorkedForRow(nth == 1 ? 'worked:$turn' : 'worked:$turn#$nth',
          seconds: _turnSeconds(turn, running, durationByTurn[turn]),
          running: running,
          startedAt: running && aw != null
              ? DateTime.fromMillisecondsSinceEpoch(aw)
              : null,
          end: endByTurn[turn] ?? pane.WorkedTurnEnd.completed,
          answered: answered,
          loadingBlocked: loadingBlocked,
          items: items));
      i = j;
    }
    // Send-to-first-token gap. The Working indicator is drawn by a running
    // group, and a group only exists once a tool or assistant row does. From
    // turn.started (control running, header running, the user row) until that
    // first row, the timeline had nothing to hang the indicator on, so the app
    // looked dead. The turn's own header says it is running and the session is
    // live: draw the group with no items, which renders the indicator alone
    // (the pane draws a group header only for tool or thought items). It takes
    // the id the first real group will take, so the group continues in place.
    if (live) {
      var t = rows.length - 1;
      while (t >= 0 && '${rows[t]['kind']}' == 'turnHeader') {
        t--;
      }
      if (t >= 0 && '${rows[t]['kind']}' == 'userInput') {
        final turn = '${rows[t]['turnId']}';
        final headerRunning = rows.any((r) =>
            '${r['kind']}' == 'turnHeader' &&
            '${r['turnId']}' == turn &&
            '${r['state']}' == 'running');
        if (headerRunning && !closedTurns.contains(turn)) {
          final aw = _activeWorkStartMs;
          if (aw != null) _turnStartMs[turn] = aw;
          _turnStartMs.putIfAbsent(
              turn, () => _now().millisecondsSinceEpoch);
          out.add(pane.WorkedForRow('worked:$turn',
              seconds: _turnSeconds(turn, true, null),
              running: true,
              startedAt:
                  aw != null ? DateTime.fromMillisecondsSinceEpoch(aw) : null,
              end: pane.WorkedTurnEnd.completed,
              answered: false,
              loadingBlocked: loadingBlocked,
              items: const []));
        }
      }
    }
    boundTurnTiming({for (final r in rows) '${r['turnId']}'});
    return out;
  }

  /// Appends each workflow run's digest at the tail of the turn that launched
  /// it, keyed on the run's `toolCallId`.
  ///
  /// A digest is a turn-tail summary, not a unit of work, so it is inserted
  /// after the turn's group rather than into it: `_groupedRows` only turns the
  /// rows it scans into work items, so a row added after that scan can never
  /// reach the group builder or its skeleton fallback.
  /// The turn's file-change summary, at the turn's tail. The reference mounts
  /// it there and only there (v4/ConversationTurnGroup.tsx:1579: after the
  /// workflow completion card and the run digests, before the assistant work
  /// items and the turn's action row), so this runs after _withWorkflowDigests
  /// and lands after the digest rows it inserts.
  ///
  /// It reads the summary the turn header carries (`fileChanges`, the
  /// v4ConversationFileChangesResult shape: files/additions/deletions/state/
  /// items[]) and emits nothing when the header has none. That is deliberate:
  /// the summary is the host's to emit, and computing one here from git would
  /// be a local answer to a host question. Today no host sets it - the
  /// turnHeader rows in reev-protocol/src/v4_bridge.rs:447 and :788 carry
  /// kind/origin/state/startedAt/endedAt/durationMs/turnIndex and nothing
  /// else - and the read that would supply it, v4/conversation/fileChanges
  /// (hub.rs:1729), has no Dart client method and its host callback
  /// (cfg.file_changes) is set only by the protocol's own e2e test. So the
  /// mount is real and draws nothing until the host emits the field.
  List<pane.ConversationRow> _withChangeSummaries(
      List<pane.ConversationRow> rows, List<rs.Row> wire) {
    if (rows.isEmpty) return rows;
    final summaryByTurn = <String, Map>{};
    for (final r in wire) {
      if (r['kind'] != 'turnHeader') continue;
      final turn = '${r['turnId'] ?? ''}';
      final fc = r['fileChanges'];
      if (turn.isEmpty || fc is! Map) continue;
      final items = fc['items'];
      if (items is! List || items.isEmpty) continue;
      summaryByTurn[turn] = fc;
    }
    if (summaryByTurn.isEmpty) return rows;
    final turnOfRow = <String, String>{};
    for (final r in wire) {
      final id = '${r['rowId'] ?? ''}';
      final turn = '${r['turnId'] ?? ''}';
      if (id.isEmpty || turn.isEmpty) continue;
      turnOfRow[id] = turn;
    }
    // Only the turn's last row: a summary on every row of the turn would draw
    // the same card once per tool call.
    final lastOfTurn = <String, int>{};
    for (var i = 0; i < rows.length; i++) {
      final turn = turnOfRow[rows[i].id];
      if (turn != null && summaryByTurn.containsKey(turn)) lastOfTurn[turn] = i;
    }
    final at = <int, pane.ChangeSummaryRow>{};
    lastOfTurn.forEach((turn, i) {
      final fc = summaryByTurn[turn]!;
      final files = <pane.ChangedFile>[
        for (final it in fc['items'] as List)
          if (it is Map && it['path'] is String)
            (
              path: it['path'] as String,
              added: (it['additions'] as num?)?.toInt() ?? 0,
              removed: (it['deletions'] as num?)?.toInt() ?? 0,
            ),
      ];
      if (files.isEmpty) return;
      // After the run digests, which the previous pass put at this same index.
      var index = i;
      while (index + 1 < rows.length &&
          rows[index + 1].id.startsWith('workflow:')) {
        index++;
      }
      at[index] = pane.ChangeSummaryRow('changes:$turn',
          files: files, state: '${fc['state'] ?? 'active'}');
    });
    if (at.isEmpty) return rows;
    final out = <pane.ConversationRow>[];
    for (var i = 0; i < rows.length; i++) {
      out.add(rows[i]);
      final summary = at[i];
      if (summary != null) out.add(summary);
    }
    return out;
  }

  List<pane.ConversationRow> _withWorkflowDigests(
      List<pane.ConversationRow> rows,
      List<rs.Row> wire,
      rs.ConversationSnapshot? snap) {
    final runs = snap?.workflowRuns?['runs'];
    if (runs is! List || runs.isEmpty || rows.isEmpty) return rows;
    final turnOfRow = <String, String>{};
    final launchName = <String, String>{};
    final amendInput = <String, Map>{};
    for (final r in wire) {
      final id = '${r['rowId'] ?? ''}';
      final turn = '${r['turnId'] ?? ''}';
      if (id.isEmpty || turn.isEmpty) continue;
      turnOfRow[id] = turn;
      if (r['kind'] == 'toolCall') {
        final input = r['input'];
        final n = _workTitle(input is Map ? input : null);
        if (n != null) launchName[id] = n;
        // An amend launches the run it revises, so its call is the record that
        // the user changed a setting for this run.
        if ('${r['toolName'] ?? r['name'] ?? ''}' == 'AmendWorkflow' &&
            input is Map) {
          amendInput[id] = input;
        }
      }
    }
    final lastOfTurn = <String, int>{};
    for (var i = 0; i < rows.length; i++) {
      final id = rows[i].id;
      final turn = turnOfRow[id] ??
          (id.startsWith('worked:')
              ? id.substring('worked:'.length).split('#').first
              : null);
      if (turn != null) lastOfTurn[turn] = i;
    }
    final at = <int, List<pane.ConversationRow>>{};
    for (final raw in runs) {
      if (raw is! Map) continue;
      final run = pane.parseWorkflowRun(raw);
      if (run == null) continue;
      final runId = '${raw['runId'] ?? ''}';
      if (runId.isEmpty) continue;
      final toolCallId =
          raw['toolCallId'] is String ? raw['toolCallId'] as String : null;
      final turn = toolCallId == null ? null : turnOfRow[toolCallId];
      final index = turn == null ? rows.length - 1 : lastOfTurn[turn];
      if (index == null) continue;
      final amend = toolCallId == null ? null : amendInput[toolCallId];
      at.putIfAbsent(index, () => []).add(pane.WorkflowRunRow(
            'workflow:$runId',
            runId: runId,
            // One source, as the reference reads one field: the name comes from
            // the tool call that launched the run, because the run object has no
            // name of its own (v4_workflow/reducer.rs:70-76). Null when there is
            // none, and the card draws the catalog's word - never the run id,
            // which is data and not text (ref-TaskWorkflowRunLines.tsx:160).
            name: toolCallId == null ? null : launchName[toolCallId],
            run: run,
            toolCallId: toolCallId,
            artifacts: pane.parseWorkflowRunArtifacts(raw['artifacts']),
            truncated: raw['truncated'] == true,
            nodesTotal: (raw['nodesTotal'] as num?)?.toInt(),
            settingsAmend: amend == null
                ? null
                : pane.amendMetaFromToolInput(amend,
                    newRun: run, predecessor: _runById(runs, amend['runId'])),
          ));
    }
    if (at.isEmpty) return rows;
    final out = List<pane.ConversationRow>.of(rows);
    final keys = at.keys.toList()..sort((a, b) => b.compareTo(a));
    for (final k in keys) {
      out.insertAll(k + 1, at[k]!);
    }
    return out;
  }

  /// One run of the projection by id; null when the projection does not carry
  /// it (an amend whose predecessor fell out of the window has no "from" side,
  /// and the row says only what it does know).
  static pane.WorkflowRun? _runById(List runs, Object? id) {
    if (id is! String || id.isEmpty) return null;
    for (final r in runs) {
      if (r is Map && '${r['runId'] ?? ''}' == id) {
        return pane.parseWorkflowRun(r);
      }
    }
    return null;
  }

  /// Puts the failed turn's assistant row back where it belongs: after the
  /// turn's work group when there is one, otherwise right under the user
  /// message that started the turn. Nothing else in the transcript moves.
  List<pane.ConversationRow> _withFailedAssistantRow(
      List<pane.ConversationRow> rows) {
    final text = _failedTurnText;
    if (text == null) return rows;
    final turn = _failedTurnId;
    final row = pane.AssistantTextRow('failed:${turn ?? 'last'}',
        markdown: text, state: pane.AssistantTextState.failed);
    var at = -1;
    if (turn != null) {
      for (var i = rows.length - 1; i >= 0; i--) {
        final id = rows[i].id;
        if (id == 'worked:$turn' || id.startsWith('worked:$turn#')) {
          at = i + 1;
          break;
        }
      }
    }
    if (at < 0) {
      final ui = rows.indexWhere((r) => r.id == _failedUserRowId);
      at = ui >= 0 ? ui + 1 : rows.length;
    }
    return [...rows.sublist(0, at), row, ...rows.sublist(at)];
  }

  /// Wire rows with engine `<system-reminder>` blocks removed from their text,
  /// and a row that was ONLY a block dropped.
  ///
  /// The pane sanitizes its own row list, but the host row view is built from
  /// these raw wire rows (session_screen._row -> ReevConversationRowView), so
  /// sanitizing only at the pane left the host painting the block - which is
  /// what a restored conversation showed after a force-stop: the stored user
  /// row came back with the reminder still in its text.
  static Iterable<rs.Row> _cleanReminderRows(Iterable<rs.Row> rows) sync* {
    for (final r in rows) {
      final kind = '${r['kind']}';
      if (kind != 'userInput' && kind != 'assistantText') {
        yield r;
        continue;
      }
      final text = '${r['text'] ?? ''}';
      final clean = pane.stripSystemReminders(text);
      if (clean == text) {
        yield r;
        continue;
      }
      if (clean.isEmpty) continue;
      yield {...r, 'text': clean};
    }
  }

  static pane.ConversationRow skeleton(rs.Row r) {
    final id = '${r['rowId']}';
    final text = '${r['text'] ?? ''}';
    switch (r['kind']) {
      case 'turnHeader':
        return pane.TurnHeaderRow(id, turnIndex: 0);
      case 'userInput':
        return pane.UserInputRow(id,
            text: text,
            origin: (r['origin'] as String?) ?? 'realUser');
      case 'assistantText':
        return pane.AssistantTextRow(id,
            markdown: text,
            streaming: r['state'] == 'streaming',
            feedback: pane.AssistantFeedback.parse(r['feedback']));
      case 'reasoning':
        return pane.ReasoningRow(id,
            text: text,
            // o125 (optional): absent today -> "a few seconds".
            durationMs: (r['durationMs'] as num?)?.toInt(),
            streaming: r['state'] == 'streaming',
            createdAt: (r['createdAt'] as num?) == null
                ? null
                : DateTime.fromMillisecondsSinceEpoch(
                    (r['createdAt'] as num).toInt()));
      case 'toolCall':
        final input = r['input'];
        // The output can arrive as a map (the tool payload) or as a bare
        // string; the full-file path and the cut flag live on the payload, so
        // read them from whichever shape is present. A surface that renders
        // the path needs it here, and the row's equality fingerprint watches
        // both keys so a path arriving at the end of a command rebuilds.
        final rawOut = r['output'];
        final outMap = rawOut is Map ? rawOut : const {};
        final outPath = r['outputPath'] ?? outMap['outputPath'];
        final truncated = (r['truncated'] ?? outMap['truncated']) == true;
        return pane.ToolCallRow(id,
            toolName: '${r['toolName'] ?? r['name'] ?? ''}',
            running: r['status'] == 'running' || r['status'] == 'pending',
            // Failed or awaiting the user: the group must not hide it.
            needsAction: _toolNeedsAction(r),
            payload: {
              // tool-cards builders parse inputText as (partial) JSON.
              if (input != null) 'input': jsonEncode(input),
              // The wire status, so a settled-cancelled call can render as
              // Stopped rather than indistinguishable from a success.
              if (r['status'] != null) 'status': '${r['status']}',
              if (r['output'] != null) 'output': '${r['output']}',
              if (r['error'] != null) 'error': '${r['error']}',
              // The bounded live output window (execution-output-preview.ts).
              // Carried as the wire sent it: stringifying it here would hand
              // the card a map's Dart toString instead of JSON, and the strict
              // parse would then drop every preview.
              if (r['outputPreview'] != null) 'preview': r['outputPreview'],
              // o125 (optional): server sub-label, startedAt/endedAt.
              if (r['subLabel'] is String) 'subLabel': r['subLabel'],
              // The tool's own result meta (v4_bridge.rs:447-449), live only: it is
              // absent after a reload, so a card may add a detail from it and may not
              // depend on it. Carried as the wire sent it; nothing here reads into it.
              if (r['meta'] is Map) 'meta': r['meta'],
              if (r['startedAt'] is num) 'startedAt': r['startedAt'],
              if (r['endedAt'] is num) 'endedAt': r['endedAt'],
              // The pane looks its row up by the work id, so the row has to
              // carry it: the tab names the work, the payload identifies it.
              if (r['workId'] is String && '${r['workId']}'.isNotEmpty)
                'workId': '${r['workId']}',
              if (outPath is String && outPath.isNotEmpty)
                'outputPath': outPath,
              if (truncated) 'truncated': true,
            });
      default:
        return pane.UnknownRow(id, '${r['kind']}');
    }
  }

  /// A tool call the user has to act on: it errored, or it is parked waiting
  /// for approval. Reads the server's own status/error fields only.
  static bool _toolNeedsAction(rs.Row r) {
    final status = r['status'];
    if (status == 'error' ||
        status == 'failed' ||
        status == 'awaitingApproval' ||
        status == 'awaiting_approval') {
      return true;
    }
    return r['error'] != null;
  }

  // The pane's own composer is replaced by reev_composer, so these are only
  // reached by pane-internal actions.
  @override
  Future<void> sendText(String text, List<pane.ComposerChip> chips) async {}
  @override
  Future<void> stop() => stopFn();
  /// Original wire ids (GLM set): normal maps to the server's 'default'.
  static String modeId(pane.ApprovalMode m) => accessModeId(m);

  /// Repaint the control with [mode] and nothing else changed.
  void _applyModeToState(pane.ApprovalMode mode) {
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: s.title,
        apiRetry: s.apiRetry,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: mode,
        banners: s.banners,
        connecting: s.connecting,
        subscriptionError: s.subscriptionError,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission,
        hookAdmission: s.hookAdmission,
        question: s.question,
        running: s.running,
        goalObjective: s.goalObjective,
        goalIteration: s.goalIteration,
        queued: s.queued,
        backgroundWorks: s.backgroundWorks);
  }

  @override
  Future<void> setMode(pane.ApprovalMode mode) async {
    // Optimistic: the snapshot's config confirms asynchronously.
    _mode = mode;
    _pendingMode = mode;
    _pendingBaseRevision = _revision;
    _applyModeToState(mode);
    final f = modeCommandFn;
    if (f == null) return;
    try {
      await f(modeId(mode), _revision);
    } catch (_) {
      // The hub refused the switch (schema, CAS, or a hub that does not know the
      // command yet). Drop the pick so the control goes back to the mode the
      // engine is actually in, then let the caller report the failure: a toast
      // over a control that still shows the refused mode is the lie this class
      // exists to avoid.
      if (_pendingMode == mode) {
        _pendingMode = null;
        _pendingBaseRevision = null;
        _mode = _confirmedMode(_lastConv?.snapshot) ?? _mode;
        _applyModeToState(_mode);
      }
      rethrow;
    }
  }
  @override
  Future<void> loadOlder() => loadOlderFn();
  @override
  Future<void> answerPermission(String promptId, String optionId, {String? text}) async {
    final f = resolveFn;
    final i = _interactions[promptId];
    if (f == null || i == null) return;
    final freeText = (text != null && text.isNotEmpty) ? text : null;
    // Settings ride only on a changed workflow allow; everything else is the
    // bare answer with no content key.
    final isAllow = i.permissionOptions.any((o) =>
        o.optionId == optionId &&
        (o.kind == 'allowOnce' || o.kind == 'allowAlways'));
    final content = isAllow ? _wfContent[promptId] : null;
    final withContent = resolveContentFn;
    _wfContent.remove(promptId);
    _wfBlocked.remove(promptId);
    if (content != null && withContent != null) {
      await withContent(i, optionId, freeText, content);
      return;
    }
    await f(i, optionId, freeText);
  }

  @override
  Future<void> answerQuestion(String promptId, List<pane.QuestionAnswer> answers,
      {bool decline = false}) async {
    final f = resolveUserInputFn;
    final i = _interactions[promptId];
    if (f == null || i == null) return;
    if (decline) {
      await f(i, 'decline');
      return;
    }
    // AskUserQuestion content shape: {answers: {question: answer}}. Keyed by
    // question text (the wire format has no question ids); a typed Other
    // answer wins over the selected options.
    //
    // A question the user left blank is OMITTED, never sent as an empty
    // string: the reference submits only the answers the user actually gave
    // and lets the agent use its best judgement for the rest
    // (ElicitationDialog.tsx:276-286). An empty submit is still an accept,
    // because skipping is a decision to let the agent continue; a decline is
    // a different response and has its own path.
    final qs = i.questions;
    await f(i, 'accept',
        content: <String, dynamic>{
          'answers': pane.questionAnswersContent(
              [for (final q in qs) q.question], answers),
        });
  }

  // Queued-message card: cancel removes the item, send-now consumes it.
  @override
  Future<void> cancelQueued(String rowId) =>
      _queueCommand('deleteQueueItem', rowId);
  @override
  Future<void> sendQueued(String rowId) => _queueCommand('sendQueuedNow', rowId);

  /// Queue-panel inline edit: sends the trimmed new text when it changed.
  @override
  Future<void> editQueued(String rowId, String newText) =>
      _queueCommand('editQueueItem', rowId, newText: newText);

  /// Drag-reorder on mobile: up = before the item above; down = after the
  /// next item (i.e. before the one two below, or the end of the queue).
  @override
  Future<void> moveQueued(String rowId, int direction) async {
    if (!rowId.startsWith('queue:')) return;
    final id = rowId.substring('queue:'.length);
    final i = _queueOrder.indexOf(id);
    if (i < 0) return;
    if (direction < 0) {
      if (i == 0) return;
      await _queueCommand('reorderQueueItem', rowId,
          beforeQueueItemId: _queueOrder[i - 1]);
    } else {
      if (i >= _queueOrder.length - 1) return;
      await _queueCommand('reorderQueueItem', rowId,
          beforeQueueItemId:
              i + 2 < _queueOrder.length ? _queueOrder[i + 2] : null);
    }
  }

  /// User-row edit: CAS editUserQuery.
  ///
  /// The host truncates the conversation at the edited message and reruns it,
  /// so this is not an append. [workspaceMode] is "preserve" unless the user
  /// asked to reset the files the turn changed, in which case the host rewinds
  /// them first and answers disposition "blocked" with a preview when they
  /// cannot be safely reset.
  ///
  /// Empty text submits only when the message keeps attachments or quotes
  /// (reference allowSubmitWhenEmpty): a fully empty submit would rerun the
  /// turn to produce the same answer, which costs the user tokens for nothing.
  /// Returns the ack result, or null when nothing was sent.
  Future<Map<String, dynamic>?> editUser(
    String rowId,
    String newText, {
    String workspaceMode = 'preserve',
    List<Map<String, dynamic>> attachments = const [],
    List<Map<String, dynamic>> conversationQuotes = const [],
  }) async {
    final f = editUserQueryFn;
    if (f == null) return null;
    final text = newText.trim();
    if (!editUserCanSubmit(text,
        attachments: attachments, conversationQuotes: conversationQuotes)) {
      return null;
    }
    final entityId = '${_raw[rowId]?['entityId'] ?? ''}';
    if (entityId.isEmpty) return null;
    return f(rowId, entityId, text, _revision,
        workspaceMode: workspaceMode,
        attachments: attachments,
        conversationQuotes: conversationQuotes);
  }

  /// The rewind preview for a row's turn, read without touching a file.
  ///
  /// Throws [FileRewindRefused] with the host's own classification: a running
  /// prompt, a row that names no turn, and a host that does not serve the preview
  /// are three different situations and the caller says which one happened.
  Future<FileRewindPreview> previewFileRewind(String rowId) async {
    final f = previewFileRewindFn;
    if (f == null) {
      throw const FileRewindRefused(
          FileRewindRefusal.unsupported, 'no preview transport');
    }
    final entityId = '${_raw[rowId]?['entityId'] ?? ''}';
    if (entityId.isEmpty || int.tryParse(rowId) == null) {
      throw const FileRewindRefused(
          FileRewindRefusal.unresolved, 'row names no turn');
    }
    return FileRewindPreview.fromAnswer(await f(rowId, entityId, _revision));
  }

  /// Applies the rewind the preview described. False when the host did not admit
  /// it; the caller says so rather than closing the dialog on a refusal.
  Future<bool> applyFileRewind(String rowId) async {
    final f = applyFileRewindFn;
    if (f == null) return false;
    final entityId = '${_raw[rowId]?['entityId'] ?? ''}';
    if (entityId.isEmpty || int.tryParse(rowId) == null) return false;
    return f(rowId, entityId, _revision);
  }

  /// Whether the edit composer may offer "Reset chat + files" on [rowId], and the
  /// reason it may not.
  ///
  /// The facts are the reference's (v4/ConversationTurnGroup.tsx:1460-1469): the
  /// turn's own `fileChanges` for the count and the reverted state, the turn
  /// header's state for a running turn, and whether this build can ask for the
  /// preview. A row with no turn has no reversible files, so it answers noFiles.
  FileRewindAvailability? fileRewindAvailability(String rowId) {
    final turn = '${_raw[rowId]?['turnId'] ?? ''}';
    var files = 0;
    var reverted = false;
    var running = false;
    // The header's own answer, read strictly: absent means no capability claimed.
    var claimed = false;
    if (turn.isNotEmpty) {
      for (final r in _raw.values) {
        if (r['kind'] != 'turnHeader' || '${r['turnId'] ?? ''}' != turn) {
          continue;
        }
        final fc = r['fileChanges'];
        if (fc is Map) {
          files = (fc['files'] as num?)?.toInt() ??
              (fc['items'] as List?)?.length ??
              0;
          reverted = '${fc['state'] ?? ''}' == 'reverted';
        }
        running = '${r['state'] ?? ''}' == 'running';
        final actions = r['actions'];
        claimed = actions is Map && actions['canRewindFiles'] == true;
        break;
      }
    }
    return fileRewindAvailabilityFor(
      claimed: claimed,
      files: files,
      reverted: reverted,
      running: running,
    );
  }

  /// forkAssistant from a completed assistant row (reference: the action
  /// bar's fork entry). Returns the child session id to navigate to, or
  /// null when the command is unavailable or the ack carries no fork
  /// result.
  Future<String?> forkAssistant(String rowId) async {
    final f = forkAssistantFn;
    if (f == null) return null;
    final entityId = '${_raw[rowId]?['entityId'] ?? ''}';
    if (entityId.isEmpty) return null;
    final result = await f(rowId, entityId, _revision);
    if (result == null || '${result['type']}' != 'forkAssistant') return null;
    final sid = '${result['sessionId'] ?? ''}';
    return sid.isEmpty ? null : sid;
  }

  /// Queue paused-banner Resume action: setAutoDrain(true). No-op without
  /// the WS transport.
  @override
  Future<void> resumeQueue() async {
    final f = setAutoDrainFn;
    if (f == null) return;
    try {
      await f(true, _revision);
    } catch (e) {
      // A rejected resume used to escape as an unhandled async error: the
      // queue stayed paused and the user was told nothing. Report it through
      // the same warning toast the rest of the recovery actions use.
      commandErrorFn?.call(e);
    }
  }

  /// Protocol-capable retryTurn. Not surfaced in the UI (the original
  /// renders no retry entry) but kept command-ready.
  Future<void> retryTurn(String rowId) async {
    final f = retryTurnFn;
    if (f == null) return;
    final entityId = '${_raw[rowId]?['entityId'] ?? ''}';
    if (entityId.isEmpty) return;
    await f(rowId, entityId, _revision);
  }

  Future<void> _queueCommand(String type, String rowId,
      {String? newText, String? beforeQueueItemId}) async {
    final f = queueCommandFn;
    if (f == null || !rowId.startsWith('queue:')) return;
    await f(type, rowId.substring('queue:'.length), _revision,
        newText: newText, beforeQueueItemId: beforeQueueItemId);
  }
  @override
  Future<void> retrySend(String rowId) => retryTurn(rowId);

  /// Persists the rating on an assistant answer. Returns false when the
  /// dispatch did not land, so the row can go back to what it actually says.
  Future<bool> setAssistantFeedback(
      String rowId, pane.AssistantFeedback? feedback) async {
    final f = assistantFeedbackFn;
    if (f == null) return false;
    final entityId = '${_raw[rowId]?['entityId'] ?? ''}';
    if (entityId.isEmpty) return false;
    try {
      await f(rowId, entityId, feedback?.wire, _revision);
      return true;
    } catch (_) {
      return false;
    }
  }

  @override
  Future<void> retry() async {
    // Retry the turn whose failure is on screen.
    //
    // A row carrying its own `error` is the target when one exists. The bridge
    // deletes the failed turn's assistant row, so the normal case is no such
    // row at all - which is why this used to send nothing: the scan below found
    // nothing and the action was silently dead. The failed turn's user row is
    // the target that works (the host resolves a user row to its message and
    // `retryTurn` rewinds to just before it: ops.rs user_index).
    final f = retryTurnFn;
    if (f == null) return;
    String? rowId;
    String? entityId;
    _raw.forEach((k, v) {
      if (v['error'] != null) {
        rowId = k;
        entityId = '${v['entityId'] ?? ''}';
      }
    });
    // Assigned in a closure above, so the null check needs locals of its own.
    final targetRow = rowId ?? _failedUserRowId;
    if (targetRow == null) return;
    final targetEntity = entityId ?? '${_raw[targetRow]?['entityId'] ?? ''}';
    if (targetEntity.isEmpty) return;
    await f(targetRow, targetEntity, _revision);
  }


  /// Manual reconnect: re-opens the socket on demand (ensureConnected) and
  /// resubscribes with recovery from the current seq, or a fresh snapshot
  /// when none landed. Backs the offline banner's Reconnect action.
  final Future<void> Function()? reconnectFn;

  @override
  Future<void> reconnect() => reconnectFn?.call() ?? Future.value();

  /// Host seam for the model-config banner's action: opens the model picker
  /// sheet for this session (the same surface the composer's model chip
  /// opens). Null in tests and on hosts without a picker.
  final VoidCallback? modelPickerFn;

  @override
  void openModelPicker() => modelPickerFn?.call();

  /// Wording for that action from the host's l10n (the chat's own
  /// "Choose model" label). Null falls back to the pane's short string.
  final String? Function()? modelActionLabelFn;

  /// Localized banner text for a reasoning-level rejection, by code
  /// (`reasoning-level-missing` | `reasoning-level-not-supported`).
  final String? Function(String code)? reasoningLevelTextFn;

  /// Localized text for the spending hard stop (budget_exceeded); amounts, if
  /// any, come from the host's budget.get status row, never from the error.
  final String? Function()? budgetExceededTextFn;

  @override
  Future<List<pane.ComposerChip>> pickAttachments() async =>
      const []; // TODO(hub): route through the composer AttachImageButton gateway.

  @override
  Future<void> retryAttachment(String chipId) async {}

  @override
  void dismissBanner(String id) {
    if (_engineBanners.remove(id) != null) _refresh();
  }

  void dispose() {
    unawaited(_evSub?.cancel());
    _state.dispose();
  }
}

/// Whether an edit may be submitted. Text alone is the normal case; empty text
/// is allowed only while the message still carries attachments or quotes,
/// which is the reference's rule (an empty edit would rerun the turn for the
/// same answer and spend the user's tokens doing it).
bool editUserCanSubmit(
  String text, {
  required List<Map<String, dynamic>> attachments,
  required List<Map<String, dynamic>> conversationQuotes,
}) =>
    text.trim().isNotEmpty || attachments.isNotEmpty || conversationQuotes.isNotEmpty;

/// The editUserQuery payload.
///
/// [attachments] and [conversationQuotes] are always sent, even empty: on the
/// host an explicit [] means "the user removed them all" while an omitted
/// field means "unchanged". Sending nothing would silently keep an attachment
/// the user deleted in the editor.
Map<String, dynamic> editUserQueryPayload({
  required String rowId,
  required String entityId,
  required String newText,
  required String workspaceMode,
  required List<Map<String, dynamic>> attachments,
  required List<Map<String, dynamic>> conversationQuotes,
}) =>
    {
      // A number, not the projection's string key: the host reads `target.rowId` as a u64
      // (reev-protocol/src/command.rs:227, `Value::is_u64`) and answers proto.invalidPayload for
      // anything else, which is the strip the device showed. Row ids are the projection's own
      // integers, so parsing here is the conversion, not a guess.
      'target': rowTarget(int.parse(rowId), entityId),
      'newText': newText,
      'workspaceMode': workspaceMode,
      'attachments': attachments,
      'conversationQuotes': conversationQuotes,
    };

/// The row the edit affordance may appear on, or null when there is none.
///
/// A batch row is refused here rather than at the render site, so every caller
/// gets the same answer: the newest real user row, unless it is a bot-group
/// batch.
String? editableUserRowIdIn(Map<String, Map<String, dynamic>> raw) {
  final id = newestRealUserRowId(raw);
  if (id == null) return null;
  final row = raw[id];
  if (row == null || isBotGroupBatchRow(row)) return null;
  return id;
}

/// The newest realUser userInput row id, or the newest one in [turnId].
///
/// Only rows the user typed count: the projection also carries background and
/// goal context as user rows, and editing one of those would rewrite a turn the
/// user never wrote.
String? newestRealUserRowId(
  Map<String, Map<String, dynamic>> raw, {
  String? turnId,
}) {
  String? id;
  var best = -1;
  for (final e in raw.entries) {
    final r = e.value;
    if ('${r['kind']}' != 'userInput') continue;
    if ('${r['origin'] ?? 'realUser'}' != 'realUser') continue;
    if (turnId != null && '${r['turnId'] ?? ''}' != turnId) continue;
    final n = int.tryParse(e.key) ?? -1;
    if (n > best) {
      best = n;
      id = e.key;
    }
  }
  return id;
}

/// Stamps the client's first-seen time onto assistant reply rows that carry no
/// `createdAt` of their own.
///
/// The transcript draws a reply's time from `createdAt` (reev_timeline_rows
/// views.dart:107 -> replyTimeLabel, message_rows.dart:460), and the wire never
/// sends one for these rows, so without this the action bar has no timestamp to
/// show on any reply. Pure and idempotent: a row that already has a time keeps
/// it, and [seen] is the host's memory of when each row first appeared.
@visibleForTesting
List<rs.Row> stampReplyTimes(
    List<rs.Row> rows, Map<String, int> seen, int nowMs) {
  return [
    for (final r in rows)
      if ('${r['kind']}' == 'assistantText' && (r['createdAt'] as num?) == null)
        {
          ...r,
          'createdAt':
              seen.putIfAbsent('${r['rowId']}', () => nowMs),
        }
      else
        r,
  ];
}
