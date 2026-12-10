import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart' hide Row;

import 'catalog.dart';
import 'context_breakdown_panel.dart';
import 'context_usage.dart';
import 'flow.dart';
import 'highspeed_surface.dart';
import 'model_menu.dart';
import 'pill_menu.dart';
import 'port.dart';
import 'speech_input.dart';
import 'suggestions.dart';

/// All user-visible strings (localized by the app).
/// The composer's red send-failure line. 'blocked' and the two known causes
/// have their own strings; anything else is the generic line plus the raw
/// technical reason in parentheses (isolated so it stays LTR inside Arabic).
/// Structured context the draft carries as chips, for the slash-command gate.
///
/// The command chip is the command itself, not context: a user who picked
/// /compact from the menu has one chip and no attachment. Everything else -
/// file, skill, subagent, session, plugin - is context the reference refuses to
/// run a visible slash command over (submission.ts:38 @82a618d4,
/// `parseV4VisibleSlashCommand`), and it has to
/// be counted here because the markdown serializer turns each of them into
/// links and words before the flow ever sees the text.
int contextChipCount(ReevComposerController c) =>
    c.chips.where((chip) => chip.kind != ReevChipKind.command).length;

String sendErrorText(ComposerLabels l, String? error, String? detail) {
  switch (error) {
    case 'blocked':
      return l.blocked;
    case 'connection':
      return l.connectionLost;
    case 'noWorkspace':
      return l.noWorkspace;
    case 'noThought':
      return l.chooseThought;
    default:
      final d = detail?.trim();
      return d == null || d.isEmpty ? l.sendFailed : '${l.sendFailed} (\u2066$d\u2069)';
  }
}

/// One catalog string for the composer, with the key as the fallback.
///
/// Every MaterialApp entry point installs the delegates (app/lib/app.dart:108,
/// launch.dart:192, bootstrap.dart:350), so a null catalog means a harness or an
/// embedding mounted [ReevComposerView] bare. That case used to draw English
/// prose, which is invisible inside an Arabic frame and reads as a translation
/// nobody did; the key it wanted is a visible bug in the harness instead. The
/// debug report names the composer and the key and does not throw: an exception
/// on someone else's mount is worse than the key, and the app reaches neither.
String _composerText(
  ReevL10n? l10n,
  String key,
  String Function(ReevL10n l) read,
) {
  if (l10n != null) return read(l10n);
  assert(() {
    debugPrint('ReevComposerView: no ReevL10n above this widget, so "$key" is '
        'drawn as its own key. Install the delegates (ReevL10n.delegate).');
    return true;
  }());
  return key;
}

/// The line under a pending attachment's name: the percentage while the bytes
/// go up, the committing label once they are all there, the host's own reason
/// when it fails. Empty hides the line, which is what a finished upload wants
/// (reference showUploadStatus, ConversationComposer.tsx:2402-2404 @82a618d4).
String _attachmentStatusText(
  AttachmentUpload u,
  ComposerLabels l,
  ReevL10n? l10n,
  String tooLargeText,
) {
  switch (u.status) {
    case UploadStatus.queued:
      return _composerText(
        l10n,
        'chatAttachmentsUploadQueued',
        (l) => l.chatAttachmentsUploadQueued,
      );
    case UploadStatus.uploading:
      if (u.progress >= 1) {
        return _composerText(
          l10n,
          'chatAttachmentsUploadCommitting',
          (l) => l.chatAttachmentsUploadCommitting,
        );
      }
      final pct = '${(u.progress * 100).round()}';
      return _composerText(
        l10n,
        'chatAttachmentsUploadUploading',
        (l) => l.chatAttachmentsUploadUploading(pct),
      );
    case UploadStatus.done:
      return '';
    case UploadStatus.failed:
      if (u.errorKind == 'tooLarge') return tooLargeText;
      final reason = u.error?.trim();
      // A bare error code ("fault.attachment.concurrentLimit") tells the user
      // nothing and is not what the reference shows either; the red chip, the
      // icon and the retry carry that case.
      if (reason == null || reason.isEmpty || !reason.contains(' ')) return '';
      return _composerText(
        l10n,
        'chatAttachmentsUploadFailed',
        (l) => l.chatAttachmentsUploadFailed(reason),
      );
  }
}

/// The line a refused model switch shows: what happened, plus the host's own
/// reason in isolated parentheses (kept LTR inside Arabic), the same shape as a
/// send failure. A host that gives no reason gets no invented one.
String modelRefusedText(ComposerLabels l, String? reasonCode, String? message) {
  final m = message?.trim();
  final r = reasonCode?.trim();
  final detail =
      (m != null && m.isNotEmpty) ? m : (r != null && r.isNotEmpty ? r : null);
  final line =
      detail == null ? l.modelRefused : '${l.modelRefused} (\u2066$detail\u2069)';
  // The whole line is one directional run (FSI...PDI): an English stand-in in
  // an Arabic composer must not read back to front, and an Arabic line keeps
  // its own direction once the real key lands, with the host's reason still
  // isolated inside it.
  return '\u2068$line\u2069';
}

/// Rows 28/29: English stand-ins for the catalog's own Highspeed keys
/// (chatHighspeedOriginalModel, chatHighspeedExpiresAt,
/// chatHighspeedRemainingTime). The host passes the catalog's accessors through
/// [composerLabelsFrom]; these keep a composer that has not been wired yet
/// readable instead of blank.
String _originalModelLine(String model) => 'Original model: $model';

/// English stand-in for the catalog's "voice input failed (code {code})" line,
/// by the same precedent as the labels above it: the app passes the catalog's.
String _speechFailedCodeDefault(String code) => 'Voice input failed (code $code).';
String _expiresAtLine(String time) => 'Expires at $time';
String _remainingLine(String time) => 'Time remaining $time';

class ComposerLabels {
  const ComposerLabels({
    required this.hint,
    required this.send,
    required this.stop,
    required this.attach,
    required this.remove,
    required this.failed,
    required this.model,
    required this.provider,
    required this.thought,
    required this.heldTitle,
    required this.heldClear,
    required this.heldKeep,
    required this.heldCancel,
    required this.heldDescription,
    required this.retry,
    required this.reconnect,
    required this.dismissError,
    required this.sendFailed,
    required this.blocked,
    required this.connectionLost,
    required this.noWorkspace,
    required this.chooseThought,
    required this.chooseLevel,
    required this.titles,
    required this.contextTitle,
    required this.contextDescription,
    required this.contextUsage,
    this.contextCacheHitRate = 'Average cache hit rate',
    this.queueHint,
    this.sendLongPressHint,
    this.sendUnavailable,
    this.mic = 'Dictate',
    this.micStop = 'Stop dictation',
    this.speechFailed = 'Voice input failed.',
    this.speechFailedCode = _speechFailedCodeDefault,
    this.speechNoMatch = 'Nothing was heard. Try again.',
    this.speechPermission = 'Allow microphone access when the system asks.',
    this.speechPermissionBlocked =
        'The microphone is blocked for this app. Allow it in system settings.',
    this.speechNetwork = 'Voice input needs a connection.',
    this.speechLanguage =
        "This language isn't available for voice input. Install its speech pack in system settings.",
    this.speechNoEngine = 'No speech recognizer on this device.',
    this.speechOnDevice =
        "On-device recognition isn't available for this language. Turn it off or install the language pack.",
    this.speechAudio = 'The microphone is busy in another app. Close it and try again.',
    this.speechBusy = 'Voice input is busy. Try again in a moment.',
    this.modelRefused = 'Model switch refused.',
    this.contextSourceLabel = contextBreakdownLabel,
    this.contextBreakdownUnavailable = 'Not counted',
    this.contextBreakdownFailed = 'Could not load the breakdown',
    this.contextBreakdownEstimate =
        'Estimated from the assembled request, not a provider count',
    this.contextProviderCaption =
        'Used in the last request, as counted by the provider (input + cache read + cache write)',
    this.contextEstimateCaption =
        'Estimated after a compaction, not a provider count',
    this.contextNoProviderCount =
        'No provider count yet. Nothing has been measured in this session',
    this.highspeedLabel = 'Highspeed',
    this.highspeedOriginalModel = _originalModelLine,
    this.highspeedExpiresAt = _expiresAtLine,
    this.highspeedRemainingTime = _remainingLine,
  });

  /// Placeholder while a turn runs (old app: "Keep typing to queue ...").
  /// Null keeps [hint].
  final String? queueHint;

  /// What a held press on Send does (report row 37): ours always queues, so
  /// this is `chatFollowupAddToQueue`. The reference feeds the send button's
  /// tooltip from `resolveFollowupModifierTooltip`
  /// (followupModeSettings.ts:70-90 @82a618d4), which picks sendNow or
  /// addToQueue from the follow-up mode; our held press has one meaning.
  final String? sendLongPressHint;

  /// Shown in the field when the session refuses input (report row 48),
  /// the reference's `remote.conversation.sendUnavailable` placeholder.
  final String? sendUnavailable;
  final SuggestionTitles titles;
  final String contextTitle, contextDescription;
  final String Function(String used, int total) contextUsage;
  final String contextCacheHitRate;
  final String hint, send, stop, attach, model, provider, thought;

  /// Whole strings per file name: "Remove {name}" and "{name}, failed".
  final String Function(String name) remove, failed;
  final String heldTitle, heldClear, heldKeep, heldCancel, sendFailed, blocked;

  /// Row 15: the confirmation states how many queued messages the send would
  /// drop, with the count interpolated (ConversationComposer.tsx:3247-3255
  /// @82a618d4). The catalog key is `chat.queue.sendConfirm.description`, an
  /// ICU plural on `count` with all six Arabic categories; the host passes the
  /// generated accessor, so Arabic gets its dual and its many form.
  final String Function(int count) heldDescription;

