/// Test-only support shared by the packages that cut REEV goldens.
///
/// This lives in its own package so `flutter_test` stays out of every release
/// build: the packages that use these helpers list this one under
/// `dev_dependencies`, and a dev dependency is not part of a release config.
library;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

export 'src/bounded_golden.dart';

/// Guards a golden that is meant to be an Arabic render, and is meant to be
/// called before the pixel compare.
///
/// A master cut from a run that silently fell back to English compares equal to
/// itself forever, so the comparison alone cannot tell you the Arabic path was
/// taken at all. This asserts the two things that can: the subtree is laid out
/// right-to-left, and it holds a string only the Arabic render has. That string
/// is checked for Arabic letters too, so an English one passed by mistake is
/// refused instead of quietly proving nothing.
///
/// ```dart
/// expectArabicRender(t, subject: find.byType(Scaffold), text: 'الإعدادات');
/// await expectLater(
///     find.byType(Scaffold), matchesGoldenFile('goldens/x_ar.png'));
/// ```
void expectArabicRender(
  WidgetTester tester, {
  required Finder subject,
  required String text,
}) {
  expect(
    isRtlText(text),
    isTrue,
    reason: 'pass a string only the Arabic render can hold: "$text" has no '
        'Arabic letters, so finding it would prove nothing',
  );
  expect(
    Directionality.of(tester.element(subject)),
    TextDirection.rtl,
    reason: 'an Arabic master has to be laid out right-to-left, or it is a '
        'picture of the English layout',
  );
  expect(
    find.text(text),
    findsOneWidget,
    reason: 'the Arabic render must contain "$text", or the frame proves '
        'nothing about Arabic',
  );
}

/// The Latin words a frame draws or announces, keyed by token, each with the
/// strings it came from.
///
/// A surface translated into Arabic still shows English wherever a string
/// skipped the catalog, and a golden cannot see it: the master is cut from the
/// same run, so it compares equal to itself forever. This reads the strings out
/// of the frame instead of its pixels, so the defect is visible as text.
class LatinProse {
  LatinProse(this._byToken);

  final Map<String, Set<String>> _byToken;

  /// token -> the strings that carried it.
  Map<String, Set<String>> get byToken => _byToken;

  bool get isEmpty => _byToken.isEmpty;

  List<String> get tokens => _byToken.keys.toList()..sort();

  @override
  String toString() => tokens
      .map((t) => '$t  <-  ${_byToken[t]!.map((s) => '"$s"').join(', ')}')
      .join('\n');
}

/// Every Latin word drawn under [subject], minus the tokens in [allow] and
/// anything matching [allowPatterns].
///
/// What counts as legitimate is a judgement, so it is made once per surface and
/// written down at the call site: tool names, model and provider names, file
/// names, paths, units and the user's own text are data and stay as they are.
/// Everything else is our prose and belongs in the catalog.
LatinProse latinProseIn(
  WidgetTester tester, {
  required Finder subject,
  Set<String> allow = const {},
  List<Pattern> allowPatterns = const [],
}) {
  final found = <String, Set<String>>{};
  void add(String? text) {
    if (text == null || text.isEmpty) return;
    for (final m in RegExp(r'[A-Za-z]{2,}').allMatches(text)) {
      final token = m.group(0)!;
      if (allow.contains(token)) continue;
      if (allowPatterns.any((p) => p.allMatches(token).isNotEmpty)) continue;
      found.putIfAbsent(token, () => <String>{}).add(text.trim());
    }
  }

  void visit(Element e) {
    final render = e.renderObject;
    if (render is RenderParagraph) {
      add(render.text.toPlainText());
    }
    final w = e.widget;
    if (w is EditableText) {
      add(w.controller.text);
    } else if (w is Semantics) {
      add(w.properties.label);
      add(w.properties.hint);
      add(w.properties.value);
      add(w.properties.tooltip);
    } else if (w is Text) {
      add(w.semanticsLabel);
    }
    e.visitChildren(visit);
  }

  for (final e in subject.evaluate()) {
    visit(e);
  }
  return LatinProse(found);
}

/// Fails when the Arabic frame still draws our own prose in English.
///
/// [allow] and [allowPatterns] carry the data that is meant to stay Latin: tool
/// names, model and provider names, file names and paths. Keep them tight; an
/// allowlist wide enough to cover everything proves nothing.
void expectNoLatinProse(
  WidgetTester tester, {
  required Finder subject,
  Set<String> allow = const {},
  List<Pattern> allowPatterns = const [],
  String? reason,
}) {
  final prose = latinProseIn(
    tester,
    subject: subject,
    allow: allow,
    allowPatterns: allowPatterns,
  );
  expect(
    prose.isEmpty,
    isTrue,
    reason: [
      if (reason != null) reason,
      'Latin words drawn in an Arabic frame that are not on the allowlist. '
          'Each one either skipped the catalog or is data that belongs on the '
          'allowlist with a reason:',
      prose.toString(),
    ].join('\n'),
  );
}
