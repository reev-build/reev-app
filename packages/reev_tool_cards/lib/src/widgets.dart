import 'package:material_ui/material_ui.dart';
import 'dart:convert';
import 'package:flutter/services.dart';
import 'builders.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_icons/reev_file_icons.dart';
import 'grouper.dart';
import 'model.dart';
import 'registry.dart';
import 'spec.dart';
import 'theme.dart';
import 'identity.dart';
import 'turn_group.dart';
import 'workflow_run.dart';
import 'cua.dart';
import 'workflow_create.dart';

/// Bounded LRU of expanded state keyed by toolCallId (no global ever-growing map).
class OpenStateStore {
  final int capacity;
  final _m = <String, bool>{};
  OpenStateStore({this.capacity = 200});
  bool? get(String id) {
    final v = _m.remove(id);
    if (v != null) _m[id] = v;
    return v;
  }

  void set(String id, bool open) {
    _m.remove(id);
    _m[id] = open;
    while (_m.length > capacity) {
      _m.remove(_m.keys.first);
    }
  }

  int get length => _m.length;
}

const int kPreviewChars = 4000;

class ToolCard extends StatefulWidget {
  final ToolCardSpec spec;
  final String id;
  final OpenStateStore? store;
  final void Function(String)? onSummaryAction;
  /// Body for BodyKind.children (Explore/Execute/Changes groups).
  final Widget? childrenBody;
  /// Children inside Explore groups render without a leading icon (original showIcon=false).
  final bool showIcon;
  /// Icon + tool name only (user ruling 8:14 PM). Details live in the expanded body.
  final bool nameOnly;
  /// Row min height. 28 = tight list; the whole row is the tap target.
  final double rowHeight;
  const ToolCard(
      {super.key,
      required this.spec,
      required this.id,
      this.store,
      this.onSummaryAction,
      this.childrenBody,
      this.showIcon = true,
      this.nameOnly = false,
      this.rowHeight = 44});
  @override
  State<ToolCard> createState() => _ToolCardState();
}

class _ToolCardState extends State<ToolCard> {
  late bool _open;
  @override
  void initState() {
    super.initState();
    _open = widget.store?.get(widget.id) ??
        widget.spec.autoOpen;
  }

  @override
  void didUpdateWidget(ToolCard old) {
    super.didUpdateWidget(old);
    final s = widget.spec;
    if (old.spec.status != s.status &&
        s.autoCollapseOnComplete &&
        (s.status == CardStatus.done) &&
        widget.store?.get(widget.id) == null) {
      _open = false;
    }
  }

  void _toggle() {
    setState(() => _open = !_open);
    widget.store?.set(widget.id, _open);
  }


  // Container-width rule of the original (@max-[360px]): hide the kind label.
  @override
  Widget build(BuildContext context) => LayoutBuilder(
      builder: (context, bc) => _buildRow(context, bc.maxWidth < 360));

