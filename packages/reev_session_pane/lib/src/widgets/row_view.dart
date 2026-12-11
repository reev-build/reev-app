/// Where the pane's own row is still the production row.
///
/// The app draws the transcript through a host rowBuilder, so it would be easy
/// to read this file as test-only scaffolding. It is not. The split production
/// runs is: a row with a wire payload goes to the shipped row
/// (reev_timeline_rows' ReevConversationRowView); a row the controller invents
/// has no payload, the host builder answers null, and the pane's own row here
/// draws it.
///
/// Three places implement that split, and none of them is optional:
///
/// - state_session_controller.dart:2155 (app) synthesizes the rows with no wire
///   twin: the workedFor group (`worked:<turn>`), queued input, workflow runs.
/// - session_screen.dart:750-752 (app) returns null from the rowBuilder when the
///   row has no raw payload.
/// - this file: :173 `rc.rowBuilder?.call(...) ?? def` draws the fallback, and
///   :815-830 composes a worked group and hands each item back to the host
///   builder, so a group's shell is the pane's while its leaves are the
///   shipped row.
///
/// So the pane owns the invented rows and the group shell; the shipped row owns
/// everything that came off the wire. Deleting this file deletes the row those
/// three call sites depend on.
library;

import 'dart:async';
import 'dart:convert';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import '../interfaces/controller.dart';
import '../l10n/strings.dart';
import '../logic/gen_ui_contract.dart';
import '../logic/gen_ui_references.dart';
import '../model/rows.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevUnreadableRow;
import 'bidi.dart';
import 'thought_row.dart';
import '../screens/screen_strings.dart';
import 'cua_group.dart';
import 'gen_ui_card.dart';
import 'group_open_memo.dart';
import 'turn_row_store.dart';
import 'min_hit_target.dart';
import 'change_summary_panel.dart';
import 'workflow_timeline/run_digest.dart';
import 'workflow_timeline/settings_change_row.dart';
import 'pane_markdown.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

/// One place the pane decides which language the cards speak.
///
/// Three sites used to answer this question three ways: two passed the
/// ToolContext's own strings and one rebuilt them from the locale by hand.
/// Two ways to do one thing is how the next site gets forgotten, so the
/// hand-built one now goes through here too.
tc.ToolStrings _toolStrings(BuildContext context) =>
    tc.ToolStrings(Localizations.localeOf(context).languageCode);

/// Immutable context handed to every row (rowContext in the React code).
/// Nullable callbacks drive whether buttons render.
class RowRenderContext extends InheritedWidget {
  const RowRenderContext({
    super.key,
    required super.child,
    this.toolCardBuilder,
    this.markdownBuilder,
    this.host = const SessionPaneHost(),
    this.showReasoning = true,
    this.controller,
    this.rowBuilder,
    this.genUiHost,
    this.genUiWorkspacePath,
    this.genUiSessionId,
  });
  final RowBuilder? rowBuilder;
  final SessionPaneController? controller;
  final ToolCardBuilder? toolCardBuilder;
  final MarkdownBuilder? markdownBuilder;
  final SessionPaneHost host;
  final bool showReasoning;

  /// Gen-ui sandbox host. Null: ::visualize directives stay inert markdown.
  final GenUiHost? genUiHost;
  final String? genUiWorkspacePath;
  final String? genUiSessionId;

  static RowRenderContext of(BuildContext c) =>
      c.dependOnInheritedWidgetOfExactType<RowRenderContext>() ??
      const RowRenderContext(child: SizedBox.shrink());

  @override
  bool updateShouldNotify(RowRenderContext o) =>
      toolCardBuilder != o.toolCardBuilder ||
      markdownBuilder != o.markdownBuilder ||
      host != o.host ||
      showReasoning != o.showReasoning ||
      controller != o.controller ||
      genUiHost != o.genUiHost ||
      genUiWorkspacePath != o.genUiWorkspacePath ||
      genUiSessionId != o.genUiSessionId ||
      rowBuilder != o.rowBuilder;
}

/// Assistant body: with a gen-ui host the markdown splits into text / ui /
/// pending / invalid parts (references.ts projection); without one it stays
/// a single markdown block.
List<Widget> _assistantContent(
    BuildContext context, AssistantTextRow r, RowRenderContext rc) {
  return genUiAssistantParts(
    context,
    markdown: r.markdown,
    streaming: r.streaming,
    renderText: (text, streaming) =>
        rc.markdownBuilder?.call(context, text, streaming) ??
        PaneMarkdown(text),
  );
}

/// The assistant body as parts, for a host that draws the reply itself.
///
/// The reference projects the reply's text inside the component that already
/// draws it: GenUiMessageResponse.tsx:11-24 splits visibleText with
/// projectGenUiReferences and :50-58 renders a text part through the markdown
/// renderer and a ui part as the card, mounted at
/// v4/ConversationRowView.tsx:1662-1680 for every assistant text row. A host
/// whose own row draws the reply has to do the same projection, or the card is
/// only reachable through the pane's row and the app's transcript never shows
/// one - which is the state this was written to end.
///
/// [renderText] draws a text part in the host's own markdown: passing the
/// pane's builder back in here would recurse, so the caller supplies its own.
List<Widget> genUiAssistantParts(
  BuildContext context, {
  required String markdown,
  required bool streaming,
  required Widget Function(String text, bool streaming) renderText,
}) {
  final rc = RowRenderContext.of(context);
  final host = rc.genUiHost;
  final workspacePath = rc.genUiWorkspacePath;
  final sessionId = rc.genUiSessionId;
  final s = PaneStrings.of(context);
  if (host == null || workspacePath == null || sessionId == null) {
    return [renderText(markdown, streaming)];
  }
  final parts = projectGenUiReferences(
    markdown,
    !streaming,
    GenUiReferenceResolutionContext(workspacePath: workspacePath),
  );
  final uiIndexes = [
    for (var i = 0; i < parts.length; i++)
      if (parts[i] is GenUiReferencePart) i
  ];
  final widgets = <Widget>[];
  for (var i = 0; i < parts.length; i++) {
    final part = parts[i];
    switch (part) {
      case GenUiTextPart(text: final text):
        if (text.trim().isNotEmpty) {
          widgets.add(renderText(text, streaming));
        }
      case GenUiReferencePart(reference: final reference):
        widgets.add(Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: GenUiCard(
            reference: reference,
            target: GenUiStateTarget(
              workspacePath: workspacePath,
              sessionId: sessionId,
              path: reference.path,
            ),
            host: host,
            finalPreview:
                !streaming && uiIndexes.isNotEmpty && i == uiIndexes.last,
          ),
        ));
      case GenUiPendingPart():
        widgets.add(_GenUiStatusNotice(s.t('genUiWaiting'),
            key: const Key('gen-ui-pending')));
      case GenUiInvalidPart():
        widgets.add(_GenUiStatusNotice(s.t('genUiInvalidDetail'),
            key: const Key('gen-ui-invalid')));
    }
  }
  if (widgets.isEmpty) {
    widgets.add(renderText(markdown, streaming));
  }
  return widgets;
}

