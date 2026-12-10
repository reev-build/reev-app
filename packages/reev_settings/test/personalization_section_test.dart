import 'package:flutter/widgets.dart' show Size, Widget;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart' show ReevTextField;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// A wire whose reads and writes are scripted, so each rule can be driven from the outside: what the
/// file holds, what a save does, and whether the save landed.
class _ScriptedWire {
  _ScriptedWire({this.file, this.onWrite});

  UserInstructionsDocument? file;

  /// What a save does. Null means "it landed": the file becomes what was sent.
  Future<UserInstructionsDocument> Function(String content)? onWrite;
  int reads = 0;
  final List<String> writes = [];

  Future<UserInstructionsDocument> call(String? content) async {
    if (content == null) {
      reads++;
      final f = file;
      if (f == null) throw const UserInstructionsUnavailable();
      return f;
    }
    writes.add(content);
    final handler = onWrite;
    if (handler != null) return handler(content);
    final doc = _doc(content);
    file = doc;
    return doc;
  }
}

UserInstructionsDocument _doc(String content, {int maxBytes = 100 * 1024}) =>
    UserInstructionsDocument(
      content: content,
      exists: content.isNotEmpty,
      bytes: content.length,
      maxBytes: maxBytes,
    );

void main() {
  const phone = Size(390, 844);

  Finder editor() => find.byType(ReevTextField);

  SettingsPillButton button(WidgetTester t, String label) => t.widget(
    find.byWidgetPredicate((w) => w is SettingsPillButton && w.label == label),
  );

  Finder buttonFinder(String label) => find.byWidgetPredicate(
    (w) => w is SettingsPillButton && w.label == label,
  );

  Widget app(_ScriptedWire wire) => settingsApp(
    section: SettingsSectionId.personalization,
    env: SettingsEnv(
      isDesktop: true,
      isMac: true,
      userInstructionsWire: wire.call,
    ),
  );

  testWidgets('a failed read offers a retry and draws no editor at all', (
    t,
  ) async {
    // The dangerous shape is an editor with a blank baseline after a read that failed: one save and
    // the person's file is gone. So the editor does not exist until a read has answered.
    var fail = true;
    final wire = _ScriptedWire(file: _doc('be brief'));
    final scripted = (String? content) async {
      if (content == null && fail) {
        wire.reads++;
        throw const UserInstructionsUnavailable();
      }
      return wire.call(content);
    };
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.personalization,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          userInstructionsWire: scripted,
        ),
      ),
      phone,
    );

    expect(editor(), findsNothing, reason: 'no baseline, so no editor');
    expect(buttonFinder('Retry'), findsOneWidget);

    fail = false;
    await t.tap(buttonFinder('Retry'));
    await t.pumpAndSettle();

    expect(editor(), findsOneWidget);
    expect(t.widget<ReevTextField>(editor()).controller?.text, 'be brief');
  });

  testWidgets('saving sends the text and only then moves the baseline', (
    t,
  ) async {
    final wire = _ScriptedWire(file: _doc('old text'));
    await pumpAt(t, app(wire), phone);

    expect(t.widget<ReevTextField>(editor()).controller?.text, 'old text');
    // Nothing typed: there is nothing to save, and the button says so.
    expect(button(t, 'Save').onPressed, isNull);

    await t.enterText(editor(), 'new text');
    await t.pumpAndSettle();
    expect(button(t, 'Save').onPressed, isNotNull);

    await t.tap(buttonFinder('Save'));
    await t.pumpAndSettle();

    expect(wire.writes, ['new text'], reason: 'the exact text, once');
    expect(
      button(t, 'Save').onPressed,
      isNull,
      reason:
          'the baseline moved to what the file now holds, so there is nothing left to save',
    );
  });

  testWidgets(
    'over the cap the save is not offered, and the route is never asked',
    (t) async {
      // maxBytes 4 with a one-byte file: typing four more bytes is over. The widget refuses to offer a
      // save it knows the route will refuse, and it does not ask the route to find out.
      final wire = _ScriptedWire(file: _doc('a', maxBytes: 4));
      await pumpAt(t, app(wire), phone);

      await t.enterText(editor(), 'abcde');
      await t.pumpAndSettle();

      expect(button(t, 'Save').onPressed, isNull);
      await t.tap(buttonFinder('Save'));
      await t.pumpAndSettle();
      expect(
        wire.writes,
        isEmpty,
        reason: 'a blocked save does not reach the route',
      );
    },
  );

  testWidgets('cancel puts the file text back and writes nothing', (t) async {
    final wire = _ScriptedWire(file: _doc('keep this'));
    await pumpAt(t, app(wire), phone);

    await t.enterText(editor(), 'discard this');
    await t.pumpAndSettle();
    await t.tap(buttonFinder('Cancel'));
    await t.pumpAndSettle();

    expect(t.widget<ReevTextField>(editor()).controller?.text, 'keep this');
    expect(wire.writes, isEmpty);
    expect(button(t, 'Save').onPressed, isNull);
  });

  testWidgets('a save that did not land keeps the text and reports it as failed', (
    t,
  ) async {
    // The wire compares the route's answer with what it sent, so "200 but nothing written" arrives
    // here as a failure. The text stays in the editor and the baseline does not move.
    final wire = _ScriptedWire(
      file: _doc('original'),
      onWrite: (content) async {
        throw UserInstructionsNotLanded(content.length, 0);
      },
    );
    await pumpAt(t, app(wire), phone);

    await t.enterText(editor(), 'typed');
    await t.pumpAndSettle();
    await t.tap(buttonFinder('Save'));
    await t.pumpAndSettle();

    expect(t.widget<ReevTextField>(editor()).controller?.text, 'typed');
    expect(
      button(t, 'Save').onPressed,
      isNotNull,
      reason:
          'still dirty: nothing was saved, so there is still something to save',
    );
    expect(find.textContaining('did not land'), findsOneWidget);
  });

  testWidgets('with no route there is no editor, only where to find one', (
    t,
  ) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.personalization,
        env: const SettingsEnv(isDesktop: true, isMac: true),
      ),
      phone,
    );

    expect(editor(), findsNothing);
    expect(buttonFinder('Save'), findsNothing);
    expect(find.textContaining('available on this device'), findsOneWidget);
  });
}
