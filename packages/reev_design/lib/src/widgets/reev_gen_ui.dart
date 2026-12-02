import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_button.dart';
import 'reev_controls.dart';
import 'reev_dialog.dart';
import 'reev_text_field.dart';

/// Gen-ui: model-emitted, Flutter-native declarative widgets.
///
/// SCHEMA STATUS: INFERRED. The original gen-ui module is not in the
/// reference library; this schema is a deliberately small subset drawn from
/// the call-site spec (GEN-UI-SPEC option A). Treat field names as
/// provisional until the real module is read.
///
/// ```json
/// {"version":1, "type":"form", "children":[
///   {"type":"text", "text":"Pick a plan", "style":"title"},
///   {"type":"choice", "id":"plan", "label":"Plan", "multi":false,
///    "options":[{"value":"a","label":"Basic"},{"value":"b","label":"Pro"}]},
///   {"type":"input", "id":"note", "label":"Note", "hint":"Optional"},
///   {"type":"list", "items":["one","two"]},
///   {"type":"table", "columns":["A","B"], "rows":[["1","2"]]},
///   {"type":"button", "label":"Ask for a summary", "message":"Summarize it"}
/// ], "submit":{"label":"Send"}}
/// ```
///
/// Node types: text, button, choice, input, list, table, form. No links,
/// no images, no code. Security (model output is untrusted):
/// - The ONLY output is [ReevGenUiBlock.onAction] with a user-visible
///   message string, and only after the user confirms it in a dialog that
///   shows the exact text. Nothing auto-sends; nothing opens a URL or runs
///   a tool.
/// - Widget text gets no elevated trust: it is plain Text, never markup.
/// - Size caps: [maxNodes], [maxDepth], [maxTextLength], [maxTableRows],
///   [maxMessageLength]. Over-cap or malformed schema renders [errorLabel]
///   (a caller-supplied string) instead of partial UI.
class ReevGenUiLabels {
  const ReevGenUiLabels({
    required this.confirmTitle,
    required this.confirmLabel,
    required this.cancelLabel,
    required this.errorLabel,
  });

  /// Dialog title, e.g. "Send this message?" (ScreensL10n).
  final String confirmTitle;
  final String confirmLabel;
  final String cancelLabel;

  /// Shown when the schema is malformed or over a cap.
  final String errorLabel;
}

class ReevGenUiBlock extends StatefulWidget {
  const ReevGenUiBlock({
    super.key,
    required this.schema,
    required this.labels,
    required this.onAction,
    this.title,
  });

  /// A decoded JSON map or a JSON string.
  final Object schema;
  final ReevGenUiLabels labels;

  /// Called with the user-confirmed message text. Never called without a
  /// confirm dialog; the host decides how to send it (source kind genUi).
  final ValueChanged<String> onAction;

  /// Header, already localized and formatted (e.g. "From Plan picker").
  final String? title;

  static const maxNodes = 60;
  static const maxDepth = 4;
  static const maxTextLength = 2000;
  static const maxTableRows = 50;
  static const maxMessageLength = 1000;

  @override
  State<ReevGenUiBlock> createState() => _ReevGenUiBlockState();
}

class _N {
  _N(this.type, this.p, [this.children = const []]);
  final String type;
  final Map<String, dynamic> p;
  final List<_N> children;
}

class _Bad implements Exception {}

class _Parser {
  int count = 0;

  String _s(Object? v, {bool required = false}) {
    if (v == null) {
      if (required) throw _Bad();
      return '';
    }
    if (v is! String) throw _Bad();
    if (v.length > ReevGenUiBlock.maxTextLength) throw _Bad();
    if (required && v.isEmpty) throw _Bad();
    return v;
  }