class _GenUiStatusNotice extends StatelessWidget {
  const _GenUiStatusNotice(this.label, {super.key});
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      margin: const EdgeInsets.symmetric(vertical: 6),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: BorderRadius.circular(context.shape.lg),
        border: Border.all(color: colors.border),
      ),
      child: Text(label,
          style: TextStyle(fontSize: 13, color: colors.foregroundSubtle)),
    );
  }
}

class RowView extends StatelessWidget {
  const RowView(this.row, {super.key});
  final ConversationRow row;

  @override
  Widget build(BuildContext context) {
    final rc = RowRenderContext.of(context);
    final def = _defaultView(context);
    // The host's row is the whole row, action bar included: the app draws one
    // from reev_timeline_rows (message_rows.dart:417). The pane used to append
    // a second `_assistantActions` under any host-built row that carried a
    // timestamp, so the day the host supplied one, every reply in the shipped
    // transcript would have drawn two bars.
    return rc.rowBuilder?.call(context, row, def) ?? def;
  }

  Widget _assistantActions(
      BuildContext context, AssistantTextRow r, RowRenderContext rc) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    return SelectionContainer.disabled(
        child: Row(
      children: [
        _CopyMiniIcon(s.t('copy'), r.markdown),
        // Reference places the pair inside this same action row, after copy
        // (ConversationRowView.tsx:1571-1614 @82a618d4). Complete rows only: a rating on
        // a streaming row would let a user rate an answer that does not exist.
        if (rc.host.onAssistantFeedback != null &&
            r.state == AssistantTextState.complete)
          _AssistantFeedbackActions(
              row: r, onFeedback: rc.host.onAssistantFeedback!),
        if (rc.host.onForkMessage != null)
          _MiniIcon(
            Icons.call_split,
            s.t('fork'),
            () => rc.host.onForkMessage!(r.id),
          ),
        if (rc.host.onRetryStronger != null &&
            rc.host.retryStrongerRowId == r.id)
          _MiniIcon(
            Icons.arrow_circle_up_outlined,
            s.t('retryStronger'),
            () => rc.host.onRetryStronger!(r.id),
          ),
        // The timestamp is content, not the switch: drawn when the host has
        // one, absent otherwise, and the bar is the same either way.
        if (r.timeLabel != null) ...[
          const SizedBox(width: 4),
          SizedBox(
            width: 64,
            child: LtrIsland(
              child: Text(
                r.timeLabel!,
                textAlign: TextAlign.start,
                maxLines: 1,
                style:
                    TextStyle(fontSize: 11.5, color: colors.foregroundSubtle),
              ),
            ),
          ),
        ],
      ],
    ));
  }

  Widget _defaultView(BuildContext context) {
    final rc = RowRenderContext.of(context);
    final s = PaneStrings.of(context);
    final th = Theme.of(context);
    final colors = context.colors;
    return switch (row) {
      TurnHeaderRow() => const SizedBox(height: 8),
      // The turn's change summary sits at the turn's tail, where the reference
      // draws it (v4/ConversationTurnGroup.tsx:1579): after the workflow
      // completion and digest blocks, before the assistant work items.
      ChangeSummaryRow r => Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(10, 4, 10, 4),
          child: MessageChangeSummaryPanel(
            summary: PaneChangeSummary(
              fileState: r.state,
              files: [
                for (final f in r.files)
                  ChangeSummaryFile(
                      path: f.path, added: f.added, removed: f.removed),
              ],
            ),
            // The turn's own rewind entry, where the reference puts it: in the
            // summary card's header, opening the read-only preview
            // (v4/ConversationFileSummaryPanel.tsx:270-284).
            onRewind: rc.host.onRewindFiles == null ||
                    !(rc.host.canRewindFiles?.call(r.id) ?? false)
                ? null
                : () => rc.host.onRewindFiles!(r.id),
          ),
        ),
      UserInputRow r => Column(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Container(
              margin: const EdgeInsetsDirectional.fromSTEB(48, 8, 10, 0),
              padding:
                  const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
              decoration: BoxDecoration(
                // Video (dark): near-black bubble (#101010) with a thin
                // #1E1E1E border; light theme keeps the input tokens.
                color: th.brightness == Brightness.dark
                    ? const Color(0xFF101010)
                    : colors.input,
                border: Border.all(
                    color: r.status == SendStatus.failed
                        ? colors.destructive
                        : (th.brightness == Brightness.dark
                            ? const Color(0xFF1E1E1E)
                            : colors.inputBorder)),
                // original: flat end edge, radius on the start side only
                borderRadius: const BorderRadiusDirectional.only(
                  topStart: Radius.circular(12),
                  bottomStart: Radius.circular(12),
                  bottomEnd: Radius.circular(12),
                ),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  AutoDirText(
                    r.text,
                    style: TextStyle(
                      fontSize: 13,
                      height: 1.5,
                      color: colors.foreground,
                    ),
                  ),
                  if (r.status == SendStatus.pending)
                    Padding(
                      padding: const EdgeInsets.only(top: 4),
                      child: Semantics(
                        liveRegion: true,
                        child: Row(mainAxisSize: MainAxisSize.min, children: [
                          SizedBox(
                            width: 12,
                            height: 12,
                            child: CircularProgressIndicator(
                                strokeWidth: 1.5,
                                color: colors.foregroundSubtle),
                          ),
                          const SizedBox(width: 6),
                          Text(s.t('sending'),
                              style: TextStyle(
                                  fontSize: 12,
                                  color: colors.foregroundSubtle)),
                        ]),
                      ),
                    ),
                  if (r.status == SendStatus.failed)
                    Row(mainAxisSize: MainAxisSize.min, children: [
                      Icon(Icons.error_outline,
                          size: 14, color: colors.destructive),
                      const SizedBox(width: 4),
                      Flexible(
                        child: Text(
                          s.t('failed'),
                          style: TextStyle(
                              fontSize: 12, color: colors.destructive),
                        ),
                      ),
                      if (rc.controller != null)
                        MinHitTarget(
                          child: TextButton(
                            key: Key('retry-send-${r.id}'),
                            style: TextButton.styleFrom(
                                minimumSize: const Size(44, 44),
                                visualDensity: VisualDensity.compact,
                                padding: const EdgeInsets.symmetric(
                                    horizontal: 8)),
                            onPressed: () => rc.controller!.retrySend(r.id),
                            child: Text(s.t('retry')),
                          ),
                        ),
                    ]),
                ],
              ),
            ),
            // Video: bubble bottom to icon centre 17pt, to the next row's
            // label centre 59pt (was 24 / 74).
            SizedBox(
              height: 22,
              child: OverflowBox(
                alignment: AlignmentDirectional.topEnd,
                maxHeight: 40,
                child: Transform.translate(
                  offset: Offset(
                    Directionality.of(context) == TextDirection.rtl ? -12 : 12,
                    -9,
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      _CopyMiniIcon(s.t('copy'), r.text),
                      if (rc.host.onEditUserMessage != null)
                        Transform.translate(
                          offset: Offset(
                            Directionality.of(context) == TextDirection.rtl
                                ? 12
                                : -12,
                            0,
                          ),
                          child: _MiniIcon(
                            Icons.edit_outlined,
                            s.t('edit'),
                            () => rc.host.onEditUserMessage!(r.id),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
      QueuedInputRow r => _QueuedCard(r),
      // Keyed by the row id: the id is stable per turn ('worked:<turn>'), so
      // a rebuild cannot hand this group's open state to another turn, and a
      // different turn gets its own state from its own default.
      WorkedForRow r => _WorkedFor(r, key: ValueKey(r.id)),
      AssistantTextRow r => Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 17, 9, 6),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ..._assistantContent(context, r, rc),
              if (r.streaming) const _Caret(),
              if (r.interrupted) _InterruptedNote(s.t('interrupted')),
              if (r.failed)
                _FailedActions(
                    onRetry: rc.host.onRetryMessage == null
                        ? null
                        : () => rc.host.onRetryMessage!(r.id)),
              // The bar belongs to a complete reply that is the turn's tail,
              // not to a row that happens to carry a timestamp. Reference:
              // ConversationRowView.tsx:1715 (`state === "complete" &&
              // !hideActions`), with the time as one item inside the bar
              // (:1558).
              if (r.state == AssistantTextState.complete && !r.hideActions)
                _assistantActions(context, r, rc),
            ],
          ),
        ),
      ReasoningRow r => rc.showReasoning
          ? Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(9, 0, 9, 0),
              child: ThoughtRow(row: r))
          : const SizedBox.shrink(),
      ToolCallRow r => Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 0, 9, 0),
          child:
              rc.toolCardBuilder?.call(context, r) ?? GenericToolCard(row: r),
        ),
      SubagentRow r => _tapCard(
          r.id, Icons.account_tree_outlined, r.title, rc.host.onOpenSubagent,
          // A finished child is not running work: no spinner, a muted
          // "Finished" state, and it still opens (read-only child pane).
          trailing: r.ended
              ? Text(PaneStrings.of(context).t('subagentFinished'),
                  style: th.textTheme.labelSmall
                      ?.copyWith(color: context.colors.foregroundSubtle))
              : null),
      ArtifactRow r => _tapCard(
          r.id, Icons.description_outlined, r.title, rc.host.onOpenArtifact),
      TimelineMarkerRow r when r.type == MarkerType.notice =>
        r.label.trim().isEmpty
            ? const SizedBox.shrink()
            : Padding(
                key: const Key('transcript-notice'),
                // Same start inset as the assistant text above it (9), so the
                // app's own line sits on the same edge as the answer.
                padding: const EdgeInsetsDirectional.fromSTEB(9, 8, 9, 8),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: Text(r.label,
                      textAlign: TextAlign.start,
                      style: TextStyle(
                          fontSize: 13,
                          height: 18 / 13,
                          color: context.colors.foregroundSubtle)),
                ),
              ),
      TimelineMarkerRow r => Padding(
          padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 12),
          child: Row(children: [
            const Expanded(child: Divider()),
            Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                child: Text(r.label, style: th.textTheme.labelSmall)),
            const Expanded(child: Divider()),
          ]),
        ),
      WorkflowRunRow r => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // The run's settings amendment is its own row above the digest,
            // as the reference draws it.
            if (r.settingsAmend != null)
              WorkflowSettingsChangeRow(
                amend: r.settingsAmend!,
                atMs: r.settingsAmendAtMs,
                providerName: r.settingsProviderName,
              ),
            WorkflowRunDigest(
              key: ValueKey(r.id),
              name: r.name,
              runId: r.runId,
              summary: WorkflowRunDigestSummary(
                  runId: r.runId,
                  run: r.run,
                  toolCallId: r.toolCallId,
                  truncated: r.truncated,
                  nodesTotal: r.nodesTotal),
              pendingQuestions: r.run.pendingQuestions.length,
              artifacts: r.artifacts,
              onOpenRun: rc.host.onOpenWorkflowRun == null
                  ? null
                  : ({String? phaseId}) =>
                      rc.host.onOpenWorkflowRun!(r.runId, phaseId: phaseId),
              // The run's own flag is the whole gate: no heuristic on top.
              onResume:
                  r.run.resumable == true && rc.host.onResumeWorkflow != null
                      ? () => rc.host.onResumeWorkflow!(r.runId)
                      : null,
              onCancel: rc.host.onCancelWorkflow == null
                  ? null
                  : () => rc.host.onCancelWorkflow!(r.runId),
              onOpenArtifact: rc.host.onOpenArtifact,
            ),
          ],
        ),
      // The same widget the app draws for a kind it cannot read
      // (reev_timeline_rows row_view.dart:104, reached through the app's
      // shippedRowMap). One implementation, so a pane-only host and the
      // shipped app cannot disagree about an unrecognised kind.
      UnknownRow() => const ReevUnreadableRow(),
    };
  }

  Widget _tapCard(
          String id, IconData icon, String title, void Function(String)? cb,
          {Widget? trailing}) =>
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 12, 4),
        child: Card(
          child: ListTile(
            leading: Icon(icon),
            title: Text(title),
            trailing: trailing,
            onTap: cb == null ? null : () => cb(id),
          ),
        ),
      );
}