  Widget _buildRow(BuildContext context, bool narrow) {
    final c = ToolCardTheme.of(context);
    final s = widget.spec;
    final ltr = s.forceLtr;
    TextStyle mono(Color col, double sz) => TextStyle(
        color: col,
        fontSize: sz,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    final showSecondary =
        s.secondaryText != null && !(s.hideSecondaryWhenOpen && _open);
    final primaryStr = _open && s.expandedPrimaryText != null
        ? s.expandedPrimaryText!
        : s.primaryText;
    final run = s.isRunning;
    final white = const Color(0xFFFFFFFF);
    Color tc(Color normal) => run ? white : normal;
    Widget primary = Text(
      primaryStr,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      textDirection: ltr ? TextDirection.ltr : firstStrongDirection(primaryStr),
      style: TextStyle(color: tc(c.subtle)),
    );
    // Original ToolSummaryRow: plain inline row (icon + text), no background or
    // border. Running = shimmer sweeping the whole text; done = static.
    final lead = <Widget>[
      if (s.kindLabel.isNotEmpty && (widget.nameOnly || !narrow))
        ConstrainedBox(
            constraints: BoxConstraints(minWidth: 0),
            child: Text(s.kindLabel,
                style: TextStyle(color: tc(c.subtle), fontWeight: FontWeight.w500))),
      if (s.kindDetail != null) ...[
        const SizedBox(width: 8),
        Text(s.kindDetail!, style: TextStyle(color: tc(c.subtle))),
      ],
      if (!widget.nameOnly && s.separator && primaryStr.isNotEmpty) ...[
        const SizedBox(width: 8),
        Text('\u00b7', style: TextStyle(color: tc(c.subtle))),
      ],
      const SizedBox(width: 5),
    ];
    final tail = <Widget>[
      if (!widget.nameOnly && primaryStr.isNotEmpty)
        Flexible(
          child: s.summaryActionId != null && widget.onSummaryAction != null
              ? GestureDetector(
                  onTap: () => widget.onSummaryAction!(s.summaryActionId!),
                  child: primary)
              : primary,
        ),
      if (!widget.nameOnly && showSecondary) ...[
        const SizedBox(width: 8),
        Flexible(
            child: Text(s.secondaryText!,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                textDirection: s.secondaryMono || ltr
                    ? TextDirection.ltr
                    : firstStrongDirection(s.secondaryText!),
                style: s.secondaryMono
                    ? mono(tc(c.subtlest), 12.5)
                    : TextStyle(color: tc(c.subtle)))),
      ],
    ];
    Widget seg(List<Widget> kids) => ShimmerMask(
        running: run,
        strong: c.foreground,
        child: Row(mainAxisSize: MainAxisSize.min, children: kids));
    // Mixed app-label + LTR value ("قراءة src/app.ts"): one Text.rich, not a Row of Texts.
    final mixedSingle = !widget.nameOnly &&
        ltr &&
        !s.fileChip &&
        s.kindDetail == null &&
        !s.separator &&
        s.kindLabel.isNotEmpty &&
        !narrow &&
        primaryStr.isNotEmpty &&
        !showSecondary &&
        s.summaryActionId == null;
    final row = Row(mainAxisSize: MainAxisSize.min, children: [
      if (s.icon != null && widget.showIcon) ...[
        Icon(s.icon, size: 16, color: c.subtlest),
        const SizedBox(width: 8),
      ],
      if (!widget.nameOnly && s.fileChip && primaryStr.isNotEmpty) ...[
        seg(lead),
        FileExtIcon(name: primaryStr),
        const SizedBox(width: 4),
        Flexible(child: seg(tail)),
      ] else if (mixedSingle)
        Flexible(
            child: ShimmerMask(
                running: run,
                strong: c.foreground,
                child: Text.rich(
                    TextSpan(children: [
                      TextSpan(
                          text: s.kindLabel,
                          style: TextStyle(
                              color: tc(c.subtlest), fontWeight: FontWeight.w500)),
                      const TextSpan(text: '  '),
                      // LTR island (LRI..PDI): never reversed by the surrounding RTL run.
                      TextSpan(
                          text: '\u2066$primaryStr\u2069',
                          style: TextStyle(color: tc(c.subtlest))),
                    ]),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis)))
      else
        Flexible(child: seg([...lead, ...tail])),
      if (!widget.nameOnly && s.diffCount != null) ...[
        const SizedBox(width: 8),
        ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 64),
            child: Text.rich(
            TextSpan(children: [
              for (final p in s.diffCount!.split(' '))
                TextSpan(
                    text: p == s.diffCount!.split(' ').first ? p : ' $p',
                    style: TextStyle(
                        color: p.startsWith('-') ? c.destructive : c.success)),
            ]),
            textDirection: TextDirection.ltr,
            style: mono(c.success, 12.5))),
      ],
      if (s.showFailureStatus && s.status == CardStatus.failed) ...[
        const SizedBox(width: 8),
        _FailedWord(label: s.statusLabel, error: s.errorText, color: c.subtle),
      ],
      if (s.hasBody) ...[
        const SizedBox(width: 4),
        AnimatedRotation(
            // One mechanism only: Icons.chevron_right mirrors itself in RTL
            // (points left when closed); open rotates it to point down in both.
            turns: _open
                ? (Directionality.of(context) == TextDirection.rtl ? -0.25 : 0.25)
                : 0,
            duration: const Duration(milliseconds: 200),
            child: Icon(Icons.chevron_right, size: 16, color: c.subtlest)),
      ],
    ]);
    final header = Semantics(
      button: s.hasBody,
      label: '${s.kindLabel} ${s.primaryText} ${s.statusLabel}'
          .replaceAll(RegExp('[\u200e\u200f\u202a-\u202e\u2066-\u2069]'), ''),
      child: InkWell(
        onTap: s.hasBody
            ? _toggle
            : (s.summaryActionId != null && widget.onSummaryAction != null
                ? () => widget.onSummaryAction!(s.summaryActionId!)
                : null),
        child: ConstrainedBox(
            constraints: BoxConstraints(minHeight: widget.rowHeight),
            child: Align(alignment: AlignmentDirectional.centerStart, child: row)),
      ),
    );
    return RepaintBoundary(
        child: DefaultTextStyle.merge(
      style: context.typography.base.copyWith(fontSize: 13),
      child: Padding(
          padding: const EdgeInsetsDirectional.symmetric(vertical: 0),
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                header,
                ToolCollapsible(
                  open: _open && s.hasBody,
                  child: Padding(
                      padding: const EdgeInsets.only(top: 8),
                      child: ToolCardBody(spec: s, children: widget.childrenBody)),
                ),
              ])),
    ));
  }
}

class _FailedWord extends StatelessWidget {
  final String label;
  final String? error;
  final Color color;
  const _FailedWord({required this.label, this.error, required this.color});
  @override
  Widget build(BuildContext context) {
    final w = Text(label,
        style: TextStyle(
            color: color,
            decoration: TextDecoration.underline,
            decorationStyle: TextDecorationStyle.dotted,
            decorationColor: color));
    if (error == null || error!.isEmpty) return w;
    return Tooltip(
      message: error!.length > 600 ? '${error!.substring(0, 600)}…' : error!,
      triggerMode: TooltipTriggerMode.tap,
      showDuration: const Duration(seconds: 6),
      child: GestureDetector(
          onLongPress: () => Clipboard.setData(ClipboardData(text: error!)),
          child: w),
    );
  }
}

