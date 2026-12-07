// The order has one owner: the row builder sorts, the sheet only sets the
// choice. Reference TaskList.tsx:36,64 @82a618d4 takes sortBy as a prop and
// never draws a control, and the sidebar's own view-options sheet carries the
// sort rows (catalog keys workspaceSidebar.sortBy / sortByCreated /
// sortByUpdated / sortByManual, one "Filter and sort" surface behind the
// header's filter button). So the sheet reports a pick and the provider stores
// it; nothing in the list draws its own chooser.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar_sort.dart';
import 'package:reev_app/sidebar/sidebar_view.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart' hide Row;

Widget _wrap(Widget child, {Locale locale = const Locale('en')}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

Finder _checkIn(String key) => find.descendant(
    of: find.byKey(ValueKey(key)), matching: find.byIcon(Icons.check));

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('the sheet offers the three sorts and marks the current one', (t) async {
    SidebarSort? picked;
    await t.pumpWidget(_wrap(Builder(builder: (ctx) {
      return TextButton(
        key: const ValueKey('open'),
        onPressed: () => showSidebarViewSheet(
          context: ctx,
          current: SidebarView.projects,
          sort: SidebarSort.created,
          onPick: (_) {},
          onSort: (v) => picked = v,
        ),
        child: const Text('open'),
      );
    })));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('open')));
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('sb.sort.manual')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.sort.created')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.sort.updated')), findsOneWidget);
    // The catalog's own words, not strings invented here.
    expect(find.text('Custom'), findsOneWidget);
    expect(find.text('Created'), findsOneWidget);
    expect(find.text('Updated'), findsOneWidget);

    // The check sits on the current sort only.
    expect(_checkIn('sb.sort.created'), findsOneWidget);
    expect(_checkIn('sb.sort.manual'), findsNothing);
    expect(_checkIn('sb.sort.updated'), findsNothing);

    await t.tap(find.byKey(const ValueKey('sb.sort.updated')));
    await t.pumpAndSettle();
    expect(picked, SidebarSort.updated);
    // The sheet closes on a pick, so the list is not left under an overlay.
    expect(find.byKey(const ValueKey('sb.sort.updated')), findsNothing);
  });

  testWidgets('view rows and sort rows each carry their own check', (t) async {
    await t.pumpWidget(_wrap(Consumer(builder: (ctx, ref, _) {
      return TextButton(
        key: const ValueKey('open'),
        onPressed: () => showSidebarViewSheet(
          context: ctx,
          current: SidebarView.recent,
          sort: SidebarSort.manual,
          onPick: (_) {},
          onSort: (_) {},
        ),
        child: const Text('open'),
      );
    })));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('open')));
    await t.pumpAndSettle();

    expect(_checkIn('sb.view.recent'), findsOneWidget);
    expect(_checkIn('sb.sort.manual'), findsOneWidget);
    // One check per section, no more: a second current row would be a second
    // owner of the same choice.
    expect(find.byIcon(Icons.check), findsNWidgets(2));
  });

  testWidgets('a pick through the sheet persists and the provider follows', (t) async {
    await t.pumpWidget(ProviderScope(
      child: _wrap(Consumer(builder: (ctx, ref, _) {
        return TextButton(
          key: const ValueKey('open'),
          onPressed: () => showSidebarViewSheet(
            context: ctx,
            current: ref.read(sidebarViewProvider),
            sort: ref.read(sidebarSortProvider),
            onPick: (v) => setSidebarView(ref, v),
            onSort: (v) => setSidebarSort(ref, v),
          ),
          child: const Text('open'),
        );
      })),
    ));
    await t.pumpAndSettle();
    final container =
        ProviderScope.containerOf(t.element(find.byKey(const ValueKey('open'))));
    expect(container.read(sidebarSortProvider), SidebarSort.manual);

    await t.tap(find.byKey(const ValueKey('open')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('sb.sort.updated')));
    await t.pumpAndSettle();

    expect(container.read(sidebarSortProvider), SidebarSort.updated);
    expect(
        container.read(prefsRepositoryProvider).getString('reev.sidebar-sort'),
        'updated');
  });

  testWidgets('the check carries the selection; the label keeps its weight',
      (t) async {
    await t.pumpWidget(_wrap(Builder(builder: (ctx) {
      return TextButton(
        key: const ValueKey('open'),
        onPressed: () => showSidebarViewSheet(
          context: ctx,
          current: SidebarView.projects,
          sort: SidebarSort.created,
          onPick: (_) {},
          onSort: (_) {},
        ),
        child: const Text('open'),
      );
    })));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('open')));
    await t.pumpAndSettle();

    TextStyle styleOf(String label) =>
        t.widget<Text>(find.text(label)).style!;
    // One selection style for the whole sheet: the check, not the weight. Two
    // styles in one sheet reads as a bug, not as emphasis.
    expect(styleOf('Custom').fontWeight, styleOf('Created').fontWeight);
    expect(styleOf('By project').fontWeight, styleOf('Recently updated').fontWeight);
  });

  testWidgets('the sort word is the Arabic catalog value under ar', (t) async {
    await t.pumpWidget(_wrap(
      Builder(builder: (ctx) {
        return TextButton(
          key: const ValueKey('open'),
          onPressed: () => showSidebarViewSheet(
            context: ctx,
            current: SidebarView.projects,
            sort: SidebarSort.manual,
            onPick: (_) {},
            onSort: (_) {},
          ),
          child: const Text('open'),
        );
      }),
      locale: const Locale('ar'),
    ));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('open')));
    await t.pumpAndSettle();

    expect(find.text('مخصص'), findsOneWidget);
    expect(find.text('Custom'), findsNothing);
  });
}
