import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'model.dart';
import 'theme.dart';
import 'widgets.dart' show ToolCollapsible;
import 'workflow_run.dart';

/// Analyzer's own rules live in 9001..9099; everything else is a TS code.
bool isWorkflowAnalyzerRuleCode(int code) => code >= 9001 && code <= 9099;

// ============================================================
// Shared diagnostics (create-workflow + eval-workflow-snippet)
// ============================================================

class WorkflowDiagnosticEntry {
  final int line, column, code;
  final String message;
  const WorkflowDiagnosticEntry(
      {required this.line,
      required this.column,
      required this.code,
      required this.message});

  static WorkflowDiagnosticEntry? tryParse(Object? v) {
    if (v is! Map) return null;
    final msg = v['message'];
    if (msg is! String || msg.isEmpty) return null;
    return WorkflowDiagnosticEntry(
      line: (v['line'] as num?)?.toInt() ?? 0,
      column: (v['column'] as num?)?.toInt() ?? 0,
      code: (v['code'] as num?)?.toInt() ?? 0,
      message: msg,
    );
  }
}

class WorkflowDiagnosticsView {
  final List<WorkflowDiagnosticEntry> entries;
  final int? errorCount;
  final bool truncated, saved;
  const WorkflowDiagnosticsView(
      {required this.entries,
      this.errorCount,
      this.truncated = false,
      this.saved = false});

  static WorkflowDiagnosticsView? tryParse(Map display, {bool saved = false}) {
    final raw = display['diagnostics'];
    if (raw is! List) return null;
    final entries = raw
        .map(WorkflowDiagnosticEntry.tryParse)
        .whereType<WorkflowDiagnosticEntry>()
        .toList();
    if (entries.isEmpty) return null;
    return WorkflowDiagnosticsView(
      entries: entries,
      errorCount: (display['errorCount'] as num?)?.toInt(),
      truncated: display['truncated'] == true,
      saved: saved,
    );
  }

  /// Distinct positive line numbers, first-appearance order (warning tint in
  /// the script block).
  List<int> get flaggedLines => [
        for (final d in entries)
          if (d.line > 0) d.line,
      ].toSet().toList();
}

class WorkflowDiagnosticsSection extends StatelessWidget {
  final WorkflowDiagnosticsView view;
  final WorkflowStrings l;
  const WorkflowDiagnosticsSection(
      {super.key, required this.view, required this.l});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final total = view.errorCount ?? view.entries.length;
    return ReevFakeGlass(
      borderRadius: BorderRadius.circular(14),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Expanded(
              child: Text(l.t('dg.feedback'),
                  style: TextStyle(
                      color: c.subtle,
                      fontSize: 11.5,
                      fontWeight: FontWeight.w500))),
          Text(
              l.t(total == 1 ? 'dg.countOne' : 'dg.count',
                  {'count': total}),
              style: TextStyle(color: c.subtle, fontSize: 11.5)),
        ]),
        const SizedBox(height: 6),
        Text(l.t(view.saved ? 'dg.ledeSaved' : 'dg.lede'),
            style: TextStyle(color: c.subtle, fontSize: 12.5, height: 18 / 12.5)),
        const SizedBox(height: 6),
        for (final d in view.entries)
          Padding(
            padding: const EdgeInsets.only(bottom: 4),
            child: Directionality(
              textDirection: TextDirection.ltr,
              child:
                  Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                  decoration: BoxDecoration(
                      color: c.border.withValues(alpha: 0.18),
                      borderRadius: BorderRadius.circular(4)),
                  child: Text('L${d.line}:C${d.column}',
                      style: TextStyle(
                          color: c.subtle,
                          fontSize: 10.5,
                          fontFamily: ReevTypography.monoFamily,
                          package: 'reev_design',
                          fontFamilyFallback:
                              ReevTypography.monoFallback)),
                ),
                const SizedBox(width: 8),
                Expanded(
                    child: Text(d.message,
                        style: TextStyle(
                            color: c.foreground,
                            fontSize: 12.5,
                            height: 18 / 12.5))),
                const SizedBox(width: 8),
                Text(
                    isWorkflowAnalyzerRuleCode(d.code)
                        ? l.t('dg.rule', {'code': d.code})
                        : 'TS${d.code}',
                    style: TextStyle(
                        color: c.subtlest,
                        fontSize: 10.5,
                        fontFamily: ReevTypography.monoFamily,
                        package: 'reev_design',
                        fontFamilyFallback: ReevTypography.monoFallback)),
              ]),
            ),
          ),
        if (view.truncated)
          Text(l.t('dg.truncated'),
              style: TextStyle(color: c.subtle, fontSize: 11.5)),
      ]),
    );
  }
}