  _N node(Object? j, int depth) {
    if (j is! Map || depth > ReevGenUiBlock.maxDepth) throw _Bad();
    if (++count > ReevGenUiBlock.maxNodes) throw _Bad();
    final type = j['type'];
    switch (type) {
      case 'text':
        final style = j['style'] ?? 'body';
        if (!const ['body', 'title', 'caption'].contains(style)) throw _Bad();
        return _N('text', {
          'text': _s(j['text'], required: true),
          'style': style,
        });
      case 'button':
        return _N('button', {
          'label': _s(j['label'], required: true),
          'message': _s(j['message'], required: true),
        });
      case 'choice':
        final opts = j['options'];
        if (opts is! List || opts.isEmpty || opts.length > 20) throw _Bad();
        return _N('choice', {
          'id': _s(j['id'], required: true),
          'label': _s(j['label']),
          'multi': j['multi'] == true,
          'options': [
            for (final o in opts)
              if (o is Map)
                {
                  'value': _s(o['value'], required: true),
                  'label': _s(o['label'], required: true),
                }
              else
                throw _Bad(),
          ],
        });
      case 'input':
        return _N('input', {
          'id': _s(j['id'], required: true),
          'label': _s(j['label']),
          'hint': _s(j['hint']),
          'multiline': j['multiline'] == true,
        });
      case 'list':
        final items = j['items'];
        if (items is! List || items.length > 50) throw _Bad();
        return _N('list', {
          'items': [for (final i in items) _s(i, required: true)],
        });
      case 'table':
        final cols = j['columns'];
        final rows = j['rows'];
        if (cols is! List || cols.isEmpty || cols.length > 8) throw _Bad();
        if (rows is! List || rows.length > ReevGenUiBlock.maxTableRows) {
          throw _Bad();
        }
        return _N('table', {
          'columns': [for (final c in cols) _s(c)],
          'rows': [
            for (final r in rows)
              if (r is List && r.length == cols.length)
                [for (final c in r) _s(c)]
              else
                throw _Bad(),
          ],
        });
      case 'form':
        final kids = j['children'];
        if (kids is! List || kids.isEmpty) throw _Bad();
        final submit = j['submit'];
        if (submit is! Map) throw _Bad();
        return _N(
          'form',
          {'submit': _s(submit['label'], required: true)},
          [for (final k in kids) node(k, depth + 1)],
        );
    }
    throw _Bad();
  }

  _N? parse(Object schema) {
    try {
      final j = schema is String ? jsonDecode(schema) : schema;
      return node(j, 0);
    } on _Bad {
      return null;
    } on FormatException {
      return null;
    }
  }
}

class _ReevGenUiBlockState extends State<ReevGenUiBlock> {
  _N? _root;
  final _text = <String, TextEditingController>{};
  final _single = <String, String>{};
  final _multi = <String, Set<String>>{};
  bool _confirming = false;

  @override
  void initState() {
    super.initState();
    _root = _Parser().parse(widget.schema);
  }

  @override
  void didUpdateWidget(ReevGenUiBlock old) {
    super.didUpdateWidget(old);
    if (old.schema != widget.schema) _root = _Parser().parse(widget.schema);
  }

