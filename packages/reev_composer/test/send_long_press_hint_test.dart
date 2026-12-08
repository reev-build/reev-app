import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/l10n.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// Held press on Send queues instead of steering (report row 37). The gesture
/// is not discoverable on a phone by itself; the reference at least names it on
/// the send control (`resolveFollowupModifierTooltip`, followupModeSettings.ts
/// :70-90 @82a618d4), and our button already renders [sendLongPressHint] as its
/// semantics hint. Nothing supplied one, so a screen reader said nothing.
void main() {
  test('the labels carry the catalog string Add to queue', () async {
    final l = await ReevL10n.delegate.load(const Locale('en'));
    final labels = composerLabelsFrom(l);
    expect(labels.sendLongPressHint, l.chatFollowupAddToQueue);
    expect(labels.sendLongPressHint, 'Add to queue');
  });

  testWidgets('the held press announces what it does', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevComposer(
          controller: ReevComposerController(),
          hint: 'Message',
          sendLabel: 'Send',
          stopLabel: 'Stop',
          attachLabel: 'Attach',
          sendLongPressHint: 'Add to queue',
          onSend: () {},
          onSendLongPress: () {},
        ),
      ),
    ));
    final node = t.getSemantics(find.bySemanticsLabel('Send'));
    expect(node.hint, 'Add to queue');
    h.dispose();
  });
}
