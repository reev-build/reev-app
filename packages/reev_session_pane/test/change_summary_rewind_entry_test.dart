// The rewind entry on a change-summary row is the one thing standing between the
// turn header's answer and what a person sees, and nothing covered it: the pane
// suite built no change-summary row at all, and the app's change-summary tests go
// through the app and never exercise this predicate path.
//
// row_view.dart draws the entry only when the host serves the preview AND the
// row's own header claims the rewind (host.canRewindFiles(rowId) == true). Null
// is false. The distinction this file pins is absent versus disabled: when the
// header says no, there is no control at all, not a greyed one - a drawn control
// that cannot act promises something the wire never said.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/interfaces/controller.dart';
import 'package:reev_session_pane/src/model/rows.dart';
import 'package:reev_session_pane/src/widgets/row_view.dart';

Widget wrap(Widget child, {SessionPaneHost host = const SessionPaneHost()}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: const Locale('en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiLight(),
    home: MediaQuery(
      data: const MediaQueryData(size: Size(500, 900)),
      child: Scaffold(
        body: RowRenderContext(
          host: host,
          child: SizedBox(width: 500, child: SingleChildScrollView(child: child)),
        ),
      ),
    ),
  );
}

ChangeSummaryRow summary() => const ChangeSummaryRow('cs-1',
    files: [(path: 'lib/a.dart', added: 3, removed: 1)]);

void main() {
  testWidgets('the entry is drawn when the header claims the rewind',
      (t) async {
    final asked = <String>[];
    await t.pumpWidget(wrap(
      RowView(summary()),
      host: SessionPaneHost(
        onRewindFiles: asked.add,
        // Per row: another row's id answers false, so this cannot pass by
        // returning true for everything.
        canRewindFiles: (id) => id == 'cs-1',
      ),
    ));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('cs-rewind')), findsOneWidget);
    await t.tap(find.byKey(const Key('cs-rewind')));
    await t.pumpAndSettle();
    expect(asked, ['cs-1'],
        reason: 'the entry opens the preview for the row it belongs to');
  });

  testWidgets('a header that says no leaves no entry at all, not a disabled one',
      (t) async {
    await t.pumpWidget(wrap(
      RowView(summary()),
      host: SessionPaneHost(
        onRewindFiles: (_) {},
        canRewindFiles: (_) => false,
      ),
    ));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('cs-rewind')), findsNothing);
    expect(find.byType(TextButton), findsNothing,
        reason: 'a disabled control would be a different product decision');
  });

  testWidgets('no predicate at all is treated as no', (t) async {
    await t.pumpWidget(wrap(
      RowView(summary()),
      host: SessionPaneHost(onRewindFiles: (_) {}),
    ));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('cs-rewind')), findsNothing);
  });

  testWidgets('the predicate is asked for this row id, not any row', (t) async {
    final askedFor = <String>[];
    await t.pumpWidget(wrap(
      RowView(summary()),
      host: SessionPaneHost(
        onRewindFiles: (_) {},
        canRewindFiles: (id) {
          askedFor.add(id);
          return false;
        },
      ),
    ));
    await t.pumpAndSettle();
    expect(askedFor, contains('cs-1'));
    expect(askedFor.where((id) => id != 'cs-1'), isEmpty);
  });
}