  /// Row 16: the failure banner's own actions, from the catalog
  /// (chat.error.retry, remote.conversation.reconnect, chat.error.dismiss).
  final String retry, reconnect, dismissError;

  /// Send-failure lines: socket/runtime down (the flow retries when it can
  /// prove nothing was sent) and a draft with no workspace folder.
  final String connectionLost, noWorkspace;

  /// Standing state before a send: the model exposes thinking levels and the
  /// selection has none (reference: submission is refused until one is set).
  final String chooseThought;

  /// Short form of [chooseThought] for the toolbar pill, which has one line.
  final String chooseLevel;

  /// Mic control in the toolbar (label, label while listening) and the one
  /// line a failed dictation shows. The l10n lane owns the real keys; these
  /// English stand-ins keep the composer usable until they land.
  final String mic, micStop, speechFailed;

  /// Actionable failure lines, one per cause the bridge can report: nothing
  /// heard, permission asked for or blocked, no recognizer, on-device missing
  /// for this language, the language pack missing, the service unreachable, the
  /// microphone held by another app, and busy. A single "voice input failed"
  /// for all of them is the defect this set exists to prevent.
  final String speechNoMatch,
      speechPermission,
      speechPermissionBlocked,
      speechNetwork,
      speechLanguage,
      speechNoEngine,
      speechOnDevice,
      speechAudio,
      speechBusy;

  /// The last resort, for a code no family covers: a sentence plus the
  /// recognizer's own number, so an unmapped failure is never just "unknown".
  /// The number is evidence for the person reading it, not the message.
  final String Function(String code) speechFailedCode;

  /// The line a refused model switch shows, before the host's reason. Another
  /// English stand-in like [speechFailed]: the l10n lane owns the real key.
  final String modelRefused;

  /// Name of a context source in the ring's popup, from its wire key
  /// (`system`, `memoryInstructions`, ...). The app passes the catalog's names;
  /// an unknown key still comes back as words, never as the id.
  final String Function(String key) contextSourceLabel;

  /// The ring popup's breakdown words: a source the wire carries no number for,
  /// a fetch that failed, and the caption saying the rows are a local estimate
  /// rather than the provider's count.
  final String contextBreakdownUnavailable,
      contextBreakdownFailed,
      contextBreakdownEstimate;

  /// Where the used/total line comes from, and what the popup says instead of it
  /// before the first response has been counted by the provider.
  final String contextProviderCaption,
      contextEstimateCaption,
      contextNoProviderCount;

  /// Row 28: the toolbar during an accelerated turn. [highspeedLabel] is the
  /// catalog's "Highspeed" word, appended to the card's model the way the
  /// reference builds `${model} HighSpeed` (HighspeedModelIndicator.tsx:24-30).
  /// The three functions are the catalog's lines for the indicator's tooltip,
  /// the countdown's absolute expiry and its remaining time.
  final String highspeedLabel;
  final String Function(String model) highspeedOriginalModel;
  final String Function(String time) highspeedExpiresAt, highspeedRemainingTime;
}

/// ReevComposer wired to reev_state: draft persistence, optimistic send,
/// Stop (button + Esc), `@`/`/` suggestions, provider/model/thought toolbar,
/// attachment strip and the held-queue confirmation.
class ReevComposerView extends ConsumerStatefulWidget {
  const ReevComposerView({
    super.key,
    required this.composerKey,
    required this.labels,
    this.onAttach,
    this.onContentInserted,
    this.focusNode,
    this.accessControl,
    this.header,
    this.cardStyle,
    this.onClientAction,
    this.onSent,
    this.onManageModels,
    this.onReconnect,
    this.onModelMenuOpened,
    this.contextBreakdown,
    this.highspeed,
  });

  /// Fired when the model menu opens. The app refreshes its live model
  /// catalog here, so reasoning levels saved in the model editor appear in
  /// this session instead of after a force-stop.
  final VoidCallback? onModelMenuOpened;

  /// Lazy per-source breakdown for the context ring's popup. Null keeps the
  /// popup as it was: summary and cache row only, and no fetch ever.
  final ContextBreakdownLoad? contextBreakdown;

  /// Rows 28/29: the session's highspeed card, when the host has one. Every
  /// part of the indicator, the countdown and the lock is read off this
  /// controller, so no indicator can appear over a turn the host has not
  /// accelerated. Null (no card state wired) draws the ordinary model pill and
  /// no countdown.
  final HighspeedCardController? highspeed;
  final ComposerKey composerKey;

  /// Opens model/provider settings. Shown as a "Manage models" entry in the
  /// model menu, and as the model control itself while no model is available
  /// (no providers configured), so the picker is never missing.
  final VoidCallback? onManageModels;
  final ComposerLabels labels;

  /// Access-mode selector control (user ruling 7:34), supplied by the owning
  /// surface: an anchored dropdown, not a sheet. Rendered at the start of the
  /// toolbar row when non-null.
  final Widget? accessControl;

  /// Row above the field inside the composer card (project selector).
  final Widget? header;

  /// Flat card override (phone home); null keeps the glass card.
  final ReevComposerCardStyle? cardStyle;

  /// Opens the platform picker; the app then calls
  /// `composerFlowProvider(key).notifier.addAttachment(id, name)`.
  final VoidCallback? onAttach;

  /// Content the keyboard inserts instead of typing: a pasted or dropped image
  /// arrives as bytes plus a mime type, not as a file (reference handlePaste,
  /// useComposerAttachments.ts:854-900 @82a618d4, turns clipboard files into
  /// attachments). Null leaves the field's insertion hook unwired, which is
  /// why a pasted image used to be dropped.
  final ValueChanged<KeyboardInsertedContent>? onContentInserted;
  final FocusNode? focusNode;

  /// Delta-39: invoked with the hub-intercepted client action
  /// ({type: 'openReview'|'openModelPicker', ...}) after a UI-owned slash
  /// command is submitted. Unknown types must be ignored by the handler.
  final void Function(Map<String, dynamic> action)? onClientAction;

  /// Invoked after a submit is ACCEPTED, with the composer's session id
  /// (null when the draft send went out as createSession without a prewarmed
  /// id). Owning surfaces use it for post-send navigation (original mobile:
  /// home opens the new task on first send).
  final void Function(String? sessionId)? onSent;

  /// Row 16: the reference's failure banner offers Reconnect for a connection
  /// failure (ChatErrorBanner.tsx:421-425 @82a618d4,
  /// remote.conversation.reconnect). Null leaves the banner with Retry only.
  final VoidCallback? onReconnect;

  @override
  ConsumerState<ReevComposerView> createState() => _State();
}

class _State extends ConsumerState<ReevComposerView> {
  late final FlowComposerController _c;
  late ComposerSuggestionSource _src;
  StreamSubscription<ComposerInsert>? _bus;
  bool _syncing = false;
  bool _heldDialogOpen = false;
  late ComposerDraftNotifier _draftN;
  FocusNode? _ownedFocus;

  // ---- Voice input ------------------------------------------------------
  // The mic sits in the toolbar beside the context ring and is absent until
  // the device reports dictation as available. Partials stream into the draft
  // through the same path typed text takes (the draft notifier plus
  // [_setControllerText]); a final result leaves the text committed; a failure
  // puts the draft back exactly as it was before the mic was tapped.
  late final SpeechInputGateway _speech;
  StreamSubscription<SpeechEvent>? _speechSub;
  bool _speechAvailable = false;
  bool _listening = false;
  bool _micStarting = false;

  /// Draft text the utterance is appended to.
  String _dictationBase = '';
  String? _speechError;

  /// The last refused model switch, as a line under the card. Null until a host
  /// refuses one; cleared when the next pick is made.
  String? _modelRefusal;

  ComposerKey get _k => widget.composerKey;

  /// Effective field focus node: the host's when supplied, else one owned
  /// here so the turn-end refocus has a stable target.
  FocusNode get _focus => widget.focusNode ?? (_ownedFocus ??= FocusNode());

  bool _focused = false;
  /// Last session model this composer saw, so a session that moves
  /// underneath a draft pick can be noticed (`providerId|modelId`).
  String? _sessionModelSeen;
  void _onFocus() {
    if (_focused != _focus.hasFocus && mounted) {
      setState(() => _focused = _focus.hasFocus);
    }
  }

  /// The card state changed (a draw landed, a card expired): the toolbar reads
  /// it on every build, so a rebuild is all this needs.
  void _onHighspeed() {
    if (mounted) setState(() {});
  }

  HighspeedCardController? _hsListening;

  /// Keeps exactly one listener on whichever controller the host supplies,
  /// including when the session swaps underneath the composer.
  void _syncHighspeedListener() {
    final c = widget.highspeed;
    if (identical(c, _hsListening)) return;
    _hsListening?.removeListener(_onHighspeed);
    _hsListening = c;
    c?.addListener(_onHighspeed);
  }

  @override
  void initState() {
    super.initState();
    _draftN = ref.read(composerDraftProvider(_k.scope).notifier);
    _c = FlowComposerController(
      text: ref.read(composerDraftProvider(_k.scope)).text,
    );
    _c.addListener(_onText);
    _focus.addListener(_onFocus);
    _src = _newSource();
    _bus = ref.read(composerCommandBusProvider).inserts.listen(_onInsert);
    _speech = ref.read(speechInputGatewayProvider);
    unawaited(_probeSpeech());
  }