class ToolCardBody extends StatelessWidget {
  final ToolCardSpec spec;
  final Widget? children;
  const ToolCardBody({super.key, required this.spec, this.children});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = ToolStrings(Directionality.of(context) == TextDirection.rtl ? 'ar' : 'en');
    TextStyle mono(Color col) => TextStyle(
        color: col,
        fontSize: 13,
        height: 20 / 13,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    final kids = <Widget>[];
    switch (spec.bodyKind) {
      case BodyKind.execute:
        return _ExecutePanel(spec: spec, l: l);
      case BodyKind.mcp:
        return McpBody(spec: spec, l: l);
      case BodyKind.workflowRuns:
        return WorkflowRunListBody(
            list: spec.bodyData.first as WorkflowRunList, l: WorkflowStrings(l.locale));
      case BodyKind.workflowRun:
        return WorkflowRunBody(
            run: spec.bodyData.first as WorkflowRunView, l: WorkflowStrings(l.locale));
      case BodyKind.children:
        return children ?? const SizedBox.shrink();
      case BodyKind.questions:
        return _TreeIndent(
            child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
              for (final q in spec.questions)
                Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Text(q,
                        style: TextStyle(
                            color: c.foreground,
                            fontWeight: FontWeight.w500,
                            height: 20 / 13))),
              if (spec.questions.isEmpty)
                Text(l.t('noAnswer'), style: TextStyle(color: c.subtle)),
            ]));
      case BodyKind.diff:
        kids.add(DiffView(hunks: spec.bodyData.cast<DiffHunk>()));
      case BodyKind.workflowCreate:
        kids.add(CreateWorkflowBody(
            view: spec.bodyData.first as CreateWorkflowView,
            l: WorkflowStrings(l.locale)));
      case BodyKind.snippet:
        kids.add(SnippetBody(
            view: spec.bodyData.first as SnippetView,
            l: WorkflowStrings(l.locale)));
      case BodyKind.resolveQuestion:
        kids.add(ResolveQuestionBody(
            view: spec.bodyData.first as ResolveQuestionView,
            l: WorkflowStrings(l.locale)));
      case BodyKind.savedWorkflows:
        kids.add(SavedWorkflowListBody(
            view: spec.bodyData.first as SavedWorkflowListView,
            l: WorkflowStrings(l.locale)));
      case BodyKind.cuaDetails:
        kids.add(CuaDetailsBody(
            view: spec.bodyData.first as CuaDetailsView,
            l: CuaStrings(l.locale)));
      case BodyKind.todo:
        return ReevFakeGlass(
          borderRadius: BorderRadius.circular(20),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
          child: TodoList(items: spec.bodyData.cast<Map<String, String>>()),
        );
      case BodyKind.keyValue:
        kids.add(KeyValueTable(rows: spec.bodyData.cast<List<String>>()));
        if ((spec.bodyText ?? '').isNotEmpty)
          kids.add(CappedText(text: spec.bodyText!, mono: true));
      case BodyKind.code:
        if ((spec.bodyText ?? '').isNotEmpty)
          kids.add(CappedText(text: spec.bodyText!, mono: true));
      case BodyKind.text:
        if ((spec.bodyText ?? '').isNotEmpty)
          kids.add(CappedText(text: spec.bodyText!, mono: false));
      default:
        break;
    }
    if (spec.truncated) {
      kids.add(Text(l.t('truncated'),
          style: TextStyle(color: c.warning, fontSize: 11)));
    }
    if (spec.errorText != null && spec.errorText!.isNotEmpty) {
      kids.add(Container(
        padding: const EdgeInsets.all(8),
        decoration: BoxDecoration(
            color: c.destructive.withValues(alpha: 0.1),
            borderRadius: BorderRadius.circular(8)),
        child: SelectableText(spec.errorText!,
            textDirection: TextDirection.ltr,
            style: mono(c.destructive)),
      ));
    }
    return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch, children: kids);
  }
}

/// Original ExecuteCommand + ExecuteOutput: `space-y-3 rounded-xl border bg-panel px-4 py-3`.
class _ExecutePanel extends StatefulWidget {
  final ToolCardSpec spec;
  final ToolStrings l;
  const _ExecutePanel({required this.spec, required this.l});
  @override
  State<_ExecutePanel> createState() => _ExecutePanelState();
}

class _ExecutePanelState extends State<_ExecutePanel> {
  bool _full = false;
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final s = widget.spec;
    final cmd = s.bodyData.isNotEmpty ? s.bodyData.first as String : '';
    TextStyle mono(Color col) => TextStyle(
        color: col,
        fontSize: 13,
        height: 20 / 13,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    var out = s.bodyText ?? '';
    if (out.length > kPreviewChars) out = out.substring(out.length - kPreviewChars);
    final long = cmd.split('\n').length > 3 || cmd.length > 180;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: ReevFakeGlass(
        borderRadius: BorderRadius.circular(14),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            if (cmd.isNotEmpty)
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(r'$ ', style: mono(c.success).copyWith(fontWeight: FontWeight.w700)),
                Expanded(
                    child: ConstrainedBox(
                  constraints: BoxConstraints(maxHeight: _full ? 200 : 60),
                  child: SingleChildScrollView(
                      physics: _full ? null : const NeverScrollableScrollPhysics(),
                      child: Text(cmd,
                          maxLines: _full ? null : 3,
                          overflow: _full ? null : TextOverflow.ellipsis,
                          style: mono(c.foreground))),
                )),
              ]),
            if (long)
              GestureDetector(
                onTap: () => setState(() => _full = !_full),
                child: Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: Text(_full ? widget.l.t('collapse') : widget.l.t('showFullCommand'),
                        style: TextStyle(color: c.subtlest, fontSize: 13))),
              ),
            const SizedBox(height: 8),
            Divider(height: 1, thickness: 1, color: c.border.withValues(alpha: 0.25)),
            const SizedBox(height: 8),
            ShaderMask(
              blendMode: BlendMode.dstIn,
              shaderCallback: (r) => LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: const [Color(0xFFFFFFFF), Color(0xFFFFFFFF), Color(0x00FFFFFF)],
                stops: [0, (1 - 24 / (r.height == 0 ? 1 : r.height)).clamp(0.0, 1.0), 1],
              ).createShader(r),
              child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 100),
              child: SingleChildScrollView(
                reverse: s.isRunning,
                child: SizedBox(
                  width: double.infinity,
                  child: Text(out.isEmpty ? widget.l.t('noOutput') : out,
                      style: mono(c.subtle).copyWith(fontSize: 12.5)),
                ),
              ),
            )),
            if (s.truncated)
              Text(widget.l.t('truncated'),
                  style: TextStyle(color: c.warning, fontSize: 11)),
          ]),
        ),
      ),
    );
  }
}

