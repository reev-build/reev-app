import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../l10n/app_localization.dart';
import 'markdown_context.dart';
import 'mermaid_wiring.dart';

/// Port of the original lib/planToolCall.ts: the plan markdown lives in the
/// tool call input (`plan` / `text` / `content`, or a bare string), falling
/// back to inputText JSON, then to the output.
String? extractPlanMarkdown(Object? source) {
  if (source is String && source.trim().isNotEmpty) return source.trim();
  if (source is Map) {
    for (final k in const ['plan', 'text', 'content']) {
      final v = source[k];
      if (v is String && v.trim().isNotEmpty) return v.trim();
    }
  }
  return null;
}

/// Live plan detail for one tool call: re-extracts on every snapshot so the
/// pane follows plan edits (original PlanDetailSidePane liveMarkdown).
String? planMarkdownForRow(Map<dynamic, dynamic> r) {
  final fromInput = extractPlanMarkdown(r['input']);
  if (fromInput != null) return fromInput;
  final inputText = r['inputText'];
  if (inputText is String && inputText.trim().isNotEmpty) {
    try {
      final decoded = jsonDecode(inputText);
      final m = extractPlanMarkdown(decoded);
      if (m != null) return m;
    } catch (_) {/* partial JSON while streaming */}
  }
  return extractPlanMarkdown(r['output']);
}

/// Side-pane plan tab (original app-shell/PlanDetailSidePane.tsx): the full
/// plan markdown in a scrollable pane, live from the conversation snapshot,
/// falling back to the markdown captured when the tab was opened.
class PlanDetailPane extends ConsumerWidget {
  const PlanDetailPane({
    super.key,
    required this.sessionId,
    required this.toolCallId,
    this.initialMarkdown,
  });

  final String sessionId;
  final String toolCallId;
  final String? initialMarkdown;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final st = ref.watch(rs.conversationProvider(sessionId));
    var md = initialMarkdown;
    for (final r in st.snapshot?.rows.window ?? const <rs.Row>[]) {
      if (r['kind'] == 'toolCall' &&
          ('${r['toolCallId']}' == toolCallId || '${r['rowId']}' == toolCallId)) {
        md = planMarkdownForRow(r) ?? md;
      }
    }
    final colors = context.colors;
    final text = md ?? '';
    return ColoredBox(
      color: colors.background,
      child: text.isEmpty
          ? Center(
              child: Padding(
                padding: const EdgeInsets.all(24),
                child: Text(
                  // No dedicated key in the original for a missing plan; the
                  // pane is always opened with content, so this is only a
                  // disconnected/offline fallback.
                  context.r.commandCenterNoResults,
                  textAlign: TextAlign.center,
                  style: context.typography.sm
                      .copyWith(color: colors.foregroundSubtle),
                ),
              ),
            )
          : SingleChildScrollView(
              // Original: px-4 py-4, max-w-4xl centred.
              padding: const EdgeInsets.all(16),
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 896),
                  child: MarkdownView(
                    text: text,
                    context: markdownContextFor(
                        Localizations.localeOf(context).languageCode,
                        ref.read(tableSaverProvider),
                        mermaid: ref.read(mermaidServiceProvider)),
                  ),
                ),
              ),
            ),
    );
  }
}