  ComposerSuggestionSource _newSource() => ComposerSuggestionSource(
    workspacePath: _k.workspace.path,
    port: ref.read(composerPortProvider),
    commands: () =>
        slashCommandsFrom(ref.read(workspaceConfigProvider(_k.workspace))),
    onChanged: () {
      _c.refresh();
      _actionMenu?.markNeedsBuild();
    },
    titles: widget.labels.titles,
    catalog: () => ref.read(mentionCatalogProvider),
  );

  // Original ChatPromptActionMenu: the "+" button opens the ADD menu
  // (Attachments / Goal / Workflow + plugin and file previews) instead of
  // going straight to the file picker.
  OverlayEntry? _actionMenu;
  final GlobalKey _anchorKey = GlobalKey();

  void _toggleActionMenu() {
    if (_actionMenu != null) {
      _closeActionMenu();
    } else {
      _openActionMenu();
    }
  }

  void _closeActionMenu() {
    _actionMenu?.remove();
    _actionMenu = null;
  }

  /// Escape belongs to the "+" menu while it is open (report row 34). Closing
  /// it here, where the overlay is owned, is the only place that can: the
  /// field's binding asks through [ReevComposer.ownsEscape] and this view's own
  /// binding asks directly when focus sits on the "+" button instead.
  bool _menuOwnsEscape() {
    if (_actionMenu == null) return false;
    _closeActionMenu();
    return true;
  }