/// Never puts a huge string in one Text: preview is capped, "show more" pages in.
class CappedText extends StatefulWidget {
  final String text;
  final bool mono;
  const CappedText({super.key, required this.text, required this.mono});
  @override
  State<CappedText> createState() => _CappedTextState();
}

class _CappedTextState extends State<CappedText> {
  int _limit = kPreviewChars;
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final t = widget.text;
    final shown = t.length > _limit ? t.substring(0, _limit) : t;
    const l = ToolStrings('en');
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Container(
        constraints: const BoxConstraints(maxHeight: 320),
        padding: const EdgeInsets.all(8),
        color: widget.mono ? c.codeBg : null,
        child: SingleChildScrollView(
          child: SelectableText(shown,
              textDirection: widget.mono ? TextDirection.ltr : null,
              style: widget.mono
                  ? TextStyle(
                      color: c.foreground,
                      fontSize: 12,
                      fontFamily: ReevTypography.monoFamily,
                      package: 'reev_design',
                      fontFamilyFallback: ReevTypography.monoFallback)
                  : TextStyle(color: c.foreground, fontSize: 12)),
        ),
      ),
      if (t.length > _limit)
        TextButton(
            onPressed: () => setState(() => _limit += kPreviewChars),
            child: Text('${l.t('showMore')} (${t.length - _limit})')),
      Align(
        alignment: AlignmentDirectional.centerEnd,
        child: IconButton(
          visualDensity: VisualDensity.compact,
          tooltip: l.t('copy'),
          icon: Icon(Icons.copy, size: 14, color: c.subtle),
          onPressed: () => Clipboard.setData(ClipboardData(text: t)),
        ),
      ),
    ]);
  }
}

class DiffView extends StatelessWidget {
  final List<DiffHunk> hunks;
  const DiffView({super.key, required this.hunks});

  // Tabs render at a fixed width of 4 columns, matching the original app.
  static String _expand(String s) => s.replaceAll('\t', '    ');

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final style = TextStyle(
        color: c.foreground,
        fontSize: 11.5,
        height: 16.5 / 11.5,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    final gutterStyle = style.copyWith(color: c.subtlest, fontSize: 10.5);
    final headStyle = style.copyWith(color: c.subtle);

    // Flatten hunks into rows: header, or content with old/new line numbers.
    final rows = <(String?, String?, String, int?)>[]; // (oldNo, newNo, text, kind)
    for (final h in hunks) {
      rows.add((null, null, '@@ -${h.oldStart} +${h.newStart} @@', null));
      var oldNo = h.oldStart, newNo = h.newStart;
      for (final l in h.lines) {
        final body = _expand(l.substring(1));
        if (l.startsWith('+')) {
          rows.add((null, '${newNo++}', body, 1));
        } else if (l.startsWith('-')) {
          rows.add(('${oldNo++}', null, body, -1));
        } else {
          rows.add(('${oldNo++}', '${newNo++}', body, 0));
        }
      }
    }

    // Gutter width from the largest line number; content width from the
    // longest line, so one horizontal scroll fits every row.
    var maxNo = 0;
    for (final r in rows) {
      for (final n in [r.$1, r.$2]) {
        if (n != null && int.parse(n) > maxNo) maxNo = int.parse(n);
      }
    }
    final tp = TextPainter(textDirection: TextDirection.ltr);
    double w(TextStyle s, String t) {
      tp.text = TextSpan(text: t, style: s);
      tp.layout();
      return tp.width;
    }

    final digits = maxNo.toString().length;
    final gutterW = w(gutterStyle, '9' * digits) + 10;
    var contentW = 0.0;
    for (final r in rows) {
      final cw = w(r.$4 == null ? headStyle : style, ' ${r.$3}');
      if (cw > contentW) contentW = cw;
    }

    return LayoutBuilder(builder: (context, bc) {
      final rowW = [bc.maxWidth, gutterW * 2 + contentW + 20]
          .reduce((a, b) => a > b ? a : b);
      return ReevFakeGlass(
        borderRadius: BorderRadius.circular(14),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(13),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 260),
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: SizedBox(
                  width: rowW,
                  child: ListView.builder(
                    shrinkWrap: true,
                    itemCount: rows.length,
                    itemBuilder: (_, i) {
                      final (oldN, newN, text, kind) = rows[i];
                      Color? bg;
                      if (kind == 1) bg = c.diffAdd;
                      if (kind == -1) bg = c.diffDel;
                      if (kind == null) {
                        return Container(
                          color: c.border.withValues(alpha: 0.10),
                          padding: const EdgeInsets.symmetric(
                              horizontal: 10, vertical: 1.5),
                          child: Text(text, style: headStyle),
                        );
                      }
                      final sign = kind == 1
                          ? '+'
                          : kind == -1
                              ? '-'
                              : ' ';
                      return Container(
                        color: bg,
                        padding: const EdgeInsets.symmetric(vertical: 1.5),
                        child: Row(children: [
                          SizedBox(
                              width: gutterW,
                              child: Text(oldN ?? '',
                                  textAlign: TextAlign.right,
                                  style: gutterStyle)),
                          const SizedBox(width: 6),
                          SizedBox(
                              width: gutterW,
                              child: Text(newN ?? '',
                                  textAlign: TextAlign.right,
                                  style: gutterStyle)),
                          Container(
                              width: 1,
                              height: 14,
                              margin:
                                  const EdgeInsets.symmetric(horizontal: 8),
                              color: c.border.withValues(alpha: 0.25)),
                          Text('$sign$text', softWrap: false, style: style),
                        ]),
                      );
                    },
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    });
  }
}

class TodoList extends StatelessWidget {
  final List<Map<String, String>> items;
  const TodoList({super.key, required this.items});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final t in items)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Icon(
                  t['status'] == 'completed'
                      ? Icons.check_circle_outline
                      : t['status'] == 'in_progress'
                          ? Icons.arrow_forward
                          : Icons.circle_outlined,
                  size: 14,
                  color: t['status'] == 'completed' ? c.success : c.subtlest),
              const SizedBox(width: 6),
              // no truncation: todo text wraps fully
              Expanded(
                  child: Text(t['content'] ?? '',
                      style: TextStyle(
                          color: t['status'] == 'completed'
                              ? c.subtlest
                              : t['status'] == 'in_progress'
                                  ? c.foreground
                                  : c.subtle,
                          decoration: t['status'] == 'completed'
                              ? TextDecoration.lineThrough
                              : null))),
            ]),
          ),
      ],
    );
  }
}