/// Fallback tool row until the tool-renderer track mounts real ones: plain
/// inline row (icon + tool name), no container, border or background.
class GenericToolCard extends StatelessWidget {
  const GenericToolCard({super.key, required this.row});
  final ToolCallRow row;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = PaneStrings.of(context);
    // One focus stop per tool call: "name, running|done".
    return Semantics(
        container: true,
        label:
            '${row.toolName}, ${row.running ? s.t('toolRunning') : s.t('toolDone')}',
        child: ExcludeSemantics(
            child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 28),
          child: Row(children: [
            SizedBox(
              width: 16,
              height: 16,
              child: row.running
                  ? CircularProgressIndicator(
                      strokeWidth: 1.5, color: c.foregroundSubtle)
                  : Icon(Icons.build_outlined,
                      size: 14, color: c.foregroundSubtle),
            ),
            const SizedBox(width: 8),
            Flexible(
              child: LtrIsland(
                child: Text(row.toolName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 13, color: c.foregroundSubtle)),
              ),
            ),
          ]),
        )));
  }
}

/// Finished/live turn group (user ruling: ONE group per reply holding all
/// tool rows; collapsed once the response ends, no hairline divider). Renders
/// through the integrated reev_tool_cards ToolRowList with the
/// "Worked for N s / Working for N s" header; non-tool items (rare) render
/// below via RowView.
class _WorkedFor extends StatefulWidget {
  const _WorkedFor(this.row, {super.key});
  final WorkedForRow row;
  @override
  State<_WorkedFor> createState() => _WorkedForState();
}

