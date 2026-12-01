import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import '../interfaces/controller.dart';
import '../l10n/strings.dart';
import '../model/rows.dart';
import 'package:reev_design/reev_design.dart';
import 'bidi.dart';
import 'cua_group.dart';
import 'pane_markdown.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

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
  });
  final RowBuilder? rowBuilder;
  final SessionPaneController? controller;
  final ToolCardBuilder? toolCardBuilder;
  final MarkdownBuilder? markdownBuilder;
  final SessionPaneHost host;
  final bool showReasoning;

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
      rowBuilder != o.rowBuilder;
}

class RowView extends StatelessWidget {
  const RowView(this.row, {super.key});
  final ConversationRow row;

  @override
  Widget build(BuildContext context) {
    final rc = RowRenderContext.of(context);
    final def = _defaultView(context);
    final custom = rc.rowBuilder?.call(context, row, def);
    if (custom == null) return def;
    final r = row;
    if (r is AssistantTextRow && r.timeLabel != null) {
      return Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(9, 6, 9, 6),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          custom,
          _assistantActions(context, r, rc),
        ]),
      );
    }
    return custom;
  }

  Widget _assistantActions(BuildContext context, AssistantTextRow r, RowRenderContext rc) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    return Row(children: [
      _MiniIcon(Icons.content_copy, s.t('copy'), () => Clipboard.setData(ClipboardData(text: r.markdown))),
      if (rc.host.onForkMessage != null)
        _MiniIcon(Icons.call_split, s.t('fork'), () => rc.host.onForkMessage!(r.id)),
      if (rc.host.onAnchorMessage != null)
        _MiniIcon(Icons.anchor, s.t('anchor'), () => rc.host.onAnchorMessage!(r.id)),
      const SizedBox(width: 4),
      SizedBox(width: 64, child: LtrIsland(child: Text(r.timeLabel!, textAlign: TextAlign.start, maxLines: 1, style: TextStyle(fontSize: 11.5, color: colors.foregroundSubtle)))),
    ]);
  }

  Widget _defaultView(BuildContext context) {
    final rc = RowRenderContext.of(context);
    final s = PaneStrings.of(context);
    final th = Theme.of(context);
    final colors = context.colors;
    return switch (row) {
      TurnHeaderRow() => const SizedBox(height: 8),
      UserInputRow r => Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
          Container(
            margin: const EdgeInsetsDirectional.fromSTEB(48, 8, 10, 0),
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            decoration: BoxDecoration(
              color: colors.input,
              border: Border.all(color: colors.inputBorder),
              // original: flat end edge, radius on the start side only
              borderRadius: const BorderRadiusDirectional.only(
                topStart: Radius.circular(12),
                bottomStart: Radius.circular(12),
                bottomEnd: Radius.circular(12),
              ),
            ),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              AutoDirText(r.text, style: TextStyle(fontSize: 13, height: 1.5, color: colors.foreground)),
              if (r.status == SendStatus.failed)
                Text(s.t('failed'), style: TextStyle(color: colors.destructive)),
            ]),
          ),
          SizedBox(
            height: 37,
            child: OverflowBox(
              alignment: AlignmentDirectional.topEnd,
              maxHeight: 40,
              child: Transform.translate(
                offset: Offset(Directionality.of(context) == TextDirection.rtl ? -12 : 12, -2),
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  _MiniIcon(Icons.content_copy, s.t('copy'), () => Clipboard.setData(ClipboardData(text: r.text))),
                  if (rc.host.onEditUserMessage != null)
                    Transform.translate(
                      offset: Offset(Directionality.of(context) == TextDirection.rtl ? 12 : -12, 0),
                      child: _MiniIcon(Icons.edit_outlined, s.t('edit'), () => rc.host.onEditUserMessage!(r.id)),
                    ),
                ]),
              ),
            ),
          ),
        ]),
      QueuedInputRow r => _QueuedCard(r),
      WorkedForRow r => _WorkedFor(r),
      AssistantTextRow r => Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 17, 9, 6),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            rc.markdownBuilder?.call(context, r.markdown, r.streaming) ?? PaneMarkdown(r.markdown),
            if (r.streaming) const _Caret(),
            if (r.interrupted) _InterruptedNote(s.t('interrupted')),
            if (r.timeLabel != null && !r.streaming) _assistantActions(context, r, rc),
          ]),
        ),
      ReasoningRow r => rc.showReasoning
          ? Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 12, 4),
              child: AutoDirText('${s.t('reasoning')}: ${r.text}',
                  style: th.textTheme.bodySmall
                      ?.copyWith(fontStyle: FontStyle.italic)))
          : const SizedBox.shrink(),
      ToolCallRow r => Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 0, 9, 0),
          child: rc.toolCardBuilder?.call(context, r) ?? toolRowsFor(context, [r], segmentRunning: r.running),
        ),
      SubagentRow r => _tapCard(r.id, Icons.account_tree_outlined, r.title,
          rc.host.onOpenSubagent),
      ArtifactRow r => _tapCard(
          r.id, Icons.description_outlined, r.title, rc.host.onOpenArtifact),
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
      UnknownRow() => const SizedBox.shrink(),
    };
  }

  Widget _tapCard(String id, IconData icon, String title, void Function(String)? cb) =>
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 12, 4),
        child: Card(
          child: ListTile(
            leading: Icon(icon),
            title: Text(title),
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
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 28),
      child: Row(children: [
        SizedBox(
          width: 16,
          height: 16,
          child: row.running
              ? CircularProgressIndicator(strokeWidth: 1.5, color: c.foregroundSubtle)
              : Icon(Icons.build_outlined, size: 14, color: c.foregroundSubtle),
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
    );
  }
}

/// Finished/live turn group (user ruling: ONE group per reply holding all
/// tool rows; collapsed once the response ends, no hairline divider). Renders
/// through the integrated reev_tool_cards ToolRowList with the
/// "Worked for N s / Working for N s" header; non-tool items (rare) render
/// below via RowView.
class _WorkedFor extends StatelessWidget {
  const _WorkedFor(this.row);
  final WorkedForRow row;
  @override
  Widget build(BuildContext context) {
    final toolItems = row.items.whereType<ToolCallRow>().toList();
    final other = row.items.where((r) => r is! ToolCallRow).toList();
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (toolItems.isNotEmpty)
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(9, 0, 9, 0),
          child: toolRowsFor(context, toolItems,
              segmentRunning: row.running,
              turn: tc.TurnInfo(
                  row.running ? tc.TurnState.working : tc.TurnState.worked,
                  duration: row.seconds > 0 ? Duration(seconds: row.seconds) : null,
                  defaultOpen: row.running)),
        ),
      for (final r in other) RowView(r),
    ]);
  }
}