// ============================================================
// Script block: mono, line numbers, optional warning rows, folds
// ============================================================

class WorkflowScriptBlock extends StatelessWidget {
  final String script;
  final List<int> flaggedLines;
  const WorkflowScriptBlock(
      {super.key, required this.script, this.flaggedLines = const []});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final flagged = flaggedLines.toSet();
    final lines = script.split('\n');
    final digits = lines.length.toString().length;
    final gutterStyle = TextStyle(
        color: c.subtlest,
        fontSize: 10.5,
        height: 18 / 10.5,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    final codeStyle = TextStyle(
        color: c.foreground,
        fontSize: 11.5,
        height: 18 / 11.5,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    final tp = TextPainter(textDirection: TextDirection.ltr);
    double w(String t, TextStyle s) {
      tp.text = TextSpan(text: t.replaceAll('\t', '    '), style: s);
      tp.layout();
      return tp.width;
    }

    final gutterW = w('9' * digits, gutterStyle) + 10;
    var contentW = 0.0;
    for (final line in lines) {
      final cw = w(line, codeStyle);
      if (cw > contentW) contentW = cw;
    }
    return LayoutBuilder(builder: (context, bc) {
      final rowW = [bc.maxWidth, gutterW + contentW + 28]
          .reduce((a, b) => a > b ? a : b);
      return ReevFakeGlass(
        borderRadius: BorderRadius.circular(14),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(13),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 288),
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: SizedBox(
                  width: rowW,
                  child: ListView.builder(
                    shrinkWrap: true,
                    itemCount: lines.length,
                    itemBuilder: (_, i) {
                      final no = i + 1;
                      final hit = flagged.contains(no);
                      return Container(
                        color: hit
                            ? c.warning.withValues(alpha: 0.14)
                            : null,
                        padding: const EdgeInsets.symmetric(vertical: 1),
                        child: Row(children: [
                          SizedBox(
                              width: gutterW,
                              child: Text('$no',
                                  textAlign: TextAlign.right,
                                  style: gutterStyle.copyWith(
                                      color: hit
                                          ? c.warning
                                          : c.subtlest))),
                          const SizedBox(width: 10),
                          Text(lines[i].replaceAll('\t', '    '),
                              softWrap: false, style: codeStyle),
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

/// Small text toggle row ("Show full script") that expands a child with the
/// standard 200ms collapsible.
class ScriptFold extends StatefulWidget {
  final String showLabel, hideLabel;
  final Widget child;
  const ScriptFold(
      {super.key,
      required this.showLabel,
      required this.hideLabel,
      required this.child});

  @override
  State<ScriptFold> createState() => _ScriptFoldState();
}

class _ScriptFoldState extends State<ScriptFold> {
  bool _open = false;
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      InkWell(
        onTap: () => setState(() => _open = !_open),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 2),
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            AnimatedRotation(
                turns: _open
                    ? (Directionality.of(context) == TextDirection.rtl
                        ? -0.25
                        : 0.25)
                    : 0,
                duration: const Duration(milliseconds: 200),
                child: Icon(Icons.chevron_right,
                    size: 14, color: c.subtlest)),
            const SizedBox(width: 4),
            Flexible(
                child: Text(_open ? widget.hideLabel : widget.showLabel,
                    style: TextStyle(
                        color: c.subtlest,
                        fontSize: 11.5,
                        fontWeight: FontWeight.w500))),
          ]),
        ),
      ),
      ToolCollapsible(
          open: _open,
          child: Padding(
              padding: const EdgeInsets.only(top: 6), child: widget.child)),
    ]);
  }
}

// ============================================================
// CreateWorkflow / AmendWorkflow / FillWorkflowHole
// ============================================================

class CreateWorkflowView {
  final String name;
  final String? script;
  final bool compileErrors;
  final int errorCount;
  final WorkflowDiagnosticsView? diagnostics;
  final String? fallbackText;
  final String? amendTarget;
  final bool keptScript;
  final String? savedName, savedScope, savedPath;
  final bool graphTruncated;
  final bool noScript;
  const CreateWorkflowView({
    required this.name,
    this.script,
    this.compileErrors = false,
    this.errorCount = 0,
    this.diagnostics,
    this.fallbackText,
    this.amendTarget,
    this.keptScript = false,
    this.savedName,
    this.savedScope,
    this.savedPath,
    this.graphTruncated = false,
    this.noScript = false,
  });
}

class CreateWorkflowBody extends StatelessWidget {
  final CreateWorkflowView view;
  final WorkflowStrings l;
  const CreateWorkflowBody({super.key, required this.view, required this.l});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final kids = <Widget>[];
    if (view.amendTarget != null) {
      kids.add(WorkflowMetaLine(
          label: l.t('cw.amends'),
          value: view.amendTarget!,
          note: view.keptScript ? l.t('cw.scriptUnchanged') : null));
    }
    if (view.savedName != null) {
      kids.add(WorkflowMetaLine(
        label: view.savedScope == 'project'
            ? '${l.t('cw.savedBadge')} · ${l.t('cw.scopeProject')}'
            : l.t('cw.savedBadge'),
        value: view.savedName!,
      ));
    }
    if (view.graphTruncated) {
      kids.add(Text(l.t('cw.graphTruncated'),
          style: TextStyle(color: c.subtlest, fontSize: 11.5)));
    }
    if (view.diagnostics != null) {
      kids.add(WorkflowDiagnosticsSection(view: view.diagnostics!, l: l));
    }
    if (view.fallbackText != null) {
      kids.add(ReevFakeGlass(
        borderRadius: BorderRadius.circular(14),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxHeight: 240),
          child: SingleChildScrollView(
            child: Text(view.fallbackText!,
                style: TextStyle(
                    color: c.subtle,
                    fontSize: 12.5,
                    fontFamily: ReevTypography.monoFamily,
                    package: 'reev_design',
                    fontFamilyFallback: ReevTypography.monoFallback)),
          ),
        ),
      ));
    }
    if (view.noScript) {
      kids.add(Text(l.t('cw.noScript'),
          style: TextStyle(
              color: c.subtle,
              fontSize: 12.5,
              fontFamily: ReevTypography.monoFamily,
              package: 'reev_design',
              fontFamilyFallback: ReevTypography.monoFallback)));
    }
    if (view.script != null) {
      // Compiled feedback shows the script outright with flagged lines;
      // otherwise the script is folded behind a toggle like the original.
      final block = WorkflowScriptBlock(
          script: view.script!,
          flaggedLines:
              view.compileErrors ? view.diagnostics?.flaggedLines ?? [] : []);
      kids.add(view.compileErrors
          ? block
          : ScriptFold(
              showLabel: l.t('cw.showScript'),
              hideLabel: l.t('cw.hideScript'),
              child: block));
    }
    return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < kids.length; i++)
            Padding(
                padding: EdgeInsets.only(bottom: i == kids.length - 1 ? 0 : 8),
                child: kids[i]),
        ]);
  }
}

