/// Test-only support shared by the packages that cut REEV goldens.
///
/// This lives in its own package so `flutter_test` stays out of every release
/// build: the packages that use these helpers list this one under
/// `dev_dependencies`, and a dev dependency is not part of a release config.
library;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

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
