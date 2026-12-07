// The composer draws the context ring in its empty state on the card toolbar. That state used to have no
// gesture at all: the badge was a CustomPaint under an ExcludeSemantics, so a press did nothing and read as
// a broken app (Ahmed, on device). Every drawn state answers a press now, and what it says is measured:
// the used count when the host reports one, the title and description when nothing is counted yet.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show LinearProgressIndicator, MaterialApp, Material;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show TaskUsage;

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Material(child: Center(child: child)),
    );

Widget _badge(TaskUsage? usage) => ComposerContextUsage(
      usage: usage,
      title: 'Context',
      description: 'How full the window is',
      semanticLabel: (used, total) => 'Context usage $used of $total',
      showEmpty: true,
    );

void main() {
  testWidgets('an unknown window still opens the popup, with the real used count',
      (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    // maxTokens 0 is what the host sends when it could not resolve the window; usedTokens is the
    // provider's own count and is not thrown away.
    await t.pumpWidget(host(_badge(const TaskUsage(used: 42000, size: 0))));
    final badge = find.byKey(const ValueKey('context-usage-empty'));
    expect(badge, findsOneWidget);
    expect(t.getSize(badge).height, greaterThanOrEqualTo(44), reason: 'the drawn badge is a touch target');
    await t.tap(badge);
    await t.pumpAndSettle();
    expect(find.text('42K'), findsOneWidget, reason: 'the popup carries the measured count');
    expect(find.text('Context'), findsOneWidget);
    expect(find.byKey(const ValueKey('context-breakdown')), findsNothing,
        reason: 'no window means no per-source panel to fetch');
    expect(find.byType(LinearProgressIndicator), findsNothing,
        reason: 'no window means no fraction, and an empty bar would read as 0% used');
  });

  testWidgets('a session with nothing counted yet still opens the popup', (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(host(_badge(null)));
    await t.tap(find.byKey(const ValueKey('context-usage-empty')));
    await t.pumpAndSettle();
    expect(find.text('Context'), findsOneWidget);
    expect(find.text('How full the window is'), findsOneWidget);
    // Nothing was measured, so nothing numeric is claimed.
    expect(find.textContaining('/'), findsNothing);
  });

  testWidgets('a known window keeps the summary it always had', (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(host(_badge(const TaskUsage(used: 12345, size: 200000))));
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();
    expect(find.text('12.3K/200K (6.2%)'), findsOneWidget);
  });
}