class KeyValueTable extends StatelessWidget {
  final List<List<String>> rows;
  const KeyValueTable({super.key, required this.rows});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final r in rows)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Directionality(
              textDirection: TextDirection.ltr,
              child:
                  Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                SizedBox(
                    width: 90,
                    child: Text(r[0],
                        style: TextStyle(
                            color: c.subtle,
                            fontSize: 11.5,
                            fontFamily: ReevTypography.monoFamily,
                            package: 'reev_design',
                            fontFamilyFallback: ReevTypography.monoFallback))),
                Expanded(
                    child: Text(
                        r[1].length > 600 ? '${r[1].substring(0, 600)}…' : r[1],
                        style: TextStyle(
                            color: c.foreground,
                            fontSize: 11.5,
                            fontFamily: ReevTypography.monoFamily,
                            package: 'reev_design',
                            fontFamilyFallback: ReevTypography.monoFallback))),
              ]),
            ),
          ),
      ],
    );
  }
}

/// Group parent card (Terminal / Explore / Changes).
/// Original Explore/agent body: `ml-2 space-y-2 border-l pl-3.5`.
class _TreeIndent extends StatelessWidget {
  final Widget child;
  const _TreeIndent({required this.child});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Padding(
      padding: const EdgeInsetsDirectional.only(start: 7, top: 2, bottom: 2),
      child: Container(
        padding: const EdgeInsetsDirectional.only(start: 12),
        decoration: BoxDecoration(
            border: BorderDirectional(
                start: BorderSide(color: c.border.withValues(alpha: 0.5), width: 1))),
        child: child,
      ),
    );
  }
}

/// Animated-gradient-text approximation for the running kind label: a soft
/// highlight sweeps across. Static when animations are disabled.
/// Original `.animated-gradient-text`: the running row's text is the strong
/// foreground colour with a soft (22% alpha) dip band sweeping left to right.
/// linear-gradient(90deg, strong 0, strong 34%, soft 50%, strong 66%, strong 100%),
/// background-size 300%, keyframes 0% pos 100%, 50% pos 0%, 100% pos 0% over
/// 4s linear infinite (6s under 768px). The dip crosses the text in the first
/// half of the cycle, then the text rests at full strength.
class ShimmerMask extends StatefulWidget {
  final bool running;
  final Color strong;
  final Widget child; // text drawn in any opaque colour
  const ShimmerMask(
      {super.key, required this.running, required this.strong, required this.child});
  @override
  State<ShimmerMask> createState() => _ShimmerMaskState();
}

class _ShimmerMaskState extends State<ShimmerMask> with SingleTickerProviderStateMixin {
  AnimationController? _ctl;
  bool get _on =>
      widget.running && !(MediaQuery.maybeOf(context)?.disableAnimations ?? false);
  Duration get _dur {
    final w = MediaQuery.maybeOf(context)?.size.width ?? 1000;
    return Duration(seconds: w <= 767 ? 6 : 4);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _sync();
  }

  @override
  void didUpdateWidget(ShimmerMask old) {
    super.didUpdateWidget(old);
    _sync();
  }

  void _sync() {
    if (_on) {
      if (_ctl == null) {
        _ctl = AnimationController(vsync: this, duration: _dur)..repeat();
      } else if (_ctl!.duration != _dur) {
        _ctl!.duration = _dur;
        _ctl!.repeat();
      }
    } else {
      _ctl?.dispose();
      _ctl = null;
    }
  }