class _WorkedForState extends State<_WorkedFor> {
  Timer? _tick;

  /// Group open state, owned here (not by the header's initState) so a
  /// rebuild can never discard it. Starts open while the turn runs.
  bool _open = false;

  /// The user opened or closed the group themselves. Their choice wins over
  /// the automatic collapse at the end of the turn (reference
  /// components/ai-elements/reasoning.tsx: `userInteracted` guard).
  bool _userTouched = false;

  /// Reference assistantHistoryDefaultOpen: the group opens by default while
  /// the turn runs, when it ended interrupted or failed (the partial work is
  /// the context the user needs), or when no final answer renders outside it.
  static bool _defaultOpen(WorkedForRow r) =>
      r.running ||
      r.end != WorkedTurnEnd.completed ||
      (!r.answered && r.items.isNotEmpty);

  GroupOpenStore? _memo;

  /// The turn's tool rows: the order the calls arrived in and which cards the
  /// reader opened, kept for as long as this State lives (one per turn group).
  /// Rebuilding the turn must not be able to re-derive either.
  final TurnRowStore _rows = TurnRowStore();

  @override
  void initState() {
    super.initState();
    _open = _defaultOpen(widget.row);
    // A row remounted after scrolling out of the lazy list comes back as the
    // user left it.
    _memo = GroupOpenMemo.maybeOf(context);
    final saved = _memo?.get(widget.row.id);
    if (saved != null) {
      _open = saved.open;
      _userTouched = saved.userTouched;
    }
    _sync();
  }

  void _remember() =>
      _memo?.set(widget.row.id, open: _open, userTouched: _userTouched);

  @override
  void didUpdateWidget(_WorkedFor old) {
    super.didUpdateWidget(old);
    _sync();
    final was = _defaultOpen(old.row);
    final now = _defaultOpen(widget.row);
    // The turn reaching a terminal abnormal state is its own reason to open,
    // separate from the running flag: the group is open while the turn runs,
    // so a close during the run is already made against an open default and
    // the boolean alone cannot see the turn end. Reference
    // ConversationTurnGroup re-syncs to the default when the turn's status
    // turns interrupted or failed, and the user needs the partial work.
    final wentAbnormal = !widget.row.running &&
        widget.row.end != WorkedTurnEnd.completed &&
        old.row.end != widget.row.end;
    if (was == now && !wentAbnormal) return;
    if (wentAbnormal) {
      _open = true;
      _userTouched = false;
      _remember();
    } else if (now) {
      // The default turned to open and the user has not closed it: follow it.
      // Once they have, only the abnormal end above overrides them.
      if (_userTouched) return;
      _open = true;
      _remember();
    } else if (!_userTouched) {
      // Exactly one transition: the turn finished. Nothing re-opens the group
      // on its own, so a stray running flip can never fold and re-expand it.
      _open = false;
      _remember();
    }
  }

  void _sync() {
    final want = widget.row.running && widget.row.startedAt != null;
    if (want && _tick == null) {
      _tick = Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
    } else if (!want) {
      _tick?.cancel();
      _tick = null;
    }
  }

  @override
  void dispose() {
    _tick?.cancel();
    super.dispose();
  }