  void _openActionMenu() {
    final box = _anchorKey.currentContext?.findRenderObject() as RenderBox?;
    if (box == null || !box.hasSize) return;
    final rect = box.localToGlobal(Offset.zero) & box.size;
    // Prime the async file search; results arrive via onChanged ->
    // markNeedsBuild while the menu is open.
    _src.suggestionsFor('@', '');
    _actionMenu = OverlayEntry(
      builder: (context) {
        final size = MediaQuery.sizeOf(context);
        return Stack(
          children: [
            Positioned.fill(
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: _closeActionMenu,
                child: const SizedBox.expand(),
              ),
            ),
            Positioned(
              left: rect.left,
              width: rect.width,
              bottom: size.height - rect.top + 8,
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxHeight: math.min(380, size.height * 0.45),
                ),
                child: _buildActionMenu(context),
              ),
            ),
          ],
        );
      },
    );
    Overlay.of(context).insert(_actionMenu!);
  }

  void _insertQuickCommand(String name) {
    _closeActionMenu();
    _c.insertChip(
        ReevComposerChip(kind: ReevChipKind.command, label: name, id: name));
  }

  void _pickMenuSuggestion(ReevSuggestion s) {
    if (!s.enabled) return;
    _closeActionMenu();
    _c.insertChip(s.chip);
  }

  Widget _buildActionMenu(BuildContext context) {
    final colors = context.colors;
    final l10n = Localizations.of<ReevL10n>(context, ReevL10n);
    final addTitle = _composerText(
      l10n,
      'chatComposerAddSection',
      (l) => l.chatComposerAddSection,
    );
    final searching = _composerText(
      l10n,
      'chatMentionCategoryLoading',
      (l) => l.chatMentionCategoryLoading,
    );
    // Reference: /goal only for a new session's empty draft; /workflow for
    // any empty draft when the CLI catalog carries the command.
    final emptyDraft = _c.text.isEmpty;
    final addRows = <Widget>[
      if (widget.onAttach != null)
        _menuRow(
          context,
          icon: Icons.attach_file,
          label: _composerText(
            l10n,
            'chatComposerAttachment',
            (l) => l.chatComposerAttachment,
          ),
          onTap: () {
            _closeActionMenu();
            widget.onAttach?.call();
          },
        ),
      if (emptyDraft && _k.sessionId == null)
        _menuRow(
          context,
          icon: Icons.track_changes,
          label: _composerText(
            l10n,
            'chatGoalBannerLabel',
            (l) => l.chatGoalBannerLabel,
          ),
          onTap: () => _insertQuickCommand('goal'),
        ),
      if (emptyDraft &&
          _src.commands().any((c) =>
              c.name.toLowerCase() == 'workflow' ||
              (c.path?.toLowerCase() ?? '') == 'workflow'))
        _menuRow(
          context,
          icon: Icons.account_tree_outlined,
          label: _composerText(
            l10n,
            'chatComposerAddWorkflow',
            (l) => l.chatComposerAddWorkflow,
          ),
          onTap: () => _insertQuickCommand('workflow'),
        ),
    ];
    final sugg = _src.suggestionsFor('@', '');
    final plugins = sugg
        .where((s) => s.group == widget.labels.titles.plugins)
        .toList();
    final files =
        sugg.where((s) => s.group == widget.labels.titles.files).toList();
    // Row 43: the reference's add menu carries the same context groups the
    // mention panel does - files and sessions, each with its own empty text
    // (ChatPromptActionMenu.tsx:100-108, 183-195 @82a618d4). We had files only.
    final sessions =
        sugg.where((s) => s.group == widget.labels.titles.sessions).toList();
    final menuRows = (addRows.isEmpty ? 0 : 1 + addRows.length) +
        1 +
        (plugins.isEmpty ? 1 : plugins.length) +
        1 +
        (files.isEmpty ? 1 : files.length) +
        // The reference shows a context group only when it has items (or is
        // loading, or carries an error or notice) - buildVisibleMentionGroups,
        // mentions/mentionSearch.ts:44-54 @82a618d4. An empty sessions list
        // gets no heading and no empty row here.
        (sessions.isEmpty ? 0 : 1 + sessions.length);
    return Material(
      color: colors.card,
      elevation: 8,
      borderRadius: context.shape.lgRadius,
      clipBehavior: Clip.antiAlias,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: ReevLazyShrinkList.builder(
              padding: const EdgeInsetsDirectional.symmetric(
                  vertical: ReevSpacing.s1),
              // Menu rows are at least minTouchTarget tall; the section
              // labels are static and excluded from the overflow estimate.
              minItemExtent: ReevSpacing.minTouchTarget,
              // Section labels and empty rows are real rows too, so the
              // lazy count has to be the item count; counting only the
              // suggestion entries cut the last group off the end.
              lazyCount: menuRows,
              itemCount: menuRows,
              itemBuilder: (context, i) {
                var j = i;
                if (addRows.isNotEmpty) {
                  if (j == 0) return ReevPillListLabel(label: addTitle);
                  j--;
                  if (j < addRows.length) return addRows[j];
                  j -= addRows.length;
                }
                if (j == 0) {
                  return ReevPillListLabel(label: widget.labels.titles.plugins);
                }
                j--;
                if (plugins.isEmpty) {
                  if (j == 0) {
                    return _menuRow(context,
                        icon: Icons.extension_outlined,
                        label: searching,
                        onTap: null);
                  }
                  j--;
                } else {
                  if (j < plugins.length) {
                    final s = plugins[j];
                    return _menuRow(
                      context,
                      icon: Icons.extension_outlined,
                      label: s.chip.label,
                      subtitle: s.subtitle,
                      onTap: () => _pickMenuSuggestion(s),
                    );
                  }
                  j -= plugins.length;
                }
                if (j == 0) {
                  return ReevPillListLabel(label: widget.labels.titles.files);
                }
                j--;
                if (files.isEmpty) {
                  if (j == 0) {
                    return _menuRow(context,
                        icon: Icons.insert_drive_file_outlined,
                        label: searching,
                        onTap: null);
                  }
                  j--;
                } else {
                  if (j < files.length) {
                    final f = files[j];
                    return _menuRow(
                      context,
                      icon: f.chip.id?.endsWith('/') == true
                          ? Icons.folder_outlined
                          : Icons.insert_drive_file_outlined,
                      label: f.chip.label,
                      subtitle: f.subtitle,
                      onTap: () => _pickMenuSuggestion(f),
                    );
                  }
                  j -= files.length;
                }
                if (sessions.isEmpty) {
                  // Unreachable: menuRows counts nothing for an empty group.
                  return const SizedBox.shrink();
                }
                if (j == 0) {
                  return ReevPillListLabel(label: widget.labels.titles.sessions);
                }
                j--;
                final sess = sessions[j];
                return _menuRow(
                  context,
                  icon: Icons.forum_outlined,
                  label: sess.chip.label,
                  subtitle: sess.subtitle,
                  onTap: () => _pickMenuSuggestion(sess),
                );
              },
            ),
          ),
          // Original: the trigger shortcuts + search note sit at the bottom
          // of the action menu, same as under the suggestion popup.
          _menuFooter(context, l10n),
        ],
      ),
    );
  }

  Widget _menuFooter(BuildContext context, ReevL10n? l10n) {
    final colors = context.colors;
    final type = context.typography;
    final muted = reevLegibleText(
      colors.foregroundSubtle,
      colors.background,
      colors.foreground,
    );
    Widget hint(String trigger, String label) => Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 22,
              height: 22,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: colors.hover,
                borderRadius: context.shape.smRadius,
              ),
              // Trigger glyphs are ASCII: pinned LTR inside RTL.
              child: Directionality(
                textDirection: TextDirection.ltr,
                child: Text(trigger,
                    style: type.xs.copyWith(color: colors.foregroundSubtle)),
              ),
            ),
            const SizedBox(width: ReevSpacing.s1),
            Text(label, style: type.sm.copyWith(color: muted)),
          ],
        );
    return Padding(
      padding: const EdgeInsetsDirectional.only(
        start: ReevSpacing.s3,
        end: ReevSpacing.s3,
        top: ReevSpacing.s2,
        bottom: ReevSpacing.s2,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: ReevSpacing.s4,
            runSpacing: ReevSpacing.s1,
            children: [
              hint('@',
                  _composerText(l10n, 'chatComposerContextShortcut',
                      (l) => l.chatComposerContextShortcut)),
              hint('/', _composerText(l10n, 'chatComposerCapabilityShortcut',
                  (l) => l.chatComposerCapabilityShortcut)),
              hint(r'$', _composerText(l10n, 'chatComposerSkillShortcut',
                  (l) => l.chatComposerSkillShortcut)),
            ],
          ),
          const SizedBox(height: ReevSpacing.s1),
          Row(
            children: [
              Icon(Icons.info_outline,
                  size: 14, color: colors.foregroundSubtle),
              const SizedBox(width: ReevSpacing.s1),
              Expanded(
                child: Text(
                  _composerText(l10n, 'chatComposerContextSearchHint',
                      (l) => l.chatComposerContextSearchHint),
                  style: type.xs.copyWith(color: colors.foregroundSubtle),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _menuRow(
    BuildContext context, {
    required IconData icon,
    required String label,
    String? subtitle,
    VoidCallback? onTap,
  }) {
    final colors = context.colors;
    final type = context.typography;
    return Semantics(
      button: true,
      enabled: onTap != null,
      label: label,
      child: InkWell(
        onTap: onTap,
        child: Container(
          constraints:
              const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
          padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s3),
          child: Row(
            children: [
              Icon(icon, size: 18, color: colors.foregroundSubtle),
              const SizedBox(width: ReevSpacing.s2),
              Expanded(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: type.sm.copyWith(color: colors.foreground),
                ),
              ),
              if (subtitle != null)
                Flexible(
                  child: Text(
                    subtitle,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: type.xs.copyWith(color: colors.foregroundSubtle),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  void didUpdateWidget(ReevComposerView old) {
    super.didUpdateWidget(old);
    if (old.composerKey.workspace != _k.workspace) {
      _src.dispose();
      _src = _newSource();
    }
    if (old.composerKey.scope != _k.scope) {
      // The draft swaps scopes: a session still listening must not write its
      // partials into the new one.
      unawaited(_cancelDictation());
      _draftN.flush();
      _draftN = ref.read(composerDraftProvider(_k.scope).notifier);
      _setControllerText(ref.read(composerDraftProvider(_k.scope)).text);
    }
  }

  @override
  void dispose() {
    _bus?.cancel();
    _closeActionMenu();
    _src.dispose();
    _draftN.flush();
    _c.removeListener(_onText);
    _focus.removeListener(_onFocus);
    _c.dispose();
    _ownedFocus?.dispose();
    // Leaving the screen: never leave the recognizer running behind us.
    unawaited(_speechSub?.cancel());
    if (_listening) unawaited(_safeCancel());
    _hsListening?.removeListener(_onHighspeed);
    super.dispose();
  }

  void _onText() {
    if (_syncing) return;
    final t = _c.plainText;
    if (t != ref.read(composerDraftProvider(_k.scope)).text) {
      ref.read(composerDraftProvider(_k.scope).notifier).setText(t);
    }
  }

  void _setControllerText(String t) {
    if (_c.plainText == t) return;
    _syncing = true;
    _c.value = TextEditingValue(
      text: t,
      selection: TextSelection.collapsed(offset: t.length),
    );
    _syncing = false;
  }

  void _onInsert(ComposerInsert i) {
    final n = ref.read(composerDraftProvider(_k.scope).notifier);
    final cur = _c.plainText;
    final prepend = i.mode == 'prepend-if-missing';
    if (prepend && cur.contains(i.text)) return;
    // Insert into what is already in the field. Writing the draft text back
    // over the controller dropped every chip already there: the draft carries
    // the plain serialization, and the chip code units live only in the
    // controller, so a slash command or a suggestion wiped a chip the user had
    // placed. The draft still persists plainText; the controller keeps its own.
    final sel = _c.selection;
    final s = prepend ? 0 : (sel.isValid ? sel.start.clamp(0, _c.text.length) : _c.text.length);
    final e = prepend ? 0 : (sel.isValid ? sel.end.clamp(0, _c.text.length) : _c.text.length);
    final next = _c.text.replaceRange(s, e, i.text);
    _syncing = true;
    _c.value = TextEditingValue(
      text: next,
      selection: TextSelection.collapsed(offset: s + i.text.length),
    );
    _syncing = false;
    n.update((d) => d.copyWith(text: _c.plainText, mention: i.mention));
  }

  // ---- Voice input --------------------------------------------------------

  Future<void> _probeSpeech() async {
    var a = SpeechAvailability.unavailable;
    try {
      a = await _speech.available();
    } catch (_) {
      // A bridge that fails is the same as no bridge: no mic.
    }
    if (!mounted || a.available == _speechAvailable) return;
    setState(() => _speechAvailable = a.available);
  }

  /// BCP-47 tag of the app's own locale: Arabic builds dictate Arabic with no
  /// extra setting, and nothing is hardcoded to English.
  String? _dictationLanguageTag() =>
      dictationLanguageTagOf(Localizations.maybeLocaleOf(context));

  Future<void> _toggleMic() async {
    // A tap while the engine is still starting is not a cancel: the session
    // does not exist yet, and a cancel racing the start could leave the
    // recognizer running with nothing listening to it.
    if (_micStarting) return;
    if (_listening) {
      await _cancelDictation();
    } else {
      await _startDictation();
    }
  }

  Future<void> _startDictation() async {
    if (_micStarting || _listening) return;
    _micStarting = true;
    _dictationBase = _c.plainText;
    _speechError = null;
    try {
      await _speechSub?.cancel();
      _speechSub = _speech.events.listen(_onSpeechEvent);
      if (mounted) setState(() => _listening = true);
      await _speech.listen(languageTag: _dictationLanguageTag());
    } catch (e) {
      // Could not start: the draft was never touched, so only the mic goes
      // back to idle and the error shows once.
      debugPrint('reev/speech listen failed: $e');
      _endDictation(
          error: e is PlatformException
              ? _speechErrorText(e.code, e.message,
                  e.details is Map && e.details['permanent'] == true)
              : _speechErrorText(null, '$e'));
      await _safeCancel();
    } finally {
      _micStarting = false;
    }
  }

  void _onSpeechEvent(SpeechEvent e) {
    switch (e) {
      case SpeechPartial(:final text):
        _applyDictation(text);
      case SpeechFinal(:final text):
        _applyDictation(text);
        _endDictation();
        // The native side ends the session on `final`; the extra stop is a
        // no-op when it already has, and guarantees the recognizer is free.
        unawaited(_safe(_speech.stop));
      case SpeechFailure(:final code, :final message, :final permanent):
        // Back to the pre-dictation draft, error shown once.
        debugPrint('reev/speech error: $code $message');
        _applyDictation('');
        _endDictation(error: _speechErrorText(code, message, permanent));
        unawaited(_safeCancel());
    }
  }

  /// Same path typed text takes: the draft notifier is the source of truth and
  /// the controller is synced from it (see [_onText] and [_onInsert]).
  void _applyDictation(String text) {
    if (!mounted) return;
    final next = '$_dictationBase$text';
    final n = ref.read(composerDraftProvider(_k.scope).notifier);
    if (ref.read(composerDraftProvider(_k.scope)).text != next) n.setText(next);
    _setControllerText(next);
  }

  /// Back to idle. [error] null clears a previous failure line.
  void _endDictation({String? error}) {
    unawaited(_speechSub?.cancel());
    _speechSub = null;
    if (!mounted) return;
    setState(() {
      _listening = false;
      _speechError = error;
    });
  }

  /// Stops the recognizer without touching the draft: what was transcribed so
  /// far stays in the field, where the user can keep or clear it. Called on
  /// the mic again, on send, and when the composer goes away or changes scope.
  Future<void> _cancelDictation() async {
    final was = _listening;
    _endDictation();
    if (was) await _safeCancel();
  }

  Future<void> _safeCancel() => _safe(_speech.cancel);

  Future<void> _safe(Future<void> Function() f) async {
    try {
      await f();
    } catch (_) {
      // The recognizer is already gone or unreachable and the UI is idle:
      // nothing left to do, and a dead bridge must not crash a send.
    }
  }

  /// One sentence per cause, from the codes the Android bridge can send
  /// (ReevSpeechPlugin.kt:16 lists them; :186-202 maps the recognizer's own
  /// integers onto them). A cause with no sentence of its own is the bug this
  /// mapping exists to prevent: the user's report was "Voice input failed.
  /// (unknown)", which told him nothing about whether to grant a permission,
  /// turn off on-device mode or check his connection.
  ///
  /// Codes with no family keep the recognizer's own number rather than the word
  /// unknown: UNKNOWN arrives with "recognizer error 8", and 8 is the evidence
  /// that makes the next report diagnosable. The number is quoted, not explained.
  String _speechErrorText(String? code, [String? message, bool permanent = false]) {
    final l = widget.labels;
    final c = (code ?? '').trim().toUpperCase();
    switch (c) {
      case 'NO_MATCH':
      case 'SPEECH_TIMEOUT':
        return l.speechNoMatch;
      case 'PERMISSION_DENIED':
        return permanent ? l.speechPermissionBlocked : l.speechPermission;
      case 'UNAVAILABLE':
        return l.speechNoEngine;
      case 'ON_DEVICE_UNAVAILABLE':
        return l.speechOnDevice;
      case 'NETWORK':
      case 'NETWORK_TIMEOUT':
      case 'SERVER':
      case 'SERVER_DISCONNECTED':
        return l.speechNetwork;
      case 'LANGUAGE_NOT_SUPPORTED':
      case 'LANGUAGE_UNAVAILABLE':
      case 'CANNOT_CHECK_SUPPORT':
      case 'CANNOT_LISTEN_TO_DOWNLOAD_EVENTS':
        return l.speechLanguage;
      case 'AUDIO':
        return l.speechAudio;
      case 'BUSY':
      case 'TOO_MANY_REQUESTS':
        return l.speechBusy;
    }
    // No family: keep what the bridge said. The recognizer's integer lives in
    // the message, so it is preferred over the code word; with neither, the
    // bare sentence is still better than an empty line.
    final m = message?.trim() ?? '';
    final number = RegExp(r'\d+').firstMatch(m)?.group(0);
    final detail = (number != null && number.isNotEmpty) ? number : c;
    return detail.isEmpty ? l.speechFailed : l.speechFailedCode(detail);
  }

  /// The mic: a fixed 48dp target beside the context ring, sized and coloured
  /// like the toolbar's other controls. Nothing is rendered when the device
  /// cannot dictate, so no dead control ever appears.
  Widget _buildMic(BuildContext context) {
    if (!_speechAvailable) return const SizedBox.shrink();
    final colors = context.colors;
    final l = widget.labels;
    return Semantics(
      button: true,
      toggled: _listening,
      label: _listening ? l.micStop : l.mic,
      onTap: () => unawaited(_toggleMic()),
      excludeSemantics: true,
      child: InkWell(
        key: const ValueKey('composer-mic'),
        onTap: () => unawaited(_toggleMic()),
        borderRadius: context.shape.xlRadius,
        child: SizedBox(
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: Icon(
              _listening ? Icons.stop_circle_outlined : Icons.mic_none,
              // Same glyph size as the toolbar's other action ("+"); the card
              // style owns it, 20 otherwise, like the ring's 18.
              size: widget.cardStyle?.plusSize ?? 20.0,
              color: _listening ? colors.brand : colors.foregroundSubtle,
            ),
          ),
        ),
      ),
    );
  }

  /// Opened by the host through [composerModelMenuProvider] (the model-config
  /// banner's action) as well as by the user tapping the pill.
  final _modelMenuKey = GlobalKey<PopupMenuButtonState<String>>();

  void _pickModel(ModelCatalog catalog, ComposerDraftNotifier draftN, ModelOption m) {
    // Rows 28/29: no pick can arrive here while a card is active. The copy
    // removes the model control rather than refusing a switch - the toolbar
    // renders HighspeedModelIndicator in its place whenever a card is presented
    // (V4ComposerToolbar.tsx:1274-1281 @ REEV archive 2026-12-01, copy
    // c7735821) - and this build gates the pill on the same condition that
    // would have to hold to refuse (`hsCard != null` <=> phase active), so the
    // branch that used to sit here could never run and its string was dead copy.
    // What the draft held before this pick: a rejected switch goes back to
    // exactly that, never to a selection the session does not have.
    final before = draftN.state.modelSelection;
    draftN.selectModel(catalog, m);
    // A new pick retires the last refusal: the line belongs to the tap above it.
    if (_modelRefusal != null) setState(() => _modelRefusal = null);
    final sid = _k.sessionId;
    if (sid == null) return;
    final t = ref.read(composerDraftProvider(_k.scope)).modelSelection?['thought'];
    // A rejected model switch used to leave the pill on a model the session is
    // not on, with nothing said at all. Put the pick back on what the draft
    // held and show the host's own reason: a silent revert reads as a tap that
    // never registered, which is indistinguishable from a broken app.
    // switchModelConfig is a CAS command: the revision is the one this build
    // rendered against, read from the snapshot the composer already has.
    final rev = ref.read(conversationProvider(sid)).snapshot?.revision;
    final pending = commitModelConfig(ref, sid, m,
        thoughtIndex: t is int ? t : null, baseRevision: rev);
    unawaited(pending.then((r) {
      if (!r.rejected || !mounted) return;
      draftN.revertToSession(catalog, before);
      setState(() =>
          _modelRefusal = modelRefusedText(widget.labels, r.reasonCode, r.message));
    }));
  }

  /// Row 16: one action slot, as the reference's banner has. A connection
  /// failure gets Reconnect (it cannot be fixed by sending again); anything
  /// else gets Retry. Both are null when the host offers nothing.
  Widget? _errorAction({
    required String? error,
    required VoidCallback? retry,
    required ComposerLabels l,
  }) {
    final reconnect = widget.onReconnect;
    if (reconnect != null && (error == 'connection' || error == 'offline')) {
      return ReevButton(
        label: l.reconnect,
        size: ReevButtonSize.compact,
        variant: ReevButtonVariant.secondary,
        onPressed: reconnect,
      );
    }
    if (retry == null) return null;
    return ReevButton(
      label: l.retry,
      size: ReevButtonSize.compact,
      variant: ReevButtonVariant.secondary,
      onPressed: retry,
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.labels;
    final draft = ref.watch(composerDraftProvider(_k.scope));
    final uploads = ref.watch(attachmentUploadsProvider(_k.scope));
    final flowState = ref.watch(composerFlowProvider(_k));
    final flow = ref.read(composerFlowProvider(_k).notifier);
    // Row 15: the held-queue confirmation is a modal that states the count,
    // not a strip above the card with a bare title
    // (ConversationComposer.tsx:3227-3295 @82a618d4). Shown after this frame
    // because a dialog cannot open during build.
    final held = flowState.held;
    if (held != null && !_heldDialogOpen) {
      _heldDialogOpen = true;
      WidgetsBinding.instance.addPostFrameCallback((_) async {
        if (!mounted) {
          _heldDialogOpen = false;
          return;
        }
        await showHeldQueueConfirmation(
          context: context,
          held: held,
          flow: flow,
          l: widget.labels,
          markdown: () => serializeComposerMarkdown(_c),
        );
        if (mounted) _heldDialogOpen = false;
      });
    }
    // Delta-39: surface hub-intercepted slash-command actions to the app.
    ref.listen(composerFlowProvider(_k), (prev, next) {
      final a = next.clientAction;
      if (a != null && a != prev?.clientAction) {
        flow.clearClientAction();
        widget.onClientAction?.call(a);
      }
    });
    final catalog = ref.watch(sessionModelCatalogProvider(_k.sessionId));
    // Rows 28/29: one read of the card state, so the indicator, the countdown
    // and the lock all come from the same answer. `active` is the only phase
    // that draws a card: `none`, `drawing` and `expired` all leave the ordinary
    // model pill in place.
    _syncHighspeedListener();
    final hs = widget.highspeed;
    final hsActive = (hs?.phase ?? HighspeedCardPhase.none) == HighspeedCardPhase.active;
    final hsCard = hsActive ? hs?.card : null;
    var hsOriginalModel = '';
    final hsSel = draft.modelSelection;
    if (hsSel != null) {
      final pid = '${hsSel['providerId'] ?? ''}';
      final mid = '${hsSel['modelId'] ?? ''}';
      final known = catalog.models
          .where((m) => m.providerId == pid && m.id == mid)
          .map((m) => m.label)
          .toList();
      hsOriginalModel =
          known.isNotEmpty ? known.first : (mid.isEmpty ? pid : mid);
    }
    final settings = _k.sessionId == null
        ? null
        : ref.watch(conversationProvider(_k.sessionId!)
            .select((s) => s.snapshot?.rest['settings']));
    // Keep the conversation subscribed so canStop / routing stay live.
    if (_k.sessionId != null) {
      ref.watch(conversationProvider(_k.sessionId!));
      // Turn end (canStop true -> false). Emulator finding: text typed right
      // after a reply can die because the field lost focus while the soft
      // keyboard stayed open. Re-focus only when the keyboard is still up —
      // never pop it up unprompted (the reference skips autofocus on mobile).
      ref.listen(
          conversationProvider(_k.sessionId!).select((s) {
            final c = s.snapshot?.rest['control'];
            return c is Map && c['canStop'] == true;
          }), (was, now) {
        if (was == true && !now) {
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (!mounted || _focus.hasFocus) return;
            if (MediaQuery.viewInsetsOf(context).bottom > 0) {
              _focus.requestFocus();
            }
          });
        }
      });
    }
    ref.watch(workspaceConfigProvider(_k.workspace));

    // Draft changed under us (cleared by send, restored on failure, loaded).
    if (draft.text != _c.plainText) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted)
          _setControllerText(ref.read(composerDraftProvider(_k.scope)).text);
      });
    }

    final sel = resolveSelection(
        catalog, draft.modelSelection ?? currentSelectionFromSettings(settings, catalog));

    // The session's model can move without this composer: the model sheet
    // commits on the session and writes no draft, and another client can
    // switch it too. The send reads the draft first (flow.dart,
    // _effectiveSelection), so a pick left here would win the next send and
    // silently undo that change. Adopt the session's selection when it moves.
    final sessionModel = sessionModelKey(settings);
    if (sessionModel != null) {
      final was = _sessionModelSeen;
      _sessionModelSeen = sessionModel;
      if (was != null && was != sessionModel) {
        final held = draft.modelSelection;
        final holding =
            held == null ? null : '${held['providerId']}|${held['modelId']}';
        if (holding != sessionModel) {
          final next = currentSelectionFromSettings(settings, catalog);
          if (next != null) {
            WidgetsBinding.instance.addPostFrameCallback((_) {
              if (!mounted) return;
              ref
                  .read(composerDraftProvider(_k.scope).notifier)
                  .adoptSessionSelection(next);
            });
          }
        }
      }
    }
    final draftN = ref.read(composerDraftProvider(_k.scope).notifier);
    final usage = _k.sessionId == null
        ? null
        : ref.watch(
            taskRuntimeProvider(
              TaskKey(_k.workspace, _k.sessionId!),
            ).select((r) => r.usage),
          );
    final items = <Widget>[
      // Mic + ring travel as one fixed-size pair, right where the ring sits: the
      // model and thought pills absorb the width around it, so the send circle
      // keeps its place and the row never grows a second line.
      //
      // Row 51: while a highspeed card is active the ring is not drawn at all
      // (V4ComposerToolbar.tsx:1303-1315, `{!modelLocked ? <ChatContextUsage/> :
      // null}`, commented there so the ring does not flash before the card takes
      // the model slot). The mic keeps its place and the pills absorb the gap,
      // which is what they already do around the ring.
      Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Builder(builder: (ctx) {
            // Row 30: the reference offers the compression command in this
            // popup (contextUsage.tsx:237 getContextCompressionCommand ->
            // "/compact", :280-281 onSendCompressionCommand, disabled while a
            // send is in flight). Ours made the user type it by hand.
            final popupL10n = Localizations.of<ReevL10n>(ctx, ReevL10n);
            // Row 51: the card owns the toolbar's model slot for its duration, so
            // a context ring beside a locked model would read as a second live
            // control. Nothing is measured differently; it is not drawn.
            if (hsActive) return const SizedBox.shrink();
            return ComposerContextUsage(
              usage: usage,
              title: l.contextTitle,
              description: l.contextDescription,
              semanticLabel: l.contextUsage,
              cacheHitRateTitle: l.contextCacheHitRate,
              contextBreakdown: widget.contextBreakdown,
              breakdownUnavailableLabel: l.contextBreakdownUnavailable,
              breakdownFailedLabel: l.contextBreakdownFailed,
              breakdownEstimateLabel: l.contextBreakdownEstimate,
              providerCaption: l.contextProviderCaption,
              estimateCaption: l.contextEstimateCaption,
              noProviderCountLabel: l.contextNoProviderCount,
              showEmpty: widget.cardStyle?.compactModelGlyph == true,
              compressLabel: popupL10n?.chatContextUsageCompress,
              compressDescription: popupL10n
                  ?.chatContextUsageCompressDescription('/compact'),
              onCompress: flowState.submitting
                  ? null
                  : () => unawaited(flow.submit(
                        commandText: '/compact',
                        delivery: Delivery.startNow,
                      )),
            );
          }),
          _buildMic(context),
        ],
      ),
      if (hsCard != null)
        HighspeedModelIndicator(
          model: hsCard.model,
          label: l.highspeedLabel,
          originalModelLabel: l.highspeedOriginalModel(hsOriginalModel),
        )
      else if (sel != null)
        Builder(
          builder: (_) {
            final multi = catalog.providers.length > 1;
            String prov(String id) =>
                catalog.providers.firstWhere((p) => p.id == id).label;
            final cur = catalog
                .modelsOf(sel.providerId)
                .firstWhere((m) => m.id == sel.modelId);
            final all = [
              for (final p in catalog.providers) ...catalog.modelsOf(p.id),
            ];
            const manageValue = '__manage_models__';
            final menuL10n = Localizations.of<ReevL10n>(context, ReevL10n);
            final manageLabel = menuL10n?.chatToolbarModelManageModels;
            // Provider groups, like the reference menu. The thinking level is
            // its own pill beside this one, never a row in this menu.
            final st = widget.cardStyle;
            // The banner's action opens this menu, so the host needs a handle.
            ref.read(composerModelMenuProvider(_k)).open = () {
              final st = _modelMenuKey.currentState;
              if (st != null) st.showButtonMenu();
            };
            return ComposerPillMenu<String>(
              menuKey: _modelMenuKey,
              onOpened: () {
                widget.onModelMenuOpened?.call();
                // Re-register: the menu may have opened from the host while
                // the pill was rebuilt.
                ref.read(composerModelMenuProvider(_k)).open = () {
                  final st = _modelMenuKey.currentState;
                  if (st != null) st.showButtonMenu();
                };
              },
              semanticLabel: l.model,
              selected: '${sel.providerId}|${sel.modelId}',
              triggerLabel: cur.label,
              labelStyle: st?.toolbarFontSize == null
                  ? null
                  : Theme.of(context).textTheme.bodyMedium?.copyWith(
                      fontSize: st!.toolbarFontSize,
                      color: st.toolbarTextColor),
              chevronSize: st?.toolbarFontSize == null ? 18 : 16,
              // Reference (useComposerToolbarFit): collapse is pure geometry, never
              // focus. Typing must not change the pill.
              collapsed: st?.compactModelGlyph == true,
              collapsedColor: st?.toolbarDimColor,
              // Two levels: providers first, then that provider's models under
              // a back row. "Manage models" stays pinned at the bottom of both.
              drillDown: true,
              // Row 17: with many models the reference filters by typing
              // (ComposerModelMenu.tsx:225-290 @82a618d4). Catalog strings, so
              // Arabic gets its own placeholder and empty line.
              searchHint: menuL10n?.chatToolbarModelSearchPlaceholder,
              searchEmptyText: menuL10n?.chatToolbarModelEmpty,
              // The reference namespaces this chat.toolbar.model.clearSearch;
              // the sentence is the same sentence, and two keys with identical
              // English and identical Arabic are two places to translate and
              // two places to get wrong. Split them if they ever diverge.
              searchClearLabel: menuL10n?.settingsSearchClear,
              footer: widget.onManageModels != null && manageLabel != null
                  ? ReevOption(value: manageValue, label: manageLabel)
                  : null,
              sections: [
                for (final p in catalog.providers)
                  if (catalog.modelsOf(p.id).isNotEmpty)
                    ReevOptionSection(
                      label: multi ? prov(p.id) : null,
                      options: [
                        for (final m in catalog.modelsOf(p.id))
                          ReevOption(
                            value: '${m.providerId}|${m.id}',
                            label: m.label,
                          ),
                      ],
                    ),
              ],
              onSelected: (v) {
                if (v == manageValue) {
                  widget.onManageModels?.call();
                } else {
                  _pickModel(catalog, draftN,
                      all.firstWhere((m) => '${m.providerId}|${m.id}' == v));
                }
              },
            );
          },
        ),
      if (hsActive && hs != null)
        HighspeedCountdown(
          controller: hs,
          expiresAtLabel: l.highspeedExpiresAt,
          remainingLabel: l.highspeedRemainingTime,
        ),
      if (sel == null && widget.onManageModels != null)
        Builder(
          builder: (ctx) {
            final label = Localizations.of<ReevL10n>(ctx, ReevL10n)
                    ?.chatToolbarModelManageModels ??
                l.model;
            // No Semantics label: the Text below already carries it, and a
            // label on top made the node read "Model\nModel".
            return Semantics(
              button: true,
              child: InkWell(
                key: const ValueKey('composer.manageModels'),
                borderRadius: ctx.shape.lgRadius,
                onTap: widget.onManageModels,
                child: Container(
                  constraints: const BoxConstraints(minHeight: 48),
                  padding: const EdgeInsetsDirectional.symmetric(horizontal: 8),
                  alignment: AlignmentDirectional.centerStart,
                  child: Row(mainAxisSize: MainAxisSize.min, children: [
                    Flexible(
                      child: Text(
                        label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: ctx.typography.sm.copyWith(
                            color: widget.cardStyle?.toolbarTextColor ??
                                ctx.colors.foreground,
                            fontSize: widget.cardStyle?.toolbarFontSize),
                      ),
                    ),
                    if (widget.cardStyle != null)
                      Icon(Icons.expand_more,
                          size: 16,
                          color: widget.cardStyle?.toolbarDimColor ??
                              ctx.colors.foregroundSubtle),
                  ]),
                ),
              ),
            );
          },
        ),
      if (sel != null)
        Builder(
          builder: (pillCtx) {
            final m = catalog
                .modelsOf(sel.providerId)
                .firstWhere((m) => m.id == sel.modelId);
            // Own pill beside the model pill, also on the home card (the
            // reference's separate effort control).
            if (m.thoughtLevels.isEmpty) {
              return const SizedBox.shrink();
            }
            final cs = widget.cardStyle;
            // One word table for both surfaces: the pill and the picker's row
            // name a level the same way (reference thoughtLevelLabels.ts).
            final levelL10n = Localizations.of<ReevL10n>(context, ReevL10n);
            // The row decides whether there is room for the word; the pill
            // draws the word or its glyph from that, never from its own width.
            final compact = _EffortCompact.of(pillCtx);
            return ComposerPillMenu<int?>(
              semanticLabel: l.thought,
              compact: compact,
              // Row 39: a model with a single level has nothing to switch, so
              // the pill draws its label with no chevron and opens no menu.
              // Reference ThoughtLevelCycleControl.tsx:112-125, :214-243
              // @82a618d4: `isFixedThoughtLevel = entries.length === 1 &&
              // currentValueIsValid`, rendered as a plain span with
              // `data-thought-level-fixed`. Its own comment says a one-entry
              // model must not keep rendering a Select with an arrow.
              fixed: m.thoughtLevels.length == 1 && sel.thoughtIndex == 0,
              selected: sel.thoughtIndex,
              // No level chosen yet: the pill says so instead of pretending the
              // first level is picked (reference currentValue "").
              triggerLabel: sel.thoughtIndex == null ? l.chooseLevel : null,
              labelStyle: cs?.toolbarFontSize == null
                  ? null
                  : Theme.of(context).textTheme.bodyMedium?.copyWith(
                      fontSize: cs!.toolbarFontSize,
                      color: cs.toolbarDimColor ?? cs.toolbarTextColor),
              chevronSize: cs?.toolbarFontSize == null ? 18 : 16,
              options: [
                for (var i = 0; i < m.thoughtLevels.length; i++)
                  ReevOption<int?>(
                      value: i,
                      label: thoughtLevelWord(
                          levelL10n,
                          i < m.thoughtValues.length
                              ? m.thoughtValues[i]
                              : m.thoughtLevels[i],
                          m.thoughtLevels[i])),
              ],
              onSelected: (i) {
                if (i == null) {
                  return;
                }
                // What the draft held before this tap: a rejected write goes
                // back to exactly that, never to an invented level.
                final before = draftN.state.modelSelection;
                draftN.selectThought(sel, i);
                if (_modelRefusal != null) setState(() => _modelRefusal = null);
                final sid = _k.sessionId;
                if (sid != null) {
                  // A rejected level write used to be invisible: the pill kept showing a level the
                  // session did not have. Only a real rejection puts the draft back and says why,
                  // and the CAS revision is the one this build rendered against.
                  final snap = ref.read(conversationProvider(sid)).snapshot;
                  final rev = snap?.revision;
                  final pending = commitModelConfig(ref, sid, m,
                      thoughtIndex: i, baseRevision: rev);
                  unawaited(pending.then((r) {
                    if (!r.rejected) return;
                    draftN.revertToSession(catalog, before);
                    if (mounted) {
                      setState(() => _modelRefusal =
                          modelRefusedText(widget.labels, r.reasonCode, r.message));
                    }
                  }));
                }
              },
            );
          },
        ),
    ];
    // One compact row: ring (fixed) | model (3) | thought (2); long names
    // ellipsize inside their pill instead of wrapping to a second row.
    final toolbar = <Widget>[
      if (widget.cardStyle?.compactModelGlyph == true)
        // Old-app conversation toolbar: [shield] ...... [ring] [cube|bar].
        Row(
          children: [
            if (widget.accessControl != null) widget.accessControl!,
            Expanded(
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  alignment: AlignmentDirectional.centerEnd,
                  child: Row(mainAxisSize: MainAxisSize.min, children: [
                    for (final w in items)
                      if (!(w is SizedBox && w.width == 0 && w.height == 0)) w,
                  ]),
                ),
              ),
            ),
          ],
        )
      else if (widget.cardStyle?.toolbarFontSize != null)
        Row(
          children: [
            if (widget.accessControl != null) widget.accessControl!,
            Expanded(
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  // The context ring and mic (items[0]) keep their size.
                  if (items.isNotEmpty && items[0] is! SizedBox)
                    ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 220),
                        child: items[0]),
                  if (sel != null)
                    // The reference's collapse ladder (useComposerToolbarFit.ts):
                    // on a narrow phone the effort control gives up its word
                    // first, and the model name - the one thing that says which
                    // model the user is on - is cut only when even that does
                    // not fit. Measured against the room the row has left on
                    // every layout pass, so the word comes back when the row
                    // widens; the reference re-measures after each collapse for
                    // the same reason.
                    Flexible(
                      child: LayoutBuilder(builder: (context, c) {
                        final st = widget.cardStyle;
                        final em = catalog
                            .modelsOf(sel.providerId)
                            .firstWhere((x) => x.id == sel.modelId);
                        final idx = sel.thoughtIndex;
                        final levelText = idx == null
                            ? l.chooseLevel
                            : thoughtLevelWord(
                                Localizations.of<ReevL10n>(context, ReevL10n),
                                idx < em.thoughtValues.length
                                    ? em.thoughtValues[idx]
                                    : em.thoughtLevels[idx],
                                em.thoughtLevels[idx]);
                        final labelStyle = Theme.of(context)
                            .textTheme
                            .bodyMedium
                            ?.copyWith(fontSize: st?.toolbarFontSize);
                        final chevron = st?.toolbarFontSize == null ? 18.0 : 16.0;
                        final fits = pillTriggerWidth(context, em.label,
                                    chevronSize: chevron, labelStyle: labelStyle) +
                                pillTriggerWidth(context, levelText,
                                    chevronSize: chevron, labelStyle: labelStyle) +
                                ReevSpacing.s2 <=
                            c.maxWidth;
                        return _EffortCompact(
                          value: !fits,
                          child: Row(mainAxisSize: MainAxisSize.min, children: [
                            // Last resort: a name longer than the whole row
                            // ellipsizes rather than pushing the send button
                            // off the card.
                            Flexible(
                              child: ConstrainedBox(
                                  constraints: const BoxConstraints(maxWidth: 220),
                                  child: items[1]),
                            ),
                            if (items.length > 2 && items[2] is! SizedBox)
                              ConstrainedBox(
                                  constraints: const BoxConstraints(maxWidth: 220),
                                  child: items[2]),
                          ]),
                        );
                      }),
                    )
                  else
                    // No model selected yet: whatever else the row holds
                    // (a "Manage models" entry on a fresh install) keeps its
                    // own width.
                    for (var i = 1; i < items.length; i++)
                      if (items[i] is! SizedBox)
                        Flexible(
                          child: ConstrainedBox(
                              constraints: const BoxConstraints(maxWidth: 220),
                              child: items[i]),
                        ),
                ]),
              ),
            ),
          ],
        )
      else
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (widget.accessControl != null) widget.accessControl!,
            items[0],
            if (sel != null)
              // The reference's collapse ladder (useComposerToolbarFit.ts):
              // the effort control gives up its word first and only then may a
              // model name be cut, because the name is what tells the user
              // which model they are on. The pair is measured against the room
              // the row has left on every layout pass, so it takes its word
              // back as soon as the row widens - the reference re-measures
              // after each collapse for the same reason.
              Flexible(
                child: LayoutBuilder(builder: (context, c) {
                  final em = catalog
                      .modelsOf(sel.providerId)
                      .firstWhere((x) => x.id == sel.modelId);
                  final idx = sel.thoughtIndex;
                  final levelText = idx == null
                      ? l.chooseLevel
                      : thoughtLevelWord(
                          Localizations.of<ReevL10n>(context, ReevL10n),
                          idx < em.thoughtValues.length
                              ? em.thoughtValues[idx]
                              : em.thoughtLevels[idx],
                          em.thoughtLevels[idx]);
                  final fits = pillTriggerWidth(context, em.label) +
                          pillTriggerWidth(context, levelText) +
                          ReevSpacing.s2 <=
                      c.maxWidth;
                  return _EffortCompact(
                    value: !fits,
                    child: Row(mainAxisSize: MainAxisSize.min, children: [
                      // Last resort, after the effort word is gone: a name
                      // longer than the whole row ellipsizes rather than
                      // pushing the send button off the card.
                      Flexible(child: items[1]),
                      if (items.length > 2 && items[2] is! SizedBox) items[2],
                    ]),
                  );
                }),
              )
            else
              for (var i = 1; i < items.length; i++)
                if (items[i] is! SizedBox)
                  Flexible(
                    child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 220),
                        child: items[i]),
                  ),
          ],
        ),
    ];

    // Attachments live OUTSIDE/above the composer card in one horizontal
    // strip (user ruling): the composer itself keeps its natural size.
    final l10n = Localizations.of<ReevL10n>(context, ReevL10n);
    final tooLargeText = _composerText(
      l10n,
      'composerAttachmentTooLarge',
      (l) => l.composerAttachmentTooLarge,
    );
    String? statusOf(AttachmentUpload u) {
      final s = _attachmentStatusText(u, l, l10n, tooLargeText);
      return s.isEmpty ? null : s;
    }
    // Quoted passages sit in the same outside-the-card row as attachments:
    // the field keeps its size and the chips scroll sideways.
    final quoteStrip = flow.quotes.isEmpty
        ? null
        : ReevQuoteStrip(
            removeLabelFor: l.remove,
            onRemove: (q) => flow.removeQuote(q.id),
            quotes: [
              for (final q in flow.quotes) ReevQuote(id: q.id, label: q.text),
            ],
          );
    final strip = uploads.isEmpty
        ? null
        : ReevAttachmentStrip(
            compact: true,
            removeLabelFor: l.remove,
            failedLabelFor: (name) => l.failed(name),
            onRemove: (a) => flow.removeAttachment(a.id),
            attachments: [
              for (final u in uploads)
                ReevAttachment(
                  id: u.id,
                  name: u.name,
                  // The picked bytes are in the app's registry, so an attached
                  // photo shows as the picture rather than a generic icon
                  // (reference ConversationComposer.tsx:2406-2425 @82a618d4
                  // renders the picked image inside the chip).
                  image: flow.previewFor(u.id),
                  isImage: RegExp(
                    r'\.(png|jpe?g|gif|webp)$',
                    caseSensitive: false,
                  ).hasMatch(u.name),
                  uploading:
                      u.status == UploadStatus.queued ||
                      u.status == UploadStatus.uploading,
                  // Bytes are all up; the host is committing them (reference
                  // `committing`, useComposerAttachments.ts:419-420 @82a618d4).
                  committing:
                      u.status == UploadStatus.uploading && u.progress >= 1,
                  failed: u.status == UploadStatus.failed,
                  statusLabel: statusOf(u),
                  // A failed chip offers its own retry: the failure had
                  // nowhere to go before, and re-picking the file by hand was
                  // the only way out (reference retryAttachment,
                  // ConversationComposer.tsx:2504-2520 @82a618d4).
                  onRetry: u.status == UploadStatus.failed
                      ? () => unawaited(flow.retryAttachment(u.id))
                      : null,
                  retryLabel: _composerText(
                    l10n,
                    'chatAttachmentsUploadRetry',
                    (l) => l.chatAttachmentsUploadRetry,
                  ),
                ),
            ],
          );

    final showStop = flow.showStop;
    void sendDraft(Delivery delivery) {
          // A sent message must not leave the recognizer listening behind
          // it; the draft is read right after, so cancel first.
          unawaited(_cancelDictation());
          unawaited(flow
              .submit(
                text: serializeComposerMarkdown(_c),
                // Every chip that is not the command itself is structured
                // context: the slash gate needs their number, and by the time
                // the markdown reaches the flow they are just links and words.
                contextAttachmentCount: contextChipCount(_c),
                // Mid-turn steering: a live turn takes the message as
                // guidance (Ahmed: guide is the default, matching the
                // reference); an idle session starts a fresh turn. The
                // predicate is canStop, not showStop: showStop is false
                // whenever the draft has content, which is every send.
                delivery: delivery,
                // Rows 28/29: the card's draw happens inside the send, so the
                // controller the host handed this view is what makes an
                // accelerated turn reachable at all.
                highspeed: widget.highspeed,
              )
              .then((r) {
            if (r == SubmitResult.sent) {
              // Adopt the canonical session id when the hub promoted a
              // draft (else the opened task keeps the draft id and
              // stop/mailbox commands 404 engine-side).
              final key = widget.composerKey.sessionId;
              final resolved = ref.read(composerFlowProvider(_k)).createdSessionId ??
                  (key == null
                      ? null
                      : resolveSessionId(ref.read(sessionIdAliasesProvider), key));
              widget.onSent?.call(resolved);
            }
          }));
            }
    // Mid-turn steering is the default (guide). The predicate is canStop,
    // not showStop: showStop is false whenever the draft has content, which
    // is every send.
    final VoidCallback? sendAction = flow.canSend
        ? () => sendDraft(
              flow.session.canStop ? Delivery.guide : Delivery.startNow,
            )
        : null;
    // Held press while a turn runs: queue this one message instead of
    // steering the running turn, and leave the persisted setting alone.
    final VoidCallback? sendInverted = flow.canSend && flow.session.canStop
        ? () => sendDraft(Delivery.queue)
        : null;
    // Row 48: a session that refuses input says so and stops taking text.
    // Reference ConversationComposer.tsx:3149-3156 @82a618d4 disables the field
    // and the submit for `mode === "reject"`, and :3144-3148 puts
    // remote.conversation.sendUnavailable in the placeholder. Ours only dimmed
    // the send circle and left the field editable with no reason on screen.
    final rejectsInput =
        flow.session.hasSnapshot && flow.session.routingMode == 'reject';
    final composer = ReevComposer(
      controller: _c,
      focusNode: _focus,
      // Sent prompts, oldest first, for Up/Down recall. Read from the persisted
      // store the reference keeps per session (promptHistoryStorage.ts
      // @82a618d4) so recall survives a restart, not only the composer's life;
      // the field remembers its own sends on top of this.
      promptHistory: ref
          .read(promptHistoryProvider)
          .read(promptHistoryScope(widget.composerKey)),
      hint: rejectsInput && l.sendUnavailable != null
          ? l.sendUnavailable!
          : (flow.session.canStop && l.queueHint != null)
              ? l.queueHint!
              : l.hint,
      readOnly: rejectsInput,
      sendLabel: l.send,
      stopLabel: l.stop,
      attachLabel: l.attach,
      running: showStop,
      // The reference's allowSubmitWhenEmpty (v4/ConversationComposer.tsx:
      // 3157-3166): a draft with an upload, a mention or a code comment is
      // sendable with no text, so the send circle stays live for an
      // attachment-only message.
      allowSubmitWhenEmpty: flow.hasDraftToSubmit,
      onSend: sendAction,
      onSendLongPress: sendInverted,
      sendLongPressHint: l.sendLongPressHint,
      onStop: showStop ? () => unawaited(flow.stop()) : null,
      // The "+" menu lives out here (an OverlayEntry above the whole view), so
      // the field's own Escape binding cannot see it: it asks (report row 34).
      ownsEscape: _menuOwnsEscape,
      // "+" opens the ADD action menu (original ChatPromptActionMenu);
      // the menu's Attachments row calls widget.onAttach.
      onAttach: _toggleActionMenu,
      onContentInserted: widget.onContentInserted,
      suggestionsFor: _src.suggestionsFor,
      toolbar: toolbar,
      header: widget.header,
      cardStyle: widget.cardStyle,
      // Row 44: the card's border follows focus, like the reference's
      // `focus-within` rule. `_focused` used to be written and never read, so
      // the composer had no focus affordance at all.
      focused: _focused,
      sending: flowState.submitting,
      // Trigger hints + search note under the suggestion popup (original
      // composer shortcuts row), from the canonical l10n catalog. With no
      // delegate above, _composerText names the key rather than drawing English.
      footerHints: [
        ReevSuggestionHint(
            trigger: '@',
            label: _composerText(l10n, 'chatComposerContextShortcut',
                (l) => l.chatComposerContextShortcut)),
        ReevSuggestionHint(
            trigger: '/',
            label: _composerText(l10n, 'chatComposerCapabilityShortcut',
                (l) => l.chatComposerCapabilityShortcut)),
        ReevSuggestionHint(
            trigger: r'$',
            label: _composerText(l10n, 'chatComposerSkillShortcut',
                (l) => l.chatComposerSkillShortcut)),
      ],
      footerNote: _composerText(l10n, 'chatComposerContextSearchHint',
          (l) => l.chatComposerContextSearchHint),
    );

    final anchored = KeyedSubtree(key: _anchorKey, child: composer);
    return CallbackShortcuts(
      bindings: {
        // Esc stops generation (not while a dialog/suggestion owns Escape).
        const SingleActivator(LogicalKeyboardKey.escape): () {
          // The "+" menu is an OverlayEntry, not a route, so it cannot take
          // Escape itself: without this the press both left the menu open and
          // stopped the turn underneath it (report row 34). The reference
          // gives menus and dialogs Escape first (v4/composer/escapeStop.ts:
          // 2-23, SessionPane.tsx:5622-5624 keeps its listener in the bubble
          // phase), so a menu that is open consumes the press.
          if (_menuOwnsEscape()) {
            return;
          }
          if (flow.showStop && ModalRoute.of(context)?.isCurrent != false)
            unawaited(flow.stop());
        },
      },
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // A failed send is a banner block above the card, not a red line:
          // the reference renders ChatErrorBanner there, so the reason gets a
          // surface, an icon and its own retry instead of one string
          // (ConversationComposer.tsx:2940-2968 @82a618d4).
          if (flowState.error != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: ReevBanner(
                key: const ValueKey('composer-error'),
                kind: ReevBannerKind.destructive,
                message: sendErrorText(l, flowState.error, flowState.errorDetail),
                // Row 16: the reference lets the user dismiss the failure
                // (ChatErrorBanner.tsx:435-444, chat.error.dismiss), and for a
                // connection failure it offers Reconnect instead of Retry
                // (ChatErrorBanner.tsx:421-432, remote.conversation.reconnect).
                onDismiss: flow.dismissError,
                dismissTooltip: l.dismissError,
                action: _errorAction(
                  error: flowState.error,
                  retry: sendAction,
                  l: l,
                ),
              ),
            ),
          // A refused model switch: the pill went back, and this says why, in
          // the host's own words. Silence here reads as a tap the app ignored.
          if (_modelRefusal != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: Text(
                _modelRefusal!,
                key: const ValueKey('composer-model-error'),
                style: context.typography.sm.copyWith(
                  color: context.colors.destructive,
                ),
              ),
            ),
          // One dictation failure, shown once: the draft is untouched and the
          // line clears on the next listen or send.
          if (_speechError != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: Text(
                _speechError!,
                key: const ValueKey('composer-speech-error'),
                style: context.typography.sm.copyWith(
                  color: context.colors.destructive,
                ),
              ),
            ),
          if (quoteStrip != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: quoteStrip,
            ),
          if (strip != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: strip,
            ),
          anchored,
        ],
      ),
    );
  }
}

