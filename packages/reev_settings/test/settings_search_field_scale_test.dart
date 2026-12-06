// The shared settings search field promises, in its own doc comment, that its
// height is a minimum so a large text scale grows the field instead of clipping
// the hint. A golden cannot hold that promise: it only reports it when someone
// re-cuts. These tests read the laid-out geometry instead, so the next change to
// isDense, the content padding or the 36 minimum fails here.
import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_settings/reev_settings.dart';

const _hint = 'ابحث في الوكلاء الفرعيين بالاسم أو بالوصف أو بالأدوات';

Widget _host(Widget child, {double scale = 1.0}) => MediaQuery(
      data: MediaQueryData(
        size: const Size(390, 844),
        disableAnimations: true,
        textScaler: TextScaler.linear(scale),
      ),
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        home: Directionality(
          textDirection: TextDirection.rtl,
          child: Scaffold(
            body: SafeArea(
              child: Padding(padding: const EdgeInsets.all(16), child: child),
            ),
          ),
        ),
      ),
    );

Future<TextEditingController> _pump(WidgetTester t, double scale,
    {String text = ''}) async {
  final c = TextEditingController(text: text);
  addTearDown(c.dispose);
  await t.pumpWidget(_host(
    SettingsSearchField(controller: c, hint: _hint, clearLabel: 'مسح'),
    scale: scale,
  ));
  await t.pump(const Duration(milliseconds: 300));
  return c;
}

void main() {
  testWidgets('the field grows past its 36 minimum at 2x text', (t) async {
    await _pump(t, 2.0);
    final h = t.getSize(find.byType(SettingsSearchField)).height;
    // 36 is the documented minimum. At 2x the field must be taller than it,
    // otherwise the minimum has become a fixed height and the hint is being
    // squeezed into a box that no longer fits it.
    expect(h, greaterThan(36.0),
        reason: 'field height at 2x was ' + h.toString());
    expect(t.takeException(), isNull);
  });

  testWidgets('the Arabic hint is laid out unclipped at 2x', (t) async {
    await _pump(t, 2.0);
    final hintFinder = find.text(_hint);
    expect(hintFinder, findsOneWidget);
    final p = t.renderObject<RenderParagraph>(hintFinder);
    expect(p.didExceedMaxLines, isFalse,
        reason: 'the hint was wrapped or clipped to fit');
    // Intrinsic width of the same string, same style, same scale, unbounded.
    final tp = TextPainter(
      text: TextSpan(text: _hint, style: p.text.style),
      textDirection: TextDirection.rtl,
      textScaler: const TextScaler.linear(2.0),
      maxLines: 1,
    )..layout();
    expect(p.size.width, greaterThanOrEqualTo(tp.width - 0.5),
        reason: 'rendered hint width ' +
            p.size.width.toString() +
            ' is narrower than its intrinsic ' +
            tp.width.toString() +
            ', so it was truncated');
    expect(p.size.height, greaterThanOrEqualTo(tp.height - 0.5));
    expect(t.takeException(), isNull);
  });

  testWidgets('the clear control stays inside the field at 2x', (t) async {
    await _pump(t, 2.0, text: 'planner');
    final field = t.getRect(find.byType(SettingsSearchField));
    final clear = find.byIcon(Icons.close);
    expect(clear, findsOneWidget);
    final r = t.getRect(clear);
    expect(field.contains(r.topLeft) && field.contains(r.bottomRight - const Offset(0.01, 0.01)), isTrue,
        reason: 'clear control ' + r.toString() + ' escapes field ' + field.toString());
    expect(t.takeException(), isNull);
  });
}
