/// The row the app draws, for pane tests that mount without a rowBuilder.
///
/// The app's own rowBuilder is the authority
/// (app/lib/screens/session_screen.dart:748-1002): a row with a wire payload is
/// drawn by reev_timeline_rows, a row the controller invented has none, the
/// builder answers null and the pane's own row draws it. This mirrors that rule
/// so a pane test draws the same split production does instead of drawing the
/// pane's row for rows that ship through the shipped one.
///
/// Two facts shape it, and neither is an accident of this file:
///
/// - The wire keys rows by int (reev_timeline_rows views.dart, RowBase.rowId)
///   and the pane keys them by String. [wireRowId] is the one translation, and
///   it stays stable for the same id so a callback's row id equals the id the
///   row was built with.
/// - The pane's model carries no wire payload: its assistant row has a
///   formatted `timeLabel`, not an instant, so a shipped row built from it has
///   no `createdAt` and draws no timestamp. Pinning one here would put a time
///   in a test that no fixture ever carried - the fabricated-label defect one
///   layer down. The pane goldens are the one place a timestamp is asserted,
///   and they pin it deliberately.
///
/// Rows whose pane model and wire row do not line up are listed in [_wire] and
/// answer null, so the pane's row keeps drawing them. That is a smaller lie
/// than a wire map nothing produces.
library;

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

/// The instant every shipped row in a pane test reads.
///
/// A row that depends on "now" must not read the wall clock in a test: the
/// label would be the minute the suite ran, and a shot would record it.
final DateTime kTestRowClock = DateTime(2026, 1, 1, 21, 33);

/// A wire row id for a pane row id.
///
/// Production ids are the wire's own numbers as strings, so parsing covers
/// them; a fixture id ('a1') gets a stable hash, which keeps the mapping
/// one-to-one within a run.
int wireRowId(String id) {
  final parsed = int.tryParse(id);
  if (parsed != null) return parsed;
  var h = 0x811c9dc5;
  for (final unit in id.codeUnits) {
    h ^= unit;
    h = (h * 0x01000193) & 0x7fffffff;
  }
  return h == 0 ? 1 : h;
}

/// The pane's rowBuilder for tests: the shipped row for a row that has a wire
/// payload, null for a row it does not, so the pane's own row draws that one.
///
/// [markdown] overrides the markdown hook; without it the pane's own
/// [RowRenderContext.markdownBuilder] is used, and failing that [PaneMarkdown],
/// which is what the pane draws anyway.
RowBuilder shippedRowBuilder({
  Widget Function(BuildContext, String, bool)? markdown,
}) {
  final paneIdByWire = <int, String>{};
  return (context, row, def) {
    final wire = _wire(row, paneIdByWire);
    if (wire == null) return null;
    final rc = RowRenderContext.of(context);
    final host = rc.host;
    final builder = markdown ?? rc.markdownBuilder;
    String? paneId(int id) => paneIdByWire[id];
    return ReevRowClock(
      now: () => kTestRowClock,
      child: ReevConversationRowView(
        row: wire,
        showReasoning: rc.showReasoning,
        assistantTextBuilder: (ctx, md, streaming) =>
            builder?.call(ctx, md, streaming) ?? PaneMarkdown(md),
        onEditUserInput: host.onEditUserMessage == null
            ? null
            : (id) {
                final p = paneId(id);
                if (p != null) host.onEditUserMessage!(p);
              },
        onForkAssistant: host.onForkMessage == null
            ? null
            : (id) {
                final p = paneId(id);
                if (p != null) host.onForkMessage!(p);
              },
        onAssistantFeedback: host.onAssistantFeedback == null
            ? null
            : (id, feedback) async {
                final p = paneId(id);
                if (p == null) return false;
                return host.onAssistantFeedback!(
                    p,
                    feedback == null
                        ? null
                        : AssistantFeedback.values.byName(feedback));
              },
        onRetryStrongerAssistant: host.onRetryStronger == null
            ? null
            : (id) {
                final p = paneId(id);
                if (p != null) host.onRetryStronger!(p);
              },
        retryStrongerRowId: host.retryStrongerRowId == null
            ? null
            : wireRowId(host.retryStrongerRowId!),
      ),
    );
  };
}

/// The wire row for a pane row, or null when the two models do not line up.
///
/// Each null below is a fact about the pane's model, not a shortcut:
/// - workedFor, queued input, workflow run, unknown: invented by the controller
///   (state_session_controller.dart:2155 and neighbours), no wire twin at all.
/// - a pending or failed user row: a client-side send state, no payload.
/// - a failed assistant row: synthesized from the failure itself, the engine
///   deleted the row (see AssistantTextRow's own doc).
/// - subagent, artifact: the pane keeps a title and a start time where the wire
///   view reads subagentType / summaryText / displayName / sizeBytes, so a map
///   would invent the fields the row draws.
Map<String, Object?>? _wire(
    ConversationRow row, Map<int, String> paneIdByWire) {
  Map<String, Object?>? map(String kind, Map<String, Object?> fields) {
    final id = wireRowId(row.id);
    paneIdByWire[id] = row.id;
    return {'rowId': id, 'kind': kind, ...fields};
  }

  switch (row) {
    case UserInputRow r:
      if (r.status != SendStatus.sent) return null;
      return map('userInput', {'text': r.text, 'origin': r.origin});
    case AssistantTextRow r:
      if (r.state == AssistantTextState.failed) return null;
      return map('assistantText', {
        'text': r.markdown,
        'state': r.state.name,
        'hideActions': r.hideActions,
        if (r.feedback != null) 'feedback': r.feedback!.wire,
      });
    case ReasoningRow r:
      return map('reasoning', {
        'text': r.text,
        'state': r.streaming ? 'streaming' : 'complete',
        if (r.durationMs != null) 'durationMs': r.durationMs,
      });
    case ToolCallRow r:
      return map('toolCall', {
        'toolName': r.toolName,
        'status':
            r.running ? 'running' : (r.needsAction ? 'failed' : 'complete'),
        'toolCallId': r.id,
        // The pane hands the tool payload straight to the card builder, so the
        // wire row's display line comes from the payload's own summary keys.
        'inputText': _summary(r.payload),
        if (r.payload['output'] != null) 'output': r.payload['output'],
      });
    case TurnHeaderRow _:
      return map('turnHeader', {'origin': 'user', 'state': 'complete'});
    default:
      return null;
  }
}

/// The one-line summary a tool payload carries, for the shipped row's own card.
String _summary(Map<String, Object?> payload) {
  for (final key in const ['command', 'path', 'pattern', 'query', 'url']) {
    final v = payload[key];
    if (v is String && v.isNotEmpty) return v;
  }
  return '';
}