  @override
  void dispose() {
    for (final c in _text.values) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _confirm(String message) async {
    if (_confirming) return;
    var m = message.trim();
    if (m.isEmpty) return;
    if (m.length > ReevGenUiBlock.maxMessageLength) {
      m = m.substring(0, ReevGenUiBlock.maxMessageLength);
    }
    _confirming = true;
    final ok = await showReevConfirm(
      context: context,
      title: widget.labels.confirmTitle,
      message: m,
      confirmLabel: widget.labels.confirmLabel,
      cancelLabel: widget.labels.cancelLabel,
    );
    _confirming = false;
    if (ok == true && mounted) widget.onAction(m);
  }

  String _composeForm(_N form) {
    final lines = <String>[];
    void walk(_N n) {
      switch (n.type) {
        case 'choice':
          final id = n.p['id'] as String;
          final opts = n.p['options'] as List;
          final sel = n.p['multi'] == true
              ? (_multi[id] ?? <String>{})
              : {if (_single[id] != null) _single[id]!};
          if (sel.isEmpty) break;
          final labels = [
            for (final o in opts)
              if (sel.contains((o as Map)['value'])) o['label'],
          ];
          lines.add(
            '${n.p['label'] == '' ? id : n.p['label']}: ${labels.join(', ')}',
          );
        case 'input':
          final id = n.p['id'] as String;
          final v = _text[id]?.text.trim() ?? '';
          if (v.isNotEmpty) {
            lines.add('${n.p['label'] == '' ? id : n.p['label']}: $v');
          }
        default:
          for (final c in n.children) {
            walk(c);
          }
      }
    }

    for (final c in form.children) {
      walk(c);
    }
    return lines.join('\n');
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final root = _root;
    return Container(
      width: double.infinity,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: context.shape.lgRadius,
        border: Border.all(color: colors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (widget.title != null && widget.title!.isNotEmpty)
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: Row(
                children: [
                  Icon(
                    Icons.auto_awesome_outlined,
                    size: 14,
                    color: reevLegibleText(
                      colors.foregroundSubtle,
                      colors.card,
                      colors.foreground,
                    ),
                  ),
                  const SizedBox(width: ReevSpacing.s1),
                  Expanded(
                    child: Text(
                      widget.title!,
                      style: typography.xs.copyWith(
                        color: reevLegibleText(
                          colors.foregroundSubtle,
                          colors.card,
                          colors.foreground,
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          if (root == null)
            Semantics(
              liveRegion: true,
              child: Text(
                widget.labels.errorLabel,
                style: typography.sm.copyWith(
                  color: reevLegibleText(
                    colors.foregroundSubtle,
                    colors.card,
                    colors.foreground,
                  ),
                ),
              ),
            )
          else
            _render(root, root),
        ],
      ),
    );
  }

  Widget _render(_N n, _N form) {
    final colors = context.colors;
    final typography = context.typography;
    Color subtle() => reevLegibleText(
      colors.foregroundSubtle,
      colors.card,
      colors.foreground,
    );
    switch (n.type) {
      case 'text':
        final t = n.p['text'] as String;
        final style = switch (n.p['style']) {
          'title' => typography.lg.copyWith(fontWeight: FontWeight.w700),
          'caption' => typography.xs.copyWith(color: subtle()),
          _ => typography.base,
        };
        return _gap(
          Text(t, textDirection: firstStrongDirection(t), style: style),
        );
      case 'button':
        return _gap(
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: ReevButton(
              label: n.p['label'] as String,
              variant: ReevButtonVariant.secondary,
              onPressed: () => _confirm(n.p['message'] as String),
            ),
          ),
        );
      case 'choice':
        return _gap(_choice(n));
      case 'input':
        final id = n.p['id'] as String;
        final c = _text.putIfAbsent(id, () => TextEditingController());
        return _gap(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if ((n.p['label'] as String).isNotEmpty)
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                    bottom: ReevSpacing.s1,
                  ),
                  child: Text(
                    n.p['label'] as String,
                    style: typography.sm.copyWith(color: subtle()),
                  ),
                ),
              ReevTextField(
                controller: c,
                hint: (n.p['hint'] as String).isEmpty
                    ? null
                    : n.p['hint'] as String,
                maxLines: n.p['multiline'] == true ? 4 : 1,
                mobileInputSafe: false,
              ),
            ],
          ),
        );
      case 'list':
        return _gap(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (final i in n.p['items'] as List<String>)
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                    bottom: ReevSpacing.s1,
                  ),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Padding(
                        padding: const EdgeInsetsDirectional.only(
                          end: ReevSpacing.s2,
                        ),
                        child: Text(
                          '\u2022',
                          style: typography.base.copyWith(color: subtle()),
                        ),
                      ),
                      Expanded(
                        child: Text(
                          i,
                          textDirection: firstStrongDirection(i),
                          style: typography.base,
                        ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        );
      case 'table':
        final cols = n.p['columns'] as List<String>;
        final rows = n.p['rows'] as List<List<String>>;
        Widget cell(String s, {bool head = false}) => Padding(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s2,
            vertical: ReevSpacing.s1,
          ),
          child: Text(
            s,
            textDirection: firstStrongDirection(s),
            style: head
                ? typography.sm.copyWith(fontWeight: FontWeight.w700)
                : typography.sm,
          ),
        );
        return _gap(
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Table(
              defaultColumnWidth: const IntrinsicColumnWidth(),
              border: TableBorder(
                horizontalInside: BorderSide(color: colors.border),
                bottom: BorderSide(color: colors.border),
              ),
              children: [
                TableRow(children: [for (final c in cols) cell(c, head: true)]),
                for (final r in rows)
                  TableRow(children: [for (final c in r) cell(c)]),
              ],
            ),
          ),
        );
      case 'form':
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final k in n.children) _render(k, n),
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: ReevButton(
                label: n.p['submit'] as String,
                onPressed: () => _confirm(_composeForm(n)),
              ),
            ),
          ],
        );
    }
    return const SizedBox.shrink();
  }

  Widget _gap(Widget w) => Padding(
    padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s3),
    child: w,
  );

  Widget _choice(_N n) {
    final colors = context.colors;
    final typography = context.typography;
    final id = n.p['id'] as String;
    final multi = n.p['multi'] == true;
    final opts = n.p['options'] as List;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if ((n.p['label'] as String).isNotEmpty)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s1),
            child: Text(
              n.p['label'] as String,
              style: typography.sm.copyWith(
                color: reevLegibleText(
                  colors.foregroundSubtle,
                  colors.card,
                  colors.foreground,
                ),
              ),
            ),
          ),
        for (final o in opts)
          multi
              ? ReevCheckbox(
                  value: (_multi[id] ?? {}).contains((o as Map)['value']),
                  label: o['label'] as String,
                  onChanged: (v) => setState(() {
                    final s = _multi.putIfAbsent(id, () => <String>{});
                    v ? s.add(o['value'] as String) : s.remove(o['value']);
                  }),
                )
              : ReevRadio<String>(
                  value: (o as Map)['value'] as String,
                  groupValue: _single[id],
                  label: o['label'] as String,
                  onChanged: (v) => setState(() => _single[id] = v),
                ),
      ],
    );
  }
}
