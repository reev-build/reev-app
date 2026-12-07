import 'dart:typed_data';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/attach.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_app/shell/share_intake.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

/// The cap has to hold at every door a file can come in by. The arithmetic is
/// one shared function, so it is tested once; the wiring is tested where each
/// door uses it.
void main() {
  test('an intake takes what fits and no more', () {
    expect(intakeTake(12, used: 0, room: 7), 7,
        reason: 'twelve files into seven places takes seven');
    expect(intakeTake(12, used: 3, room: 10), 7,
        reason: 'three chips already spent leave seven of ten');
    expect(intakeTake(12, used: 0, room: attachmentMaxCount), 10);
    expect(intakeTake(2, used: 0, room: 5), 2,
        reason: 'a small intake is not padded up to the room');
    expect(intakeTake(4, used: 0, room: 0), 0,
        reason: 'a full composer takes nothing');
    expect(intakeTake(4, used: 0, room: -2), 0,
        reason: 'an over-full composer never goes further over');
  });

  testWidgets('a full composer takes no share files and reports the overflow',
      (tester) async {
    final registry = AttachmentRegistry();
    late WidgetRef captured;
    await tester.pumpWidget(ProviderScope(
      overrides: [attachmentRegistryProvider.overrideWithValue(registry)],
      child: Consumer(builder: (c, ref, _) {
        captured = ref;
        return const SizedBox();
      }),
    ));
    final container =
        ProviderScope.containerOf(tester.element(find.byType(SizedBox)));
    final scope = ComposerScope('ns', 'host', 'p');
    // Keep the auto-dispose uploads list alive while the share runs.
    final sub = container.listen(attachmentUploadsProvider(scope), (_, _) {});
    addTearDown(sub.close);
    for (var i = 0; i < attachmentMaxCount; i++) {
      container
          .read(attachmentUploadsProvider(scope).notifier)
          .add(AttachmentUpload('id$i', 'f$i.png'));
    }

    final payload = SharePayload.fromWire({
      'files': [
        for (var i = 0; i < 12; i++)
          {'path': '/data/cache/share/$i.png', 'name': 's$i.png', 'mime': 'image/png', 'size': 10}
      ],
    })!;
    final report = await applyShare(
      captured,
      const ComposerKey(WorkspaceKey('/w'), ComposerScope('ns', 'host', 'p'), 's1'),
      payload,
    );

    expect(report.added, 0, reason: 'a full composer takes no files');
    expect(report.overLimit, 12,
        reason: 'every file is reported as over the limit, not dropped silently');
    expect(registry.bytesFor('up-1'), isNull,
        reason: 'nothing was registered: the refusal happens before any read');
  });

  testWidgets('a full composer refuses a pasted image', (tester) async {
    final registry = AttachmentRegistry();
    late WidgetRef captured;
    await tester.pumpWidget(ProviderScope(
      overrides: [attachmentRegistryProvider.overrideWithValue(registry)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: ReevL10n.supportedLocales,
        localizationsDelegates: ReevL10n.localizationsDelegates,
        home: Scaffold(
          body: Consumer(builder: (c, ref, _) {
            captured = ref;
            return const SizedBox();
          }),
        ),
      ),
    ));
    final container =
        ProviderScope.containerOf(tester.element(find.byType(SizedBox)));
    const scope = ComposerScope('ns', 'host', 'p');
    final sub = container.listen(attachmentUploadsProvider(scope), (_, _) {});
    addTearDown(sub.close);
    for (var i = 0; i < attachmentMaxCount; i++) {
      container
          .read(attachmentUploadsProvider(scope).notifier)
          .add(AttachmentUpload('id$i', 'f$i.png'));
    }

    await pasteIntoComposer(
      tester.element(find.byType(SizedBox)),
      captured,
      const ComposerKey(WorkspaceKey('/w'), ComposerScope('ns', 'host', 'p'), 's1'),
      KeyboardInsertedContent(
        mimeType: 'image/png',
        uri: 'content://paste/1',
        data: Uint8List.fromList([1, 2, 3]),
      ),
    );

    expect(registry.bytesFor('up-1'), isNull,
        reason: 'the paste is refused before its bytes are registered');
    expect(container.read(attachmentUploadsProvider(scope)), hasLength(10),
        reason: 'no eleventh chip');
    // Let the warning toast's own timer run out so the test leaves no pending
    // work behind (it is 4s, see ReevToaster).
    await tester.pump(const Duration(seconds: 5));
  });
}