  @override
  void dispose() {
    _ctl?.dispose();
    super.dispose();
  }

  /// Dip position for cycle fraction t (css keyframes 100% -> 0% -> 0%).
  static double positionAt(double t) => t < 0.5 ? 1 - 2 * t : 0;

  @override
  Widget build(BuildContext context) {
    final ctl = _ctl;
    if (ctl == null) return widget.child;
    final soft = widget.strong.withValues(alpha: 0.22);
    return AnimatedBuilder(
      animation: ctl,
      child: widget.child,
      builder: (_, child) => ShaderMask(
        blendMode: BlendMode.srcIn,
        shaderCallback: (r) {
          final w = r.width;
          final pos = positionAt(ctl.value);
          final rect = Rect.fromLTWH(r.left - 2 * w * pos, r.top, 3 * w, r.height);
          return LinearGradient(
            colors: [widget.strong, widget.strong, soft, widget.strong, widget.strong],
            stops: const [0, 0.34, 0.5, 0.66, 1],
          ).createShader(rect, textDirection: TextDirection.ltr);
        },
        child: child,
      ),
    );
  }
}

enum ExploreBucket { search, fetch, list, file }

ExploreBucket exploreBucketOf(ToolCallRow r) {
  final fam = familyOf(r.toolName);
  if (fam == ToolFamily.webFetch) return ExploreBucket.fetch;
  if (fam == ToolFamily.search) return ExploreBucket.search;
  final i = effectiveInput(r);
  final cmd = '${i['command'] ?? ''}'.toLowerCase();
  final fp = r.toolName.toLowerCase();
  if (RegExp(r'(^|\s)(rg|grep|ripgrep|git\s+grep)(\s|$)').hasMatch(cmd) ||
      RegExp(r'(grep|search|fetch)').hasMatch(fp)) return ExploreBucket.search;
  if (RegExp(r'(^|\s)(ls|find|tree|dir)(\s|$)').hasMatch(cmd) ||
      RegExp(r'(glob|find|list|tree|dir|ls)').hasMatch(fp)) return ExploreBucket.list;
  return ExploreBucket.file;
}

/// Port of formatExploreSummary: "2 fetches, 3 searches, 1 list, 4 files".
String exploreSummary(List<ToolCallRow> rows, ToolStrings l) {
  final n = {for (final b in ExploreBucket.values) b: 0};
  for (final r in rows) {
    n[exploreBucketOf(r)] = n[exploreBucketOf(r)]! + 1;
  }
  String lbl(ExploreBucket b, int c) => l.t('${b.name}${c == 1 ? '1' : 'N'}');
  final parts = [
    for (final b in [
      ExploreBucket.fetch,
      ExploreBucket.search,
      ExploreBucket.list,
      ExploreBucket.file
    ])
      if (n[b]! > 0) '${n[b]} ${lbl(b, n[b]!)}'
  ];
  return parts.isEmpty ? l.t('emptyExplore') : parts.join(l.locale == 'ar' ? '، ' : ', ');
}

class ToolGroupCard extends StatelessWidget {
  final RowGroup group;
  final ToolRendererRegistry registry;
  final ToolContext ctx;
  final OpenStateStore? store;
  final void Function(String)? onSummaryAction;
  const ToolGroupCard(
      {super.key,
      required this.group,
      required this.registry,
      required this.ctx,
      this.store,
      this.onSummaryAction});
  @override
  Widget build(BuildContext context) {
    final l = ctx.l10n;
    final running = group.inProgress;
    final st = running ? CardStatus.running : CardStatus.done;
    late final String label;
    late final String summary;
    String? collapsedRunning;
    IconData icon;
    switch (group.kind) {
      case GroupKind.explore:
        label = l.t('explore');
        summary = exploreSummary(group.rows, l);
        icon = Icons.search;
        if (running) {
          // original: while running, collapsed row shows the latest child summary
          final cs = registry.build(group.rows.last, ctx);
          final t = cs.primaryText.isNotEmpty ? cs.primaryText : (cs.secondaryText ?? '');
          collapsedRunning = '${cs.kindLabel} $t'.trim();
        }
      case GroupKind.execute:
        label = l.t('terminal');
        summary = '${group.rows.length} ${l.t('commands')}';
        icon = Icons.terminal;
      case GroupKind.changes:
        label = l.t('changes');
        summary = '${group.rows.length} ${l.t('files')}';
        icon = Icons.edit_outlined;
    }
    final spec = ToolCardSpec(
      icon: icon,
      kindLabel: label,
      primaryText: collapsedRunning ?? summary,
      expandedPrimaryText: summary,
      separator: group.kind == GroupKind.explore,
      status: st,
      statusLabel: statusLabel(st, l),
      bodyKind: BodyKind.children,
      bodyText: ' ',
      isRunning: running,
      forceLtr: false,
    );
    return ToolCard(
      key: ValueKey(group.key),
      id: group.key,
      spec: spec,
      store: store,
      rowHeight: 32,
      childrenBody: _TreeIndent(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          for (final r in group.rows)
            Builder(builder: (context) {
              final cs = registry.build(r, ctx);
              return ToolCard(
                  key: ValueKey(r.toolCallId),
                  id: r.toolCallId,
                  spec: cs,
                  store: store,
                  showIcon: true, // one icon column keeps the labels aligned
                  rowHeight: 32,
                  onSummaryAction: onSummaryAction);
            }),
        ]),
      ),
    );
  }
}

