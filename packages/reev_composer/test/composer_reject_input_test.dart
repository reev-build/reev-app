import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'fakes.dart';
import 'view_test.dart' as vt;

/// A session that refuses input says so and stops taking text (report row 48).
/// Reference ConversationComposer.tsx:3149-3156 @82a618d4 disables the field
/// and the submit for `mode === "reject"`, and :3144-3148 puts
/// remote.conversation.sendUnavailable in the placeholder. Ours dimmed the
/// send circle and left the field editable with no reason on screen.
void main() {
  testWidgets('a rejecting session explains itself and takes no text',
      (t) async {
    final l = await ReevL10n.delegate.load(const Locale('en'));
    final labels = composerLabelsFrom(l);
    final h = vt.H(snap: snapshotWith(mode: 'reject'));
    await h.mount(t, labelsOverride: labels);

    expect(find.text(l.remoteConversationSendUnavailable), findsOneWidget,
        reason: 'the placeholder carries the reason');
    expect(t.widget<TextField>(find.byType(TextField)).readOnly, isTrue,
        reason: 'the reference disables the field, not just the submit');
  });

  testWidgets('an ordinary session still takes text', (t) async {
    final l = await ReevL10n.delegate.load(const Locale('en'));
    final h = vt.H(snap: snapshotWith());
    await h.mount(t, labelsOverride: composerLabelsFrom(l));
    expect(t.widget<TextField>(find.byType(TextField)).readOnly, isFalse);
    expect(find.text(l.remoteConversationSendUnavailable), findsNothing);
  });
}
