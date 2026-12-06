// The effort slider reads along the reading direction: Min at the leading
// edge. Before this, tap mapped dx from the left and the painter drew from
// the left in both languages, so in Arabic the scale read Min where Max
// should be and a tap landed on the wrong value - a user setting the wrong
// effort, not a cosmetic mirror. The value a tap produces is the assertion.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/widgets/model_sheet.dart';

const levels = ['Min', 'Low', 'Medium', 'High', 'Max'];

Widget scene(Locale locale, ValueChanged<int>? onEffort) => MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        backgroundColor: const Color(0xFF000000),
        body: ModelSheet(
          provider: const ModelSheetProviderEntry(
              id: 'regolo', label: 'regolo', chip: 'API'),
          models: const [ModelSheetEntry(id: 'glm', label: 'glm5.2')],
          providers: const [],
          selectedModelId: 'glm',
          activeProviderId: 'regolo',
          effortLevels: levels,
          effortIndex: 2,
          onEffort: onEffort,
        ),
      ),
    );

Future<int?> tapAt(WidgetTester t, Locale locale, double fraction) async {
  int? got;
  await t.pumpWidget(const SizedBox());
  await t.pumpWidget(scene(locale, (i) => got = i));
  await t.pumpAndSettle();
  final rect = t.getRect(find.byKey(const Key('effort-slider')));
  await t.tapAt(Offset(rect.left + rect.width * fraction,
      rect.top + rect.height / 2));
  await t.pumpAndSettle();
  return got;
}

void main() {
  testWidgets('a tap produces the value under the finger in both directions',
      (t) async {
    // The far edge from the reading start is Min in English and Max in
    // Arabic; the near edge is the reverse. A wrong value, not a wrong
    // pixel, is the defect this catches.
    expect(await tapAt(t, const Locale('en'), 0.05), 0,
        reason: 'en: near the left edge is Min');
    expect(await tapAt(t, const Locale('en'), 0.95), 4,
        reason: 'en: near the right edge is Max');
    expect(await tapAt(t, const Locale('ar'), 0.05), 4,
        reason: 'ar: near the left edge is Max');
    expect(await tapAt(t, const Locale('ar'), 0.95), 0,
        reason: 'ar: near the right edge is Min');
    // The middle lands on the middle in both.
    expect(await tapAt(t, const Locale('ar'), 0.5), 2);
    expect(await tapAt(t, const Locale('en'), 0.5), 2);
  });

  testWidgets('the effort row keeps label before value in both directions',
      (t) async {
    // The tap test asserts the value a tap produces, so a refactor that
    // swapped the Row's children would keep it green while the row read
    // "Max Effort" in English. Pin the order too: the label leads in the
    // reading direction and the value sits between it and the spacer.
    await t.pumpWidget(const SizedBox());
    await t.pumpWidget(scene(const Locale('en'), null));
    await t.pumpAndSettle();
    final enLabel = t.getRect(find.text('Effort'));
    final enValue = t.getRect(find.text('Medium'));
    expect(enLabel.left, lessThan(enValue.left),
        reason: 'en: label first, then value');

    await t.pumpWidget(const SizedBox());
    await t.pumpWidget(scene(const Locale('ar'), null));
    await t.pumpAndSettle();
    final arLabel = t.getRect(find.text('\u0627\u0644\u062c\u0647\u062f'));
    final arValue = t.getRect(find.text('Medium'));
    expect(arLabel.left, greaterThan(arValue.left),
        reason: 'ar: label at the right, value to its left');
  });
}