/// Renders a whole row list: grouping + cards.
class ToolRowList extends StatelessWidget {
  final List<ToolCallRow> rows;
  final ToolRendererRegistry registry;
  final ToolContext ctx;
  final GroupSettings settings;
  final bool segmentRunning;
  final OpenStateStore? store;
  final void Function(String)? onSummaryAction;
  /// Host state for the "Worked for N s" wrapper. Null = no wrapper.
  final TurnInfo? turn;
  /// Plain compact rows: icon + tool name, 28px tall, no gaps.
  final bool nameOnly;
  const ToolRowList({
    super.key,
    required this.rows,
    required this.registry,
    required this.ctx,
    this.settings = const GroupSettings(),
    this.segmentRunning = false,
    this.store,
    this.onSummaryAction,
    this.turn,
    this.nameOnly = true,
  });
  @override
  Widget build(BuildContext context) {
    final items =
        groupRows(rows, settings: settings, segmentRunning: segmentRunning);
    final list = Column(children: [
      for (final it in items)
        switch (it) {
          SingleRow(:final row) => ToolCard(
              key: ValueKey(row.toolCallId),
              id: row.toolCallId,
              spec: registry.build(row, ctx),
              nameOnly: nameOnly,
              rowHeight: nameOnly ? 28 : 44,
              store: store,
              onSummaryAction: onSummaryAction),
          RowGroup() => ToolGroupCard(
              key: ValueKey(it.key),
              group: it,
              registry: registry,
              ctx: ctx,
              store: store,
              onSummaryAction: onSummaryAction),
        },
    ]);
    final t = turn;
    if (t == null) return list;
    return TurnGroupHeader(
        state: t.state,
        duration: t.duration,
        defaultOpen: t.defaultOpen,
        toolCount: rows.length,
        display: t.display ?? ToolDisplayMode.liveBar,
        barTitle: _liveTitle(rows, registry, ctx),
        l10n: ctx.l10n,
        child: list);
  }
}

String? _liveTitle(List<ToolCallRow> rows, ToolRendererRegistry reg, ToolContext ctx) {
  if (rows.isEmpty) return null;
  final spec = rows.map((r) => reg.build(r, ctx)).lastWhere((s) => s.isRunning,
      orElse: () => reg.build(rows.last, ctx));
  return _barTitle(spec);
}

String? _barTitle(ToolCardSpec s) {
  final t = '${s.kindLabel} ${s.primaryText}'.trim();
  return t.isEmpty ? null : t;
}

/// Host-supplied state for the turn wrapper.
class TurnInfo {
  final TurnState state;
  final Duration? duration;
  final bool defaultOpen;
  /// Tool display setting (default liveBar).
  final ToolDisplayMode? display;
  const TurnInfo(this.state, {this.duration, this.defaultOpen = false, this.display});
}

/// Original file-type icon (Material Icon Theme SVG, mapped by reev_file_icons).
class FileExtIcon extends StatelessWidget {
  final String name;
  final bool isDirectory;
  const FileExtIcon({super.key, required this.name, this.isDirectory = false});
  @override
  Widget build(BuildContext context) => ExcludeSemantics(
      child: ReevFileIcon(path: name, isDirectory: isDirectory, size: 16));
}

bool _looksLikeJson(String v) {
  final t = v.trim();
  if (!(t.startsWith('{') || t.startsWith('['))) return false;
  try {
    jsonDecode(t);
    return true;
  } catch (_) {
    return false;
  }
}

bool _isCompact(String v) {
  final t = v.trim();
  return t.isNotEmpty && t.length <= 160 && !t.contains('\n') && !_looksLikeJson(t);
}

/// Original McpToolCallBlock body: result first (compact text, or a "Result"
/// code panel with wrap + copy), error in a destructive surface, then a
/// transparent "View call details" collapsible with Description and Parameters.
class McpBody extends StatefulWidget {
  final ToolCardSpec spec;
  final ToolStrings l;
  const McpBody({super.key, required this.spec, required this.l});
  @override
  State<McpBody> createState() => _McpBodyState();
}