/// One meta line in a workflow card body: dim label + mono value + dim note.
class WorkflowMetaLine extends StatelessWidget {
  final String label, value;
  final String? note;
  const WorkflowMetaLine(
      {super.key, required this.label, required this.value, this.note});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Wrap(spacing: 8, runSpacing: 2, children: [
      Text(label, style: TextStyle(color: c.subtlest, fontSize: 12.5)),
      Text(value,
          style: TextStyle(
              color: c.subtle,
              fontSize: 12.5,
              fontFamily: ReevTypography.monoFamily,
              package: 'reev_design',
              fontFamilyFallback: ReevTypography.monoFallback)),
      if (note != null)
        Text('· $note', style: TextStyle(color: c.subtlest, fontSize: 12.5)),
    ]);
  }
}

// ============================================================
// EvalWorkflowSnippet
// ============================================================

class SnippetView {
  final bool running, failed;
  final String? code;
  final String? response;
  final List<String> logs;
  final WorkflowDiagnosticsView? diagnostics;
  final bool truncated;
  const SnippetView({
    required this.running,
    required this.failed,
    this.code,
    this.response,
    this.logs = const [],
    this.diagnostics,
    this.truncated = false,
  });

  /// Port of snippetResponse: unwrap the model-facing response text down to
  /// the bare return value, dropping the duration prefix and log tail.
  static String? snippetResponse(Map display) {
    var text = display['response'];
    if (text is! String) return null;
    final logs = display['logs'];
    final durationMs = display['durationMs'];
    final logsText = logs is List && logs.isNotEmpty
        ? '\n\nLogs:\n${logs.map((e) => '- $e').join('\n')}'
        : null;
    if (logsText != null &&
        (text.startsWith('The snippet completed in ${durationMs}ms.\n') ||
            text.startsWith('The snippet failed ('))) {
      for (final suffix in [logsText, '$logsText\n- … (logs truncated)']) {
        if (text.endsWith(suffix)) {
          text = text.substring(0, text.length - suffix.length);
          break;
        }
      }
    }
    if (display['ok'] == true) {
      final prefix = 'The snippet completed in ${durationMs}ms.\n';
      if (text.startsWith(prefix)) {
        text = text.substring(prefix.length);
        if (text == 'It returned no value.') return null;
        if (text.startsWith('Return value:\n')) {
          text = text.substring('Return value:\n'.length);
        }
      }
    } else if (display['diagnostics'] is List &&
        (display['diagnostics'] as List).isNotEmpty) {
      final ds = (display['diagnostics'] as List)
          .map(WorkflowDiagnosticEntry.tryParse)
          .whereType<WorkflowDiagnosticEntry>()
          .map((d) => 'L${d.line}:C${d.column} ${d.message}')
          .join('\n');
      if (text ==
          'The snippet has errors:\n$ds\n\nNOTE: The snippet was NOT executed — fix the errors above and call the tool again.') {
        return null;
      }
    }
    return text.trim().isEmpty ? null : text;
  }
}