  int? get _seconds {
    final r = widget.row;
    if (r.running && r.startedAt != null) {
      final s = DateTime.now().difference(r.startedAt!).inSeconds;
      return s < 0 ? 0 : s;
    }
    return r.seconds;
  }

  @override
  Widget build(BuildContext context) {
    final row = widget.row;
    // Arrival order comes from the turn's store, not from this frame's list:
    // a rebuild must not be able to move a row that is already on screen.
    final items = _rows.ordered(row.items, (r) => r.id);
    final allTools = items.whereType<ToolCallRow>().toList();
    // Rows the user must act on never hide behind the collapse: a failed call
    // or a waiting approval has to be visible while the group is closed.
    final attentionTools = allTools.where((r) => r.needsAction).toList();
    final toolItems = allTools.where((r) => !r.needsAction).toList();
    final thoughts = items.whereType<ReasoningRow>().toList();
    // Assistant text belongs in the body too: it used to fall into `other` and
    // render after the whole group, so a turn read tools-first and text-last no
    // matter what ran when (device report 21:57 Dec 5). The earlier ordering
    // pass (d209) made reasoning chronological and never covered this, because
    // the partition routed everything except tools and reasoning to `other`.
    final other = items
        .where((r) =>
            r is! ToolCallRow && r is! ReasoningRow && r is! AssistantTextRow)
        .toList();
    final rc = RowRenderContext.of(context);
    final s = PaneStrings.of(context);
    final showThoughts = thoughts.isNotEmpty && rc.showReasoning;
    // Order is the turn's order. An action item (failed call, waiting
    // approval) used to be pulled out of the body and drawn BELOW the whole
    // group, so a failure that ran second read as the last thing that ran,
    // and the ordinary calls on either side of it merged into one run. While
    // the group is open it now sits where it happened. Only a CLOSED group
    // lifts it out, so it still cannot hide behind the collapse. With no
    // header (no ordinary tool, no thought) the block below is all there is.
    final headerShown = toolItems.isNotEmpty || showThoughts;
    final attentionInline = headerShown && _open;
    // Chronological body: a reasoning block that ran between two tool calls
    // belongs between them, not hoisted above the whole turn. The reference
    // renders `segment.flowItems` in array order (ConversationTurnGroup.tsx:720 @82a618d4)
    // and keeps each work row in its place (ConversationRowView). Consecutive
    // tool rows stay one run so grouping still sees them together.
    final body = <Widget>[];
    var run = <ToolCallRow>[];
    void flush() {
      if (run.isEmpty) return;
      body.add(_toolItems(context, rc, run, row.running, store: _rows));
      run = <ToolCallRow>[];
    }

    for (final item in items) {
      if (item is ToolCallRow && (!item.needsAction || attentionInline)) {
        run.add(item);
      } else if (item is ReasoningRow && showThoughts) {
        flush();
        body.add(ThoughtRow(row: item));
      } else if (item is AssistantTextRow) {
        // Same treatment as reasoning: the segment sits where it happened,
        // between the calls it came between.
        flush();
        body.add(RowView(item));
      }
    }
    flush();
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (headerShown)
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 0, 9, 0),
          // The group is NOT keyed on `running`: that flag flips between two
          // tool rounds, and keying on it rebuilt the header and every tool
          // card in the group, throwing away their open state. The turn
          // finishing collapses the group once, in didUpdateWidget.
          // Key('worked-for'): a11y tests target the group toggle by key.
          child: tc.TurnGroupHeader(
            // Reference AssistantHistoryStatus: interrupted reads "Stopped"
            // (no duration), running "Working for", else "Worked for".
            // A failed turn keeps "Worked for" and only forces the group open.
            state: row.running
                ? tc.TurnState.working
                : row.end == WorkedTurnEnd.interrupted
                    ? tc.TurnState.stopped
                    : tc.TurnState.worked,
            duration: (_seconds ?? 0) > 0 ? Duration(seconds: _seconds!) : null,
            defaultOpen: _defaultOpen(row),
            open: _open,
            onOpenChanged: (open) => setState(() {
              _open = open;
              _userTouched = true;
              _remember();
            }),
            showToolCount: false,
            l10n: _toolStrings(context),
            child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch, children: body),
          ),
        ),
      // Always visible, collapsed or not (inline in the body while open).
      if (attentionTools.isNotEmpty && !attentionInline)
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 0, 9, 0),
          child: _toolItems(context, rc, attentionTools, row.running,
              store: _rows),
        ),
      for (final r in other) RowView(r),
      // Reference ChatLoading (§41.23): the live work indicator sits at the
      // tail of the running turn - breathing dot grid, shimmering label and
      // the duration in tenths - not only in the collapsible header.
      if (row.running && !row.loadingBlocked)
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 6, 9, 2),
          child: ReevWorkingIndicator(
            label: s.t('working'),
            since: row.startedAt,
            durationMs: row.startedAt == null && (row.seconds ?? 0) > 0
                ? row.seconds! * 1000
                : null,
          ),
        ),
    ]);
  }
}

/// How the pane groups a run of tool rows.
///
/// The package default leaves changes off; the shipped app groups edits too,
/// because the reference (the old app Ahmed's recording shows) groups them, and
/// grouping consecutive edits is his own behaviour rather than a design choice.
/// Both paths use this constant, so a run composes the same way whether the
/// host renders the cards or the pane does.
const kToolGroupSettings = tc.GroupSettings(changes: true);