/// Row 15: asks the held-queue question the way the reference does - a modal
/// whose description carries the count, with the destructive clear and the
/// keep action (ConversationComposer.tsx:3227-3295 @82a618d4). The third
/// action is the close affordance: the reference uses an X in the corner, and
/// this dialog surface has no icon button, so Cancel carries the same job.
Future<void> showHeldQueueConfirmation({
  required BuildContext context,
  required HeldConfirmation held,
  required ComposerFlow flow,
  required ComposerLabels l,
  required String Function() markdown,
}) async {
  final choice = await showReevDialog<HeldDisposition>(
    context: context,
    builder: (ctx) => ReevDialog(
      semanticLabel: l.heldTitle,
      title: Text(l.heldTitle),
      content: Text(
        l.heldDescription(held.queueItemIds.length),
        key: const ValueKey('composer-held'),
      ),
      actions: [
        ReevButton(
          label: l.heldClear,
          variant: ReevButtonVariant.destructive,
          onPressed: () =>
              Navigator.of(ctx).pop(HeldDisposition.clearQueueAndSend),
        ),
        ReevButton(
          label: l.heldKeep,
          variant: ReevButtonVariant.secondary,
          onPressed: () =>
              Navigator.of(ctx).pop(HeldDisposition.keepQueueAndSend),
        ),
        ReevButton(
          label: l.heldCancel,
          variant: ReevButtonVariant.ghost,
          onPressed: () => Navigator.of(ctx).pop(),
        ),
      ],
    ),
  );
  if (choice == null) {
    flow.dismissHeld();
    return;
  }
  await flow.confirmHeld(choice, text: markdown());
}

/// Whether the row has room for the effort control's word. The row measures
/// and sets it; the pill reads it. Kept out of the pill so the decision lives
/// in one place (the row) instead of each control guessing at its own width.
class _EffortCompact extends InheritedWidget {
  const _EffortCompact({required this.value, required super.child});

  final bool value;

  static bool of(BuildContext context) => context
          .dependOnInheritedWidgetOfExactType<_EffortCompact>()
          ?.value ??
      false;

  @override
  bool updateShouldNotify(_EffortCompact old) => old.value != value;
}
