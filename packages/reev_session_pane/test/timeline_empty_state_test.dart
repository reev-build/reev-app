// The empty-state slot on TimelineView is what carries the session draft's
// suggested prompts. Two things can fail silently here: the slot renders when
// there are rows to read (a suggestion strip over a live conversation), or it
// never renders at all. This pins both directions without the app.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

const _physical = Size(412 * 2.75, 915 * 2.75);
const _dpr = 2.75;

Widget _app(List<ConversationRow> rows, {Widget? emptyState}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: TimelineView(
          rows: rows,
          emptyState: emptyState,
          emptyLabel: 'Nothing here yet',
        ),
      ),
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('an empty timeline renders the empty-state slot', (t) async {
    t.view.physicalSize = _physical;
    t.view.devicePixelRatio = _dpr;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(
      const [],
      emptyState: const Text('suggested', key: ValueKey('slot')),
    ));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const ValueKey('slot')), findsOneWidget);
    expect(find.text('Nothing here yet'), findsOneWidget,
        reason: 'the empty label stays under the slot');
  });

  testWidgets('one row means no empty-state slot', (t) async {
    t.view.physicalSize = _physical;
    t.view.devicePixelRatio = _dpr;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(
      [AssistantTextRow('r1', markdown: 'Answer one')],
      emptyState: const Text('suggested', key: ValueKey('slot')),
    ));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const ValueKey('slot')), findsNothing);
    expect(find.text('Nothing here yet'), findsNothing);
  });
  testWidgets('a viewport shorter than the empty state clips and scrolls',
      (t) async {
    t.view.physicalSize = _physical;
    t.view.devicePixelRatio = _dpr;
    addTearDown(t.view.reset);
    // Landscape with the keyboard up: the pane hands the transcript 0 to 18px
    // while the composer keeps its own line, so the empty state is taller than
    // the slot it is given. It has to clip and scroll - a fixed Column centred
    // in that slot overflows, which is what a user sees on rotation.
    for (final h in [0.0, 18.0]) {
      await t.pumpWidget(MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ReevTheme.zaiLight(),
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        home: Scaffold(
          body: SizedBox(
            height: h,
            child: const TimelineView(
              rows: [],
              emptyState: SizedBox(
                  height: 55,
                  child: Text('suggested', key: ValueKey('slot'))),
              emptyLabel: 'Nothing here yet',
            ),
          ),
        ),
      ));
      await t.pump(const Duration(milliseconds: 300));
      expect(t.takeException(), isNull,
          reason: 'at ${h}px the empty state must clip and scroll, not overflow');
      expect(find.byKey(const ValueKey('slot')), findsOneWidget);
      expect(find.byType(Scrollable), findsWidgets);
    }
  });
}