/// Adapts pane timeline rows to reev_tool_cards and renders them through
/// ToolRowList (integrated tool-rows package; user ruling: plain name-only
/// rows, tight spacing, collapsed once the response ends). Consecutive
/// official computer-use rows fold into one nested CUA group
/// (ToolCallBlocks/renderers/cua-group.tsx) inside the turn wrapper.
Widget toolRowsFor(BuildContext context, List<ToolCallRow> rows,
    {bool segmentRunning = false, tc.TurnInfo? turn}) {
  final locale = Localizations.localeOf(context).languageCode;
  final registry = tc.ToolRendererRegistry();
  final ctx = tc.ToolContext(l10n: tc.ToolStrings(locale));
  if (!rows.any(isCuaToolRow)) {
    return tc.ToolRowList(
      rows: [for (final r in rows) adaptToolRow(r)],
      registry: registry,
      ctx: ctx,
      segmentRunning: segmentRunning,
      nameOnly: true,
      turn: turn,
    );
  }
  final segments = <Widget>[];
  var buf = <ToolCallRow>[];
  void flush() {
    if (buf.isEmpty) return;
    segments.add(tc.ToolRowList(
      rows: [for (final r in buf) adaptToolRow(r)],
      registry: registry,
      ctx: ctx,
      segmentRunning: segmentRunning,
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
        rows: [for (final k in kids) adaptToolRow(k)],
        registry: registry,
        ctx: ctx,
        segmentRunning: segmentRunning,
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
      display: t.display ?? tc.ToolDisplayMode.liveBar,
      barTitle: _liveTitle(rows, registry, ctx),
      l10n: ctx.l10n,
      child: list);
}

/// Last running card's title (or the last card's), matching tool-cards'
/// private _liveTitle for the turn live bar.
String? _liveTitle(
    List<ToolCallRow> rows, tc.ToolRendererRegistry reg, tc.ToolContext ctx) {
  if (rows.isEmpty) return null;
  final specs = [for (final r in rows) reg.build(adaptToolRow(r), ctx)];
  final spec = specs.lastWhere((s) => s.isRunning, orElse: () => specs.last);
  final t = '${spec.kindLabel} ${spec.primaryText}'.trim();
  return t.isEmpty ? null : t;
}

/// Pane ToolCallRow -> tool-cards ToolCallRow. The pane payload is sparse;
/// read fields defensively and fall back to a plain running/success row.
tc.ToolCallRow adaptToolRow(ToolCallRow r) => tc.ToolCallRow(
      toolCallId: r.id,
      toolName: r.toolName,
      status: r.running
          ? tc.ToolRowStatus.running
          : r.payload['error'] != null
              ? tc.ToolRowStatus.error
              : tc.ToolRowStatus.success,
      inputText: r.payload['input'] as String?,
      outputText: r.payload['output'] as String?,
      errorMessage: r.payload['error'] as String?,
      outputPreview: r.payload['preview'] as String?,
    );

/// 16px glyph with a 44px hit area (original: copy / pencil / fork / anchor).
class _MiniIcon extends StatelessWidget {
  const _MiniIcon(this.icon, this.tooltip, this.onTap);
  final IconData icon;
  final String tooltip;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => SizedBox(
        width: 40,
        height: 40,
        child: IconButton(
          tooltip: tooltip,
          padding: EdgeInsets.zero,
          onPressed: onTap,
          icon: Icon(icon, size: 16, color: context.colors.foregroundSubtle),
        ),
      );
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
    return Padding(
      padding: const EdgeInsets.fromLTRB(9, 8, 9, 8),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.input,
          border: Border.all(color: c.inputBorder),
          borderRadius: BorderRadius.circular(20),
        ),
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(14, 12, 6, 4),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Text(row.text, style: TextStyle(fontSize: 13, height: 1.5, color: c.foreground)),
            const SizedBox(height: 8),
            Row(children: [
              _MiniIcon(Icons.add, s.t('attach'), () {}),
              const Spacer(),
              _MiniIcon(Icons.close, s.t('cancel'), () => pane?.cancelQueued(row.id)),
              _MiniIcon(Icons.arrow_upward, s.t('sendNow'), () => pane?.sendQueued(row.id)),
            ]),
          ]),
        ),
      ),
    );
  }
}

/// Blinking caret under streaming text.
class _Caret extends StatefulWidget {
  const _Caret();
  @override
  State<_Caret> createState() => _CaretState();
}

class _CaretState extends State<_Caret> with SingleTickerProviderStateMixin {
  late final AnimationController _c =
      AnimationController(vsync: this, duration: const Duration(milliseconds: 900))..repeat(reverse: true);
  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Padding(
        key: const Key('streaming-caret'),
        padding: const EdgeInsets.only(top: 4),
        child: FadeTransition(
          opacity: Tween(begin: 0.25, end: 1.0).animate(_c),
          child: Container(
              width: 8, height: 8, decoration: BoxDecoration(shape: BoxShape.circle, color: context.colors.foregroundSubtle)),
        ),
      );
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