/// Tool rows through the host's own card builder when one is supplied (the
/// app's real cards: readOnly gate, child-session opener, family renderers),
/// falling back to the pane's generic name-only list (headless/tests).
///
/// A host builder renders each card, but composing the run stays the pane's
/// job. Supplying a builder used to opt out of composition entirely, which made
/// the group card unreachable from the shipped app even though it exists, is
/// tested and is what the reference draws: a run of two or more compatible rows
/// folded into one card. So the run is still grouped here and each child is
/// handed back to the host's builder.
Widget _toolItems(BuildContext context, RowRenderContext rc,
    List<ToolCallRow> items, bool running, {TurnRowStore? store}) {
  final build = rc.rowBuilder;
  if (build == null) {
    return toolRowsFor(context, items, segmentRunning: running,
        store: store?.open);
  }
  final registry = tc.ToolRendererRegistry();
  final tctx = tc.ToolContext(l10n: _toolStrings(context));
  final byId = <String, ToolCallRow>{for (final r in items) r.id: r};

  // Keyed by row id: a card's state (its expanded body) belongs to that call,
  // not to a position. Without this, a call moving out of this list (a failure
  // or an approval moves to the always-visible block) shifts every card below
  // it by one and each one inherits its neighbour's open state.
  Widget hostCard(BuildContext c, tc.ToolCallRow adapted) {
    final row = byId[adapted.toolCallId];
    if (row == null) return const SizedBox.shrink();
    final card = KeyedSubtree(
      key: ValueKey('toolitem-${row.id}'),
      child: build(c, row, const SizedBox.shrink()) ??
          toolRowsFor(c, [row], segmentRunning: running, store: store?.open),
    );
    // A host builder renders its own card, so the store reaches it through the
    // scope rather than through the builder's signature.
    return store == null ? card : TurnRowScope(store: store, child: card);
  }

  final out = <Widget>[];
  final buf = <ToolCallRow>[];
  void flush() {
    if (buf.isEmpty) return;
    final adapted = [
      for (final r in buf)
        adaptToolRow(r, noteText: expiredPermissionNote(context, r)),
    ];
    for (final it in tc.groupRows(adapted,
        settings: kToolGroupSettings, segmentRunning: running)) {
      switch (it) {
        case tc.SingleRow(:final row):
          out.add(hostCard(context, row));
        case tc.RowGroup():
          out.add(tc.ToolGroupCard(
            key: ValueKey(it.key),
            group: it,
            registry: registry,
            ctx: tctx,
            childBuilder: (c, kids) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [for (final k in kids) hostCard(c, k)],
            ),
          ));
      }
    }
    buf.clear();
  }

  for (final r in items) {
    // Computer-use rows keep today's rendering: their group is CuaGroupView's,
    // which owns the child-session expansion, not a card children slot.
    if (isCuaToolRow(r)) {
      flush();
      out.add(hostCard(context,
          adaptToolRow(r, noteText: expiredPermissionNote(context, r))));
      continue;
    }
    buf.add(r);
  }
  flush();
  return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: out);
}

/// Adapts pane timeline rows to reev_tool_cards and renders them through
/// ToolRowList (integrated tool-rows package; user ruling: plain name-only
/// rows, tight spacing, collapsed once the response ends). Consecutive
/// official computer-use rows fold into one nested CUA group
/// (ToolCallBlocks/renderers/cua-group.tsx) inside the turn wrapper.
Widget toolRowsFor(BuildContext context, List<ToolCallRow> rows,
    {bool segmentRunning = false, tc.TurnInfo? turn, tc.OpenStateStore? store}) {
  final registry = tc.ToolRendererRegistry();
  final ctx = tc.ToolContext(l10n: _toolStrings(context));
  if (!rows.any(isCuaToolRow)) {
    return tc.ToolRowList(
      rows: [
        for (final r in rows)
          adaptToolRow(r, noteText: expiredPermissionNote(context, r)),
      ],
      registry: registry,
      ctx: ctx,
      settings: kToolGroupSettings,
      segmentRunning: segmentRunning,
      store: store,
      nameOnly: false,
      showToolCount: false,
      turn: turn,
    );
  }
  final segments = <Widget>[];
  var buf = <ToolCallRow>[];
  void flush() {
    if (buf.isEmpty) return;
    segments.add(tc.ToolRowList(
      rows: [
        for (final r in buf)
          adaptToolRow(r, noteText: expiredPermissionNote(context, r)),
      ],
      registry: registry,
      ctx: ctx,
      settings: kToolGroupSettings,
      segmentRunning: segmentRunning,
      store: store,
      nameOnly: true,
    ));
    buf = [];
  }

  for (var i = 0; i < rows.length; i++) {
    final r = rows[i];
    if (!isCuaToolRow(r)) {
      buf.add(r);
      continue;
    }
    final start = i;
    while (i < rows.length && isCuaToolRow(rows[i])) {
      i++;
    }
    final cua = rows.sublist(start, i);
    i--;
    flush();
    segments.add(CuaGroupView(
      rows: cua,
      running: segmentRunning && i == rows.length - 1,
      childBuilder: (c, kids) => tc.ToolRowList(
        rows: [
          for (final k in kids)
            adaptToolRow(k, noteText: expiredPermissionNote(c, k)),
        ],
        registry: registry,
        ctx: ctx,
        segmentRunning: segmentRunning,
        store: store,
        nameOnly: false,
      ),
    ));
  }
  flush();
  final list = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch, children: segments);
  final t = turn;
  if (t == null) return list;
  return tc.TurnGroupHeader(
      state: t.state,
      duration: t.duration,
      defaultOpen: t.defaultOpen,
      toolCount: rows.length,
      showToolCount: false,
      l10n: ctx.l10n,
      child: list);
}

/// Last running card's title (or the last card's), matching tool-cards'

Object? _decodeInput(Object? raw) {
  if (raw is! String || raw.isEmpty) return raw;
  try {
    return jsonDecode(raw);
  } catch (_) {
    return null;
  }
}