/// snippetValue: JSON responses are pretty-printed with a json label.
(String, String) snippetValue(String value) {
  try {
    return (
      const JsonEncoder.withIndent('  ').convert(jsonDecode(value)),
      'json'
    );
  } catch (_) {
    return (value, 'text');
  }
}

class SnippetBody extends StatelessWidget {
  final SnippetView view;
  final WorkflowStrings l;
  const SnippetBody({super.key, required this.view, required this.l});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final kids = <Widget>[];
    if (!view.failed) {
      // success / running: one panel — the code while running, the value after
      final text = view.running ? view.code : view.response;
      if (text != null) {
        final (code, _) = view.running ? (text, 'typescript') : snippetValue(text);
        kids.add(_SnippetPanel(text: code));
      }
    } else {
      if (view.diagnostics != null) {
        kids.add(WorkflowDiagnosticsSection(view: view.diagnostics!, l: l));
      }
      if (view.response != null) {
        final (code, _) = snippetValue(view.response!);
        kids.add(_SnippetSection(
            title: l.t('sn.response'), child: _SnippetPanel(text: code)));
      }
      final logs = view.logs.where((e) => e.trim().isNotEmpty).toList();
      if (logs.isNotEmpty) {
        kids.add(_SnippetSection(
            title: l.t('sn.logs'), child: _SnippetPanel(text: logs.join('\n'))));
      }
      if (view.code != null) {
        kids.add(ScriptFold(
            showLabel: l.t('sn.code'),
            hideLabel: l.t('sn.code'),
            child: WorkflowScriptBlock(script: view.code!)));
      }
    }
    if (view.truncated) {
      kids.add(Text(l.t('dg.truncated'),
          style: TextStyle(color: c.subtle, fontSize: 11.5)));
    }
    return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < kids.length; i++)
            Padding(
                padding: EdgeInsets.only(bottom: i == kids.length - 1 ? 0 : 8),
                child: kids[i]),
        ]);
  }
}

class _SnippetSection extends StatelessWidget {
  final String title;
  final Widget child;
  const _SnippetSection({required this.title, required this.child});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(title,
          style: TextStyle(
              color: c.subtlest,
              fontSize: 12,
              fontWeight: FontWeight.w500)),
      const SizedBox(height: 4),
      child,
    ]);
  }
}

