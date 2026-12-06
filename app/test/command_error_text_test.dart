// A rejected command must not be described as a command this build cannot
// serve. The phone showed "This server doesn't support that command yet" while
// the hub was serving that command and rejecting it for a stale revision: the
// sentence is the fallback for any unmapped command failure, and it sends the
// person to update an app that is already current.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/hub_error_text.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  Future<String> textFor(WidgetTester t, Object error) async {
    var out = '';
    await t.pumpWidget(MaterialApp(
      locale: const Locale('en'),
      localizationsDelegates: AppL10n.delegates,
      supportedLocales: AppL10n.supportedLocales,
      theme: ReevTheme.zaiDark(),
      home: Builder(builder: (c) {
        out = commandErrorText(c, error);
        return Text(out);
      }),
    ));
    // Localizations resolve on a later frame; read after it.
    await t.pumpAndSettle();
    return out;
  }

  testWidgets('a rejected command shows the reason, not "unsupported"',
      (t) async {
    // The shape the client throws when a CAS command comes back Stale: the
    // status and the reason code in prose, and no `reev.error.` token.
    final text = await textFor(
        t, StateError('setAutoDrain stale proto.staleRevision'));
    expect(text, isNot(contains('support that command')),
        reason: 'the host serves setAutoDrain; it rejected this one');
    expect(text, contains('proto.staleRevision'),
        reason: 'the hub said why, and the user gets to see it');
  });

  testWidgets('a command this host does not serve still says so', (t) async {
    final text = await textFor(
        t, StateError('command rejected: fault.command.notImplemented'));
    expect(text, contains('support that command'),
        reason: 'the one case the sentence is for');
  });

  testWidgets('the ack-shaped path follows the same rule', (t) async {
    late String stale;
    late String missing;
    await t.pumpWidget(MaterialApp(
      locale: const Locale('en'),
      localizationsDelegates: AppL10n.delegates,
      supportedLocales: AppL10n.supportedLocales,
      theme: ReevTheme.zaiDark(),
      home: Builder(builder: (c) {
        stale = commandErrorCodeText(c, 'proto.staleRevision',
            raw: 'proto.staleRevision');
        missing = commandErrorCodeText(c, 'fault.command.notImplemented',
            raw: 'fault.command.notImplemented');
        return const SizedBox.shrink();
      }),
    ));
    await t.pumpAndSettle();
    expect(stale, contains('proto.staleRevision'));
    expect(stale, isNot(contains('support that command')));
    expect(missing, contains('support that command'));
  });
}
