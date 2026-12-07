import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import '../l10n/strings.dart';
import '../model/rows.dart';
import 'group_open_memo.dart';

/// Official computer-use tool prefixes (original OFFICIAL_CUA_TOOL_PREFIXES
/// in v4/conversationCuaGroups.ts). Only these fold into a CUA group.
const cuaToolPrefixes = [
  'mcp__computer-use__',
  'mcp__plugin_zcode-cua_computer-use__',
];

bool isCuaToolRow(ToolCallRow r) =>
    cuaToolPrefixes.any((p) => r.toolName.startsWith(p));

/// Nested computer-use group inside the work group (original
/// ToolCallBlocks/renderers/cua-group.tsx): collapsible header with the
/// latest tool summary while running, "Computer Use" once complete, live
/// event count, and a max-288px stick-to-bottom viewport of nested rows.
class CuaGroupView extends StatefulWidget {
  const CuaGroupView(
      {super.key,
      required this.rows,
      required this.running,
      required this.childBuilder});
  final List<ToolCallRow> rows;
  final bool running;

  /// Renders the nested tool rows (pane supplies toolRowsFor without CUA
  /// folding so children render as plain cards).
  final Widget Function(BuildContext, List<ToolCallRow>) childBuilder;

  @override
  State<CuaGroupView> createState() => _CuaGroupViewState();
}

class _CuaGroupViewState extends State<CuaGroupView> {
  late bool _open = widget.running;
  final _scroll = ScrollController();
  bool _stick = true;

  static const _threshold = 8.0;

  bool get _atBottom =>
      !_scroll.hasClients ||
      _scroll.position.maxScrollExtent - _scroll.position.pixels <= _threshold;

  void _follow() {
    if (!_stick || !_scroll.hasClients) return;
    _scroll.jumpTo(_scroll.position.maxScrollExtent);
  }

  GroupOpenStore? _memo;
  String get _memoKey => 'cua:${widget.rows.first.id}';

  @override
  void initState() {
    super.initState();
    // A group the reader toggled comes back as they left it after the lazy
    // list disposed its row (same memo the turn groups use).
    _memo = GroupOpenMemo.maybeOf(context);
    final saved = _memo?.get(_memoKey);
    if (saved != null) _open = saved.open;
    _scroll.addListener(() => _stick = _atBottom);
  }

  @override
  void didUpdateWidget(CuaGroupView old) {
    super.didUpdateWidget(old);
    // Stick to bottom only when the user is already there; scrolling up to
    // read history must not be yanked back by streaming content.
    if (old.running && !widget.running) {
      _open = false;
    } else if (!old.running && widget.running) {
      _open = true;
    }
    if (old.rows.length != widget.rows.length) {
      scheduleMicrotask(
          () => WidgetsBinding.instance.addPostFrameCallback((_) => _follow()));
    }
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final s = PaneStrings.of(context);
    final locale = Localizations.localeOf(context).languageCode;
    final last = widget.rows.last;
    final summary = widget.running ? tc.cuaSummary(_adapt(last), locale) : null;
    final n = widget.rows.length;
    final events = tc.cuaT(locale, 'GroupEvent', {'count': n});
    final title = widget.running
        ? (summary == null || summary.generic
            ? s.t('cuaGroupLabel')
            : '${summary.appName} · ${summary.description}')
        : s.t('cuaGroupLabel');
    return Container(
      margin: const EdgeInsetsDirectional.only(top: 2, bottom: 2),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: context.shape.mdRadius,
        border: Border.all(color: c.border),
      ),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        GestureDetector(
          key: const Key('cua-group-toggle'),
          behavior: HitTestBehavior.opaque,
          onTap: () {
            setState(() => _open = !_open);
            _memo?.set(_memoKey, open: _open, userTouched: true);
          },
          child: Semantics(
            button: true,
            expanded: _open,
            label: title,
            child: Container(
              constraints: const BoxConstraints(minHeight: 48),
              padding: const EdgeInsetsDirectional.fromSTEB(10, 6, 8, 6),
              child: Row(children: [
                Icon(
                  widget.running ? Icons.monitor_outlined : Icons.monitor,
                  size: 16,
                  color: c.foregroundSubtle,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: type.sm.copyWith(color: c.foreground)),
                ),
                Text('· $events',
                    style: type.xs.copyWith(color: c.foregroundSubtle)),
                const SizedBox(width: 4),
                Icon(_open ? Icons.expand_less : Icons.expand_more,
                    size: 18, color: c.foregroundSubtle),
              ]),
            ),
          ),
        ),
        if (_open)
          Container(
            margin: const EdgeInsetsDirectional.fromSTEB(10, 0, 10, 8),
            decoration: BoxDecoration(
              border: BorderDirectional(start: BorderSide(color: c.border)),
            ),
            padding: const EdgeInsetsDirectional.only(start: 12),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 288),
              child: SingleChildScrollView(
                key: const Key('cua-group-viewport'),
                controller: _scroll,
                physics: const ClampingScrollPhysics(),
                child: widget.childBuilder(context, widget.rows),
              ),
            ),
          ),
      ]),
    );
  }

  static tc.ToolCallRow _adapt(ToolCallRow r) => tc.ToolCallRow(
        toolCallId: r.id,
        toolName: r.toolName,
        status: r.running ? tc.ToolRowStatus.running : tc.ToolRowStatus.success,
        input: r.payload,
        inputText: '',
      );
}
