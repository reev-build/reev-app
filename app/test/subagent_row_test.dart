import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_settings/reev_settings.dart';

void main() {
  for (final rtl in [false, true]) {
    testWidgets('max concurrent stepper rtl=$rtl 2.0x', (t) async {
      t.view.physicalSize = const Size(390, 844);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final c = SettingsController(subagentMaxConcurrent: 16);
      final seen = <int>[];
      c.onSubagentMaxConcurrentChanged = seen.add;
      await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiDark(),
        builder: (ctx, w) => MediaQuery(
            data: MediaQuery.of(ctx).copyWith(textScaler: const TextScaler.linear(2)),
            child: Directionality(
                textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
                child: w!)),
        home: Scaffold(
          body: SingleChildScrollView(
            child: Builder(
              builder: (_) => ListenableBuilder(
                listenable: c,
                builder: (ctx, _) => SettingsRow(
                  label: 'Max concurrent subagents',
                  description: 'How many subagents may run at the same time.',
                  control: SettingsCountStepper(
                    value: c.subagentMaxConcurrent,
                    min: 1,
                    max: 16,
                    label: 'Max',
                    decreaseLabel: 'Decrease',
                    increaseLabel: 'Increase',
                    onChanged: c.setSubagentMaxConcurrent,
                  ),
                ),
              ),
            ),
          ),
        ),
      ));
      await t.pump();
      expect(t.takeException(), isNull);
      final inc = find.byTooltip('Increase');
      expect(tester_enabled(t, inc), isFalse);
      await t.tap(find.byTooltip('Decrease'));
      await t.pump();
      expect(c.subagentMaxConcurrent, 15);
      expect(seen, [15]);
      c.setSubagentMaxConcurrent(99);
      expect(c.subagentMaxConcurrent, 16);
      c.setSubagentMaxConcurrent(0);
      expect(c.subagentMaxConcurrent, 1);
      expect(seen, [15, 16, 1]);
    });
  }
}

bool tester_enabled(WidgetTester t, Finder f) =>
    t.widget<IconButton>(find.ancestor(of: f, matching: find.byType(IconButton))).onPressed != null;