/// Pane ToolCallRow -> tool-cards ToolCallRow. The pane payload is sparse;
/// read fields defensively and fall back to a plain running/success row.
/// The words an expired permission prompt carries on its row.
///
/// A prompt nobody answered is nobody's decision, and the engine stamps
/// `permission.timeout` on it (DenyReason in engine.rs, copied onto the row by
/// v4_bridge.rs:694). The row has to say so in the app's language rather than
/// borrow the denial's sentence, and it has to say it while the card is closed,
/// because the prompt itself is gone from the dock by the time the denial
/// lands. One rule, one place: the app's own row builder calls this too.
String? expiredPermissionNote(BuildContext context, ToolCallRow r) {
  // The row's error reaches this adapter as text: sometimes the map the wire
  // decodes to ({code: ..., message: ...}), sometimes the plain sentence. Both
  // forms are searched for the two marks the engine leaves on a prompt that
  // expired unanswered - the code it stamps (DenyReason in engine.rs, copied
  // onto the row by v4_bridge.rs:694) and the message it writes when the code
  // is absent. One rule, one place: the app's own row builder calls this too.
  final raw = r.payload['error'];
  final text = raw is Map
      ? '${raw['code'] ?? ''} ${raw['message'] ?? ''}'
      : '${raw ?? ''}';
  final expired = text.contains('permission.timeout') ||
      text.contains('Permission denied: no answer');
  return expired ? ScreenStrings.of(context).t('permissionExpired') : null;
}

tc.ToolCallRow adaptToolRow(ToolCallRow r, {String? noteText}) => tc.ToolCallRow(
      toolCallId: r.id,
      toolName: r.toolName,
      status: r.running
          ? tc.ToolRowStatus.running
          : r.payload['error'] != null
              ? tc.ToolRowStatus.error
              : r.payload['status'] == 'cancelled'
                  ? tc.ToolRowStatus.cancelled
                  : tc.ToolRowStatus.success,
      inputText: r.payload['input'] as String?,
      // The row builders read the decoded map; without it the command /
      // path sub-label never shows (inputText alone leaves inputMap empty).
      input: _decodeInput(r.payload['input']),
      subLabel: r.payload['subLabel'] as String?,
      startedAt: (r.payload['startedAt'] as num?)?.toInt(),
      endedAt: (r.payload['endedAt'] as num?)?.toInt(),
      outputText: r.payload['output'] as String?,
      errorMessage: r.payload['error'] as String?,
      outputPreview: tc.ExecutionOutputPreview.parse(r.payload['preview']),
      // The tool's own structured result meta. The bridge carries it only
      // while the result is live, so a reloaded row has none; a meta that is
      // not a map is not meta, and dropping it keeps the row drawing.
      meta: _mapOrNull(r.payload['meta']),
      noteText: noteText,
    );

/// A payload field that has to be a map. Anything else is not it.
Map<String, Object?>? _mapOrNull(Object? raw) {
  if (raw is! Map) return null;
  return {for (final e in raw.entries) '${e.key}': e.value};
}

/// 16px glyph with a 44px hit area (original: copy / pencil / fork / anchor).
class _MiniIcon extends StatelessWidget {
  const _MiniIcon(this.icon, this.tooltip, this.onTap, {this.color});
  final IconData icon;
  final String tooltip;
  final VoidCallback? onTap;

  /// Null keeps the row's resting colour; the lit rating uses the foreground.
  final Color? color;
  @override
  Widget build(BuildContext context) => SizedBox(
        width: 44,
        height: 44,
        child: IconButton(
          tooltip: tooltip,
          padding: EdgeInsets.zero,
          onPressed: onTap,
          icon: Icon(icon,
              size: 16, color: color ?? context.colors.foregroundSubtle),
        ),
      );
}

/// Copy variant of [_MiniIcon]: on tap it copies [text], then shows a
/// success-colored check for 1200ms before reverting (original:
/// CopyRowAction in ConversationRowView.tsx). Disabled when [text] is empty.
class _CopyMiniIcon extends StatefulWidget {
  const _CopyMiniIcon(this.tooltip, this.text);
  final String tooltip;
  final String text;

  @override
  State<_CopyMiniIcon> createState() => _CopyMiniIconState();
}

class _CopyMiniIconState extends State<_CopyMiniIcon> {
  bool _copied = false;
  Timer? _timer;

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  void _copy() {
    Clipboard.setData(ClipboardData(text: widget.text));
    _timer?.cancel();
    setState(() => _copied = true);
    _timer = Timer(const Duration(milliseconds: 1200), () {
      if (mounted) setState(() => _copied = false);
    });
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return MinHitTarget(
      child: SizedBox(
        width: 40,
        height: 40,
        child: IconButton(
          tooltip: widget.tooltip,
          padding: EdgeInsets.zero,
          onPressed: widget.text.isEmpty ? null : _copy,
          icon: Icon(
            _copied ? Icons.check : Icons.content_copy,
            size: 16,
            color: _copied ? colors.success : colors.foregroundSubtle,
          ),
        ),
      ),
    );
  }
}

/// Queue-panel inline edit (original ConversationQueuePanel): dialog with the
/// current text; saving an unchanged or empty value is a no-op.
Future<void> _editQueued(BuildContext context, SessionPaneController? pane,
    QueuedInputRow row) async {
  final s = PaneStrings.of(context);
  final c = context.colors;
  final ctrl = TextEditingController(text: row.text);
  final saved = await showDialog<String>(
    context: context,
    builder: (ctx) => AlertDialog(
      backgroundColor: c.card,
      title: Text(s.t('edit'), style: TextStyle(color: c.foreground)),
      content: Semantics(
        textField: true,
        label: s.t('edit'),
        child: TextField(
          key: const Key('queueEditField'),
          controller: ctrl,
          autofocus: true,
          maxLines: null,
          style: TextStyle(color: c.foreground),
          decoration: const InputDecoration(border: OutlineInputBorder()),
        ),
      ),
      actions: [
        TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(s.t('cancel'))),
        FilledButton(
            onPressed: () => Navigator.of(ctx).pop(ctrl.text),
            child: Text(s.t('save'))),
      ],
    ),
  );
  ctrl.dispose();
  final text = saved?.trim();
  if (text == null || text.isEmpty || text == row.text.trim()) return;
  await pane?.editQueued(row.id, text);
}

