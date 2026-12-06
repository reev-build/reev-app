import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/widgets/suggested_prompts.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// The chips row is a horizontal scroll whose content is wider than the phone:
/// measured at 390 dp the four chips need 565.7 in English and 546.2 in Arabic
/// against a 358 viewport, so the third chip is cut mid-word. The fade is the
/// only thing that says "more content this way", so these assert exactly when it
/// is there and - the half that matters - when it is not.
// The row now watches the served-suggestion provider, so it needs a scope; with
// no transport overridden the provider answers empty and the local four show,
// which is exactly what these fade measurements were taken against.
Widget _host(double width, {Locale locale = const Locale('en')}) => ProviderScope(
      child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: const [
        ...ReevL10n.localizationsDelegates,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Scaffold(
        body: SizedBox(
          width: width,
          child: SuggestedPrompts(onOpenAutomations: () {}),
        ),
      ),
    ));

void main() {
  testWidgets('an overflowing row fades only the edge with content beyond it',
      (t) async {
    t.view.physicalSize = const Size(390, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(390));
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('suggested.fade.trailing')), findsOneWidget);
    expect(find.byKey(const ValueKey('suggested.fade.leading')), findsNothing);
  });

  testWidgets('scrolled to the end, the leading edge fades and the trailing stops',
      (t) async {
    t.view.physicalSize = const Size(390, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(390));
    await t.pumpAndSettle();

    final scrollable = find.descendant(
        of: find.byKey(const ValueKey('home.suggestions')),
        matching: find.byType(Scrollable));
    final pos = t.state<ScrollableState>(scrollable).position;
    pos.jumpTo(pos.maxScrollExtent);
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('suggested.fade.leading')), findsOneWidget);
    expect(find.byKey(const ValueKey('suggested.fade.trailing')), findsNothing);
  });

  testWidgets('a row that fits has no fade at all, in either direction',
      (t) async {
    t.view.physicalSize = const Size(1200, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(1200));
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('suggested.fade.leading')), findsNothing);
    expect(find.byKey(const ValueKey('suggested.fade.trailing')), findsNothing);
  });

  testWidgets('Arabic overflows too, so the fade is not a Latin-only fix',
      (t) async {
    t.view.physicalSize = const Size(390, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(390, locale: const Locale('ar')));
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('suggested.fade.trailing')), findsOneWidget);
    expect(find.byKey(const ValueKey('suggested.fade.leading')), findsNothing);
  });
}
