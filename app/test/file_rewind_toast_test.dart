// The sentence a user reads when a rewind cannot happen at all.
//
// This is the fault the row started from: the app used to answer a store that never opened
// with "some files are unsafe", which sends the user looking for a file that is fine. The
// backend now gives that case its own code; this pins that the app turns that code into its
// own sentence rather than the generic failure.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/screens/file_rewind.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

Widget _app(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [
        ReevL10n.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('a store that never opened says so, not the generic failure',
      (t) async {
    final r = await ReevL10n.delegate.load(const Locale('en'));
    await t.pumpWidget(_app(Builder(
      builder: (context) => TextButton(
        onPressed: () => ReevToaster.show(
          context,
          message:
              fileRewindRefusalText(r, FileRewindRefusal.unavailable),
          kind: ReevToastKind.warning,
        ),
        child: const Text('go'),
      ),
    )));
    await t.tap(find.text('go'));
    await t.pumpAndSettle();
    expect(find.text(r.chatChangeSummaryRewindDialogHostUnavailable),
        findsOneWidget,
        reason: 'the sentence for "File undo is not available on this device"');
    expect(find.text(r.chatChangeSummaryRewindDialogError), findsNothing,
        reason: 'the generic failure is what the user got before this cut');
    // The toast owns a 4-second timer; let it fire so the test binding has nothing
    // pending when it tears down.
    await t.pump(const Duration(seconds: 5));
    await t.pumpAndSettle();
  });

  test('every refusal has a sentence and the unavailable one is its own', () async {
    final r = await ReevL10n.delegate.load(const Locale('en'));
    for (final f in FileRewindRefusal.values) {
      expect(fileRewindRefusalText(r, f), isNotEmpty, reason: '$f');
    }
    expect(
      fileRewindRefusalText(r, FileRewindRefusal.unavailable),
      isNot(fileRewindRefusalText(r, FileRewindRefusal.other)),
      reason: 'one sentence for both is the defect this pair exists to end',
    );
  });
}