class _McpBodyState extends State<McpBody> {
  bool _details = false, _wrap = true, _copied = false;

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = widget.l;
    final spec = widget.spec;
    final desc = spec.bodyData.isNotEmpty ? spec.bodyData[0] as String? : null;
    final params = spec.bodyData.length > 1 ? spec.bodyData[1] : null;
    final result = (spec.bodyText ?? '').trim();
    final err = spec.errorText;
    final hasDetails = (desc != null && desc.isNotEmpty) || params != null;
    TextStyle mono(Color col) => TextStyle(
        color: col,
        fontSize: 12,
        height: 18 / 12,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    Widget panel(Widget child) => ReevFakeGlass(
        borderRadius: BorderRadius.circular(20),
        padding: EdgeInsets.zero,
        child: child);
    Widget heading(String t, Color col) => Text(t,
        style: TextStyle(color: col, fontWeight: FontWeight.w500, fontSize: 12));

    final kids = <Widget>[];
    if (err != null && err.isNotEmpty) {
      kids.add(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(l.t('mcpResult'),
            style: TextStyle(color: c.destructive, fontWeight: FontWeight.w500)),
        const SizedBox(height: 6),
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          decoration: BoxDecoration(
              color: c.destructive.withValues(alpha: 0.1),
              borderRadius: BorderRadius.circular(12)),
          child: SelectableText(err, style: TextStyle(color: c.destructive)),
        ),
      ]));
    } else if (result.isNotEmpty && _isCompact(result)) {
      kids.add(panel(Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: SelectableText(result, style: TextStyle(color: c.subtle)))));
    } else if (result.isNotEmpty) {
      String shown = result;
      if (_looksLikeJson(result)) {
        shown = const JsonEncoder.withIndent('  ').convert(jsonDecode(result));
      }
      kids.add(panel(Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 12, end: 4),
          child: Row(children: [
            Expanded(
                child: Text(l.t('mcpResult'),
                    style: TextStyle(color: c.subtle, fontWeight: FontWeight.w500))),
            _IconHit(
                icon: Icons.wrap_text,
                label: l.t('mcpWrap'),
                color: _wrap ? c.foreground : c.subtle,
                onTap: () => setState(() => _wrap = !_wrap)),
            _IconHit(
                icon: _copied ? Icons.check : Icons.copy,
                label: l.t('mcpCopy'),
                color: c.subtle,
                onTap: () async {
                  await Clipboard.setData(ClipboardData(text: result));
                  if (mounted) setState(() => _copied = true);
                }),
          ]),
        ),
        ConstrainedBox(
          constraints: const BoxConstraints(maxHeight: 288),
          child: SingleChildScrollView(
            child: SingleChildScrollView(
              scrollDirection: _wrap ? Axis.vertical : Axis.horizontal,
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
              child: Directionality(
                  textDirection: TextDirection.ltr,
                  child: SelectableText(shown, style: mono(c.foreground))),
            ),
          ),
        ),
      ])));
    } else {
      kids.add(Text(spec.statusLabel, style: TextStyle(color: c.subtle)));
    }
    if (hasDetails) {
      kids.add(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Semantics(
          button: true,
          expanded: _details,
          child: InkWell(
            borderRadius: BorderRadius.circular(12),
            onTap: () => setState(() => _details = !_details),
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44),
              child: Row(mainAxisSize: MainAxisSize.min, children: [
                Icon(
                    _details
                        ? Icons.expand_more
                        : (Directionality.of(context) == TextDirection.rtl
                            ? Icons.chevron_left
                            : Icons.chevron_right),
                    size: 14,
                    color: c.subtlest),
                const SizedBox(width: 4),
                Text(l.t('mcpDetails'), style: TextStyle(color: c.subtlest)),
              ]),
            ),
          ),
        ),
        if (_details)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              if (desc != null && desc.isNotEmpty) ...[
                heading(l.t('mcpDesc'), c.subtlest),
                const SizedBox(height: 6),
                Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: Text(desc,
                        textDirection: firstStrongDirection(desc),
                        textAlign: TextAlign.start,
                        style: TextStyle(color: c.subtle))),
                const SizedBox(height: 12),
              ],
              if (params != null) ...[
                heading(l.t('mcpParams'), c.subtlest),
                const SizedBox(height: 6),
                panel(ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 288, minWidth: double.infinity),
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.all(12),
                    child: Directionality(
                        textDirection: TextDirection.ltr,
                        child: SelectableText(
                            const JsonEncoder.withIndent('  ').convert(params),
                            style: mono(c.foreground))),
                  ),
                )),
              ],
            ]),
          ),
      ]));
    }
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (var i = 0; i < kids.length; i++) ...[
          if (i > 0) const SizedBox(height: 12),
          kids[i],
        ]
      ]),
    );
  }
}

class _IconHit extends StatelessWidget {
  final IconData icon;
  final String label;
  final Color color;
  final VoidCallback onTap;
  const _IconHit(
      {required this.icon,
      required this.label,
      required this.color,
      required this.onTap});
  @override
  Widget build(BuildContext context) => Semantics(
        button: true,
        label: label,
        child: InkResponse(
          onTap: onTap,
          radius: 22,
          child: Tooltip(
              message: label,
              child: SizedBox(
                  width: 44, height: 44, child: Icon(icon, size: 14, color: color))),
        ),
      );
}

/// Exposed for tests: the css keyframe position curve.
class ShimmerMaskProbe {
  static double position(double t) => _ShimmerMaskState.positionAt(t);
}

/// Smooth expand/collapse: ~200ms ease-out height + fade, content stays
/// mounted until the close finishes (no jump). Instant under reduced motion.
class ToolCollapsible extends StatefulWidget {
  final bool open;
  final Widget child;
  const ToolCollapsible({super.key, required this.open, required this.child});
  @override
  State<ToolCollapsible> createState() => _ToolCollapsibleState();
}

class _ToolCollapsibleState extends State<ToolCollapsible>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 200),
      value: widget.open ? 1 : 0);
  late final Animation<double> _curve =
      CurvedAnimation(parent: _c, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic);

  @override
  void didUpdateWidget(ToolCollapsible old) {
    super.didUpdateWidget(old);
    if (old.open == widget.open) return;
    final reduce = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (reduce) {
      _c.value = widget.open ? 1 : 0;
    } else if (widget.open) {
      _c.forward();
    } else {
      _c.reverse();
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
        animation: _c,
        builder: (context, child) => _c.value == 0
            ? const SizedBox(width: double.infinity)
            : ClipRect(
                child: SizeTransition(
                    sizeFactor: _curve,
                    axisAlignment: -1,
                    child: FadeTransition(opacity: _curve, child: child))),
        child: widget.child,
      );
}
