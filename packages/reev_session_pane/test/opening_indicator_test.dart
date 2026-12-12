// Opening a session cold, or reconnecting to one with nothing to read yet, used
// to show the same empty block a brand-new draft gets - the icon and "no
// messages" line, plus the draft's suggested prompts from the host. The
// reference draws its opening indicator in that slot instead
// (ConversationTimeline mounts ConversationOpeningIndicator), one centered line
// rotating every 1.9 s with the timer inside the widget.
//
// Three things are pinned here, and the third is the one that would regress
// silently: the indicator replaces the empty block rather than sitting above it,
// it is gone the moment there are rows to read, and the rotation is the widget's
// own timer rather than something the pane drives.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/fixtures/fixtures.dart';
import 'package:reev_session_pane/src/model/rows.dart';
import 'package:reev_session_pane/src/model/state.dart';
import 'package:reev_session_pane/src/widgets/session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart' show ReevOpeningIndicator;

Widget app(SessionPaneState s, {Widget? emptyState}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiLight(),
      home: MediaQuery(
        data: const MediaQueryData(size: Size(412, 915)),
        child: Scaffold(
          body: SessionPane(
            controller: FixtureController(s),
            emptyStateBuilder: emptyState == null ? null : (_, __) => emptyState,
          ),
        ),
      ),
    );

const _empty = SessionPaneState(title: 'Opening');

void main() {
  testWidgets('an opening session draws the indicator, not the empty block',
      (t) async {
    await t.pumpWidget(app(
      const SessionPaneState(title: 'Opening', connecting: true),
      emptyState: const Text('suggested prompts'),
    ));
    await t.pump();
    expect(find.byType(ReevOpeningIndicator), findsOneWidget);
    expect(find.text('suggested prompts'), findsNothing,
        reason: 'the draft prompts belong to a draft, not to an opening session');
    expect(find.textContaining('working for you'), findsOneWidget);
    t.view.reset();
  });

  testWidgets('the rotation is the widget own timer', (t) async {
    await t.pumpWidget(app(const SessionPaneState(title: 'Opening', connecting: true)));
    await t.pump();
    expect(find.textContaining('working for you'), findsOneWidget);
    await t.pump(const Duration(milliseconds: 1900));
    expect(find.textContaining('Preparing your conversation'), findsOneWidget);
    await t.pump(const Duration(milliseconds: 1900));
    expect(find.textContaining('Almost there'), findsOneWidget);
    // Leave no periodic timer behind for the next test.
    await t.pumpWidget(const SizedBox.shrink());
    await t.pump();
  });

  // The reference's condition is a session with no first snapshot, and nothing
  // else: a reconnect is not an opening (SessionPane.tsx:4802). Pinned as a
  // negative because the first version of this mount drew the indicator for a
  // reconnect too, and that is a behaviour difference a green test would have
  // hidden.
  testWidgets('a reconnecting session is not an opening', (t) async {
    await t.pumpWidget(app(
      const SessionPaneState(
        title: 'Opening',
        connection: ConnectionStatus.reconnecting,
      ),
      emptyState: const Text('suggested prompts'),
    ));
    await t.pump();
    expect(find.byType(ReevOpeningIndicator), findsNothing);
    expect(find.text('suggested prompts'), findsOneWidget);
  });

  testWidgets('control: a draft that is not opening keeps the empty block',
      (t) async {
    await t.pumpWidget(app(_empty, emptyState: const Text('suggested prompts')));
    await t.pump();
    expect(find.byType(ReevOpeningIndicator), findsNothing);
    expect(find.text('suggested prompts'), findsOneWidget);
  });

  testWidgets('control: rows on screen outrank the indicator', (t) async {
    await t.pumpWidget(app(SessionPaneState(
      title: 'Opening',
      connecting: true,
      rows: const [UserInputRow('u1', text: 'hello')],
    )));
    await t.pump();
    expect(find.byType(ReevOpeningIndicator), findsNothing);
    expect(find.text('hello'), findsWidgets);
  });
}