/// Queued user message: editable-looking card (text, then + / cancel / send).
class _QueuedCard extends StatelessWidget {
  const _QueuedCard(this.row);
  final QueuedInputRow row;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = PaneStrings.of(context);
    final pane = RowRenderContext.of(context).controller;
    return Semantics(
        container: true,
        label: row.text,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(9, 8, 9, 8),
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: c.input,
              border: Border.all(color: c.inputBorder),
              borderRadius: BorderRadius.circular(20),
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(14, 12, 6, 4),
              child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    AutoDirText(row.text,
                        style: TextStyle(
                            fontSize: 13, height: 1.5, color: c.foreground)),
                    const SizedBox(height: 8),
                    Row(children: [
                      _MiniIcon(Icons.edit_outlined, s.t('edit'),
                          () => _editQueued(context, pane, row)),
                      _MiniIcon(Icons.keyboard_arrow_up, s.t('moveUp'),
                          () => pane?.moveQueued(row.id, -1)),
                      _MiniIcon(Icons.keyboard_arrow_down, s.t('moveDown'),
                          () => pane?.moveQueued(row.id, 1)),
                      const Spacer(),
                      _MiniIcon(Icons.close, s.t('cancel'),
                          () => pane?.cancelQueued(row.id)),
                      _MiniIcon(Icons.arrow_upward, s.t('sendNow'),
                          () => pane?.sendQueued(row.id)),
                    ]),
                  ]),
            ),
          ),
        ));
  }
}

/// Blinking caret under streaming text.
class _Caret extends StatefulWidget {
  const _Caret();
  @override
  State<_Caret> createState() => _CaretState();
}

class _CaretState extends State<_Caret> with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
      vsync: this, duration: const Duration(milliseconds: 900));
  bool _reduce = false;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final r = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (r != _reduce || !_c.isAnimating) {
      _reduce = r;
      if (r) {
        _c.stop();
        _c.value = 1.0;
      } else {
        _c.repeat(reverse: true);
      }
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
          child: Padding(
        key: const Key('streaming-caret'),
        padding: const EdgeInsets.only(top: 4),
        child: FadeTransition(
          opacity: Tween(begin: 0.25, end: 1.0).animate(_c),
          child: Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: context.colors.foregroundSubtle)),
        ),
      ));
}

/// A turn that failed: the row keeps its place above the user's message, says
/// what happened in its own text, and carries the retry. The bridge deletes the
/// engine's failed assistant row, so without this the only trace of the failure
/// was a flag on the user's own message, with nothing above it.
///
/// No extra label: the row's text IS the failure line the engine reported, and
/// the pane has no "failed turn" string in either locale (its 'failed' key is
/// the send-failure line, "Failed to send", which would say the wrong thing).
class _FailedActions extends StatelessWidget {
  const _FailedActions({this.onRetry});
  final VoidCallback? onRetry;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Padding(
      key: const Key('failed-note'),
      padding: const EdgeInsets.only(top: 6),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        Icon(Icons.error_outline, size: 14, color: c.destructive),
        if (onRetry != null) ...[
          const SizedBox(width: 10),
          MinHitTarget(
            child: TextButton(
              key: const Key('retry-send'),
              style: TextButton.styleFrom(
                  minimumSize: const Size(44, 32),
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  visualDensity: VisualDensity.compact),
              onPressed: onRetry,
              child: Text(PaneStrings.of(context).t('retry'),
                  style: TextStyle(fontSize: 12, color: c.brand)),
            ),
          ),
        ],
      ]),
    );
  }
}

class _InterruptedNote extends StatelessWidget {
  const _InterruptedNote(this.label);
  final String label;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Padding(
      key: const Key('interrupted-note'),
      padding: const EdgeInsets.only(top: 6),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        Icon(Icons.stop_circle_outlined, size: 14, color: c.foregroundSubtle),
        const SizedBox(width: 6),
        Text(label, style: TextStyle(fontSize: 12, color: c.foregroundSubtle)),
      ]),
    );
  }
}

/// The like / dislike pair on a complete assistant answer.
///
/// Lit state is the row's ([AssistantTextRow.feedback]); this widget holds a
/// copy only so the tap shows immediately. A dispatch that does not land - a
/// false return or a throw - puts the pair back to what the row says, because
/// leaving it lit would show a rating that was never stored.
class _AssistantFeedbackActions extends StatefulWidget {
  const _AssistantFeedbackActions(
      {required this.row, required this.onFeedback});
  final AssistantTextRow row;
  final Future<bool> Function(String rowId, AssistantFeedback? feedback)
      onFeedback;
  @override
  State<_AssistantFeedbackActions> createState() =>
      _AssistantFeedbackActionsState();
}

class _AssistantFeedbackActionsState extends State<_AssistantFeedbackActions> {
  AssistantFeedback? _local;

  @override
  void initState() {
    super.initState();
    _local = widget.row.feedback;
  }

  @override
  void didUpdateWidget(_AssistantFeedbackActions old) {
    super.didUpdateWidget(old);
    // The row is the authority: a projection that arrives after the tap
    // replaces whatever the tap put here.
    if (widget.row.feedback != old.row.feedback) _local = widget.row.feedback;
  }

  Future<void> _tap(AssistantFeedback tapped) async {
    final previous = _local;
    // Re-tapping the lit one clears it, so like -> dislike is one dispatch
    // rather than two (reference :1532).
    final next = previous == tapped ? null : tapped;
    setState(() => _local = next);
    var landed = false;
    try {
      landed = await widget.onFeedback(widget.row.id, next);
    } catch (_) {
      landed = false;
    }
    if (!landed && mounted) setState(() => _local = previous);
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final lit = _local == AssistantFeedback.like;
    final down = _local == AssistantFeedback.dislike;
    return Row(mainAxisSize: MainAxisSize.min, children: [
      _MiniIcon(
        lit ? Icons.thumb_up : Icons.thumb_up_outlined,
        s.t(lit ? 'liked' : 'like'),
        () => _tap(AssistantFeedback.like),
        color: lit ? colors.foreground : null,
      ),
      _MiniIcon(
        down ? Icons.thumb_down : Icons.thumb_down_outlined,
        s.t(down ? 'disliked' : 'dislike'),
        () => _tap(AssistantFeedback.dislike),
        color: down ? colors.foreground : null,
      ),
    ]);
  }
}