class _SnippetPanel extends StatelessWidget {
  final String text;
  const _SnippetPanel({required this.text});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return ReevFakeGlass(
      borderRadius: BorderRadius.circular(14),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: 288),
        child: SingleChildScrollView(
          child: SizedBox(
            width: double.infinity,
            child: Text(text,
                style: TextStyle(
                    color: c.subtle,
                    fontSize: 12.5,
                    height: 18 / 12.5,
                    fontFamily: ReevTypography.monoFamily,
                    package: 'reev_design',
                    fontFamilyFallback: ReevTypography.monoFallback)),
          ),
        ),
      ),
    );
  }
}

// ============================================================
// ResolveWorkflowQuestion
// ============================================================

class ResolveQuestionView {
  final String? questionId, answer, outcome;
  final bool failed;
  const ResolveQuestionView(
      {this.questionId, this.answer, this.outcome, this.failed = false});
}

class ResolveQuestionBody extends StatelessWidget {
  final ResolveQuestionView view;
  final WorkflowStrings l;
  const ResolveQuestionBody({super.key, required this.view, required this.l});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final kids = <Widget>[];
    if (view.questionId != null) {
      kids.add(_SnippetSection(
          title: l.t('rq.qid'),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: ReevFakeGlass(
              borderRadius: BorderRadius.circular(10),
              padding:
                  const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
              child: Text(view.questionId!,
                  style: TextStyle(
                      color: c.subtle,
                      fontSize: 12.5,
                      fontFamily: ReevTypography.monoFamily,
                      package: 'reev_design',
                      fontFamilyFallback: ReevTypography.monoFallback)),
            ),
          )));
    }
    if (view.answer != null) {
      kids.add(_SnippetSection(
          title: l.t('rq.answer'),
          child: ReevFakeGlass(
            borderRadius: BorderRadius.circular(10),
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
            child: SizedBox(
              width: double.infinity,
              child: Text(view.answer!,
                  style: TextStyle(
                      color: c.foreground, fontSize: 13, height: 20 / 13)),
            ),
          )));
    }
    if (view.outcome != null) {
      kids.add(_SnippetSection(
          title: l.t('rq.outcome'),
          child: Container(
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(10),
              border: Border.all(
                  color: view.failed
                      ? c.destructive.withValues(alpha: 0.4)
                      : c.border.withValues(alpha: 0.35)),
            ),
            child: Text(view.outcome!,
                style: TextStyle(
                    color: view.failed ? c.foreground : c.subtle,
                    fontSize: 13,
                    height: 20 / 13)),
          )));
    }
    return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < kids.length; i++)
            Padding(
                padding: EdgeInsets.only(bottom: i == kids.length - 1 ? 0 : 8),
                child: kids[i]),
        ]);
  }
}

// ============================================================
// ListSavedWorkflows
// ============================================================

class SavedWorkflowEntry {
  final String name;
  final String? description, whenToUse, scope, path;
  final List<String> argNames;
  const SavedWorkflowEntry(
      {required this.name,
      this.description,
      this.whenToUse,
      this.scope,
      this.path,
      this.argNames = const []});
}

class SavedWorkflowListView {
  final List<SavedWorkflowEntry> workflows;
  final List<(String, String?)> invalid;
  const SavedWorkflowListView(
      {required this.workflows, this.invalid = const []});

  /// Display channel first (kind saved_workflow_list), then a legacy JSON
  /// probe of the output text.
  static SavedWorkflowListView? tryParse(ToolCallRow r) {
    final d = r.display;
    if (d is OtherDisplay && d.kind == 'saved_workflow_list') {
      return _fromJson(d.raw);
    }
    final text = r.outputText;
    if (text != null) {
      final t = text.trim();
      if (t.startsWith('{') || t.startsWith('[')) {
        try {
          final v = jsonDecode(t);
          if (v is Map && v['workflows'] is List) return _fromJson(v);
        } catch (_) {}
      }
    }
    return null;
  }

  static SavedWorkflowListView _fromJson(Map v) {
    String? s(Object? x) {
      if (x is! String) return null;
      final t = x.trim();
      return t.isEmpty ? null : t;
    }

    final workflows = <SavedWorkflowEntry>[];
    for (final e in (v['workflows'] as List? ?? const [])) {
      if (e is! Map) continue;
      final name = s(e['name']);
      if (name == null) continue;
      workflows.add(SavedWorkflowEntry(
        name: name,
        description: s(e['description']),
        whenToUse: s(e['whenToUse']),
        scope: s(e['scope']),
        path: s(e['path']),
        argNames: e['args'] is Map
            ? (e['args'] as Map).keys.map((k) => '$k').toList()
            : e['argNames'] is List
                ? (e['argNames'] as List).map((k) => '$k').toList()
                : const [],
      ));
    }
    final invalid = <(String, String?)>[];
    for (final e in (v['invalid'] as List? ?? const [])) {
      if (e is! Map) continue;
      final path = s(e['path']);
      if (path == null) continue;
      invalid.add((path, s(e['reason'])));
    }
    return SavedWorkflowListView(workflows: workflows, invalid: invalid);
  }
}

class SavedWorkflowListBody extends StatelessWidget {
  final SavedWorkflowListView view;
  final WorkflowStrings l;
  const SavedWorkflowListBody({super.key, required this.view, required this.l});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final kids = <Widget>[];
    for (final w in view.workflows) {
      kids.add(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Flexible(
              child: Text(w.name,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                      color: c.subtle,
                      fontSize: 13,
                      fontFamily: ReevTypography.monoFamily,
                      package: 'reev_design',
                      fontFamilyFallback: ReevTypography.monoFallback))),
          const SizedBox(width: 8),
          if (w.scope == 'global')
            Container(
              padding:
                  const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(
                  border: Border.all(color: c.border.withValues(alpha: 0.35)),
                  borderRadius: BorderRadius.circular(4)),
              child: Text(l.t('cw.scopeGlobal'),
                  style: TextStyle(color: c.subtlest, fontSize: 10.5)),
            )
          else if (w.scope != null)
            Text(
                w.scope == 'project'
                    ? l.t('cw.scopeProject')
                    : w.scope!,
                style: TextStyle(color: c.subtlest, fontSize: 10.5)),
        ]),
        if (w.description != null)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: Text(w.description!,
                style: TextStyle(
                    color: c.subtlest, fontSize: 12, height: 17 / 12)),
          ),
        if (w.argNames.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Wrap(spacing: 4, runSpacing: 4, children: [
              for (final a in w.argNames)
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                  decoration: BoxDecoration(
                      border:
                          Border.all(color: c.border.withValues(alpha: 0.35)),
                      borderRadius: BorderRadius.circular(4)),
                  child: Text(a,
                      style: TextStyle(
                          color: c.subtlest,
                          fontSize: 10.5,
                          fontFamily: ReevTypography.monoFamily,
                          package: 'reev_design',
                          fontFamilyFallback: ReevTypography.monoFallback)),
                ),
            ]),
          ),
      ]));
    }
    if (view.workflows.isEmpty) {
      kids.add(Text(l.t('lw.empty'),
          style: TextStyle(color: c.subtlest, fontSize: 12.5)));
    }
    if (view.invalid.isNotEmpty) {
      kids.add(Container(
        width: double.infinity,
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
        decoration: BoxDecoration(
          border: Border.all(color: c.warning.withValues(alpha: 0.4)),
          borderRadius: BorderRadius.circular(10),
        ),
        child:
            Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(
              l.t(
                  view.invalid.length == 1 ? 'lw.invalidOne' : 'lw.invalid',
                  {'count': view.invalid.length}),
              style: TextStyle(color: c.warning, fontSize: 12.5)),
          for (final e in view.invalid)
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Tooltip(
                message: e.$2 ?? e.$1,
                child: Text(e.$1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                        color: c.subtlest,
                        fontSize: 11.5,
                        fontFamily: ReevTypography.monoFamily,
                        package: 'reev_design',
                        fontFamilyFallback: ReevTypography.monoFallback)),
              ),
            ),
        ]),
      ));
    }
    return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < kids.length; i++)
            Padding(
                padding: EdgeInsets.only(bottom: i == kids.length - 1 ? 0 : 10),
                child: kids[i]),
        ]);
  }
}
