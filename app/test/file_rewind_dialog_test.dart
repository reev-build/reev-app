// The rewind dialog, in both variants the reference ships: the change-summary
// one that lists safe files and can apply, and the edit-conflict one that lists
// only what cannot be reset and offers no apply at all.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/file_rewind_dialog.dart';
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

const _preview = FileRewindPreview(
  canApply: false,
  safeFiles: [
    FileRewindFile(path: 'lib/a.dart', action: 'restore', operationCount: 2),
  ],
  unsafeFiles: [
    FileRewindFile(
        path: 'lib/b.dart', operationCount: 1, reason: 'external_modified'),
  ],
  ignoredFiles: [
    FileRewindFile(
        path: 'build/out.txt', operationCount: 3, reason: 'bash_ignored'),
  ],
);

void main() {
  testWidgets('the summary variant lists the three kinds and refuses to apply',
      (t) async {
    await t.pumpWidget(_app(const FileRewindDialog(
      variant: FileRewindDialogVariant.fileRewind,
      preview: _preview,
    )));
    await t.pumpAndSettle();
    final r = await ReevL10n.delegate.load(const Locale('en'));
    // Counts are the reference's section titles.
    expect(find.text(r.chatChangeSummaryRewindDialogSafeTitle(1)), findsOneWidget);
    expect(find.text(r.chatChangeSummaryRewindDialogUnsafeTitle(1)), findsOneWidget);
    expect(
        find.text(r.chatChangeSummaryRewindDialogIgnoredTitle(1)), findsOneWidget);
    expect(find.byKey(const Key('file-rewind-file-lib/b.dart')), findsOneWidget);
    // An unsafe row says why, an ignored one too, a safe one says how many ops.
    expect(find.text(r.chatChangeSummaryRewindDialogReasonExternalModified),
        findsOneWidget);
    expect(find.text(r.chatChangeSummaryRewindDialogReasonBashIgnored),
        findsOneWidget);
    expect(find.text(r.chatChangeSummaryRewindDialogOperationCount(2)),
        findsOneWidget);
    // canApply false: the confirm is off and the dialog says why.
    final apply = t.widget<FilledButton>(find.byKey(const Key('file-rewind-apply')));
    expect(apply.onPressed, isNull);
    expect(find.byKey(const Key('file-rewind-cannot-apply')), findsOneWidget);
    expect(find.byKey(const Key('file-rewind-conversation-only')), findsNothing);
  });

  testWidgets('an all-safe preview enables the apply', (t) async {
    var applied = 0;
    await t.pumpWidget(_app(FileRewindDialog(
      variant: FileRewindDialogVariant.fileRewind,
      preview: const FileRewindPreview(canApply: true, safeFiles: [
        FileRewindFile(path: 'lib/a.dart', action: 'restore', operationCount: 2),
      ]),
      onApply: () => applied++,
    )));
    await t.pumpAndSettle();
    final apply = t.widget<FilledButton>(find.byKey(const Key('file-rewind-apply')));
    expect(apply.onPressed, isNotNull);
    expect(find.byKey(const Key('file-rewind-cannot-apply')), findsNothing);
    await t.tap(find.byKey(const Key('file-rewind-apply')));
    expect(applied, 1);
  });

  testWidgets('the edit-conflict variant has no apply and no safe section',
      (t) async {
    var conversationOnly = 0;
    await t.pumpWidget(_app(FileRewindDialog(
      variant: FileRewindDialogVariant.editConflict,
      preview: _preview,
      onConversationOnly: () => conversationOnly++,
    )));
    await t.pumpAndSettle();
    final r = await ReevL10n.delegate.load(const Locale('en'));
    expect(find.text(r.chatEditWorkspaceConflictTitle), findsOneWidget);
    expect(find.byKey(const Key('file-rewind-apply')), findsNothing);
    // The safe list is the summary variant's; a conflicting edit has nothing to
    // offer from it.
    expect(find.text(r.chatChangeSummaryRewindDialogSafeTitle(1)), findsNothing);
    expect(find.byKey(const Key('file-rewind-file-lib/b.dart')), findsOneWidget);
    await t.tap(find.byKey(const Key('file-rewind-conversation-only')));
    expect(conversationOnly, 1);
  });

  testWidgets('loading and error are their own states', (t) async {
    await t.pumpWidget(_app(const FileRewindDialog(
      variant: FileRewindDialogVariant.fileRewind,
      loading: true,
    )));
    // The spinner never settles, so this reads the frame instead of waiting.
    await t.pump();
    final r = await ReevL10n.delegate.load(const Locale('en'));
    expect(find.text(r.chatChangeSummaryRewindDialogLoading), findsOneWidget);

    await t.pumpWidget(_app(const FileRewindDialog(
      variant: FileRewindDialogVariant.fileRewind,
      error: 'boom',
    )));
    await t.pumpAndSettle();
    // No preview and an error: the no-preview line plus the error line.
    expect(find.text(r.chatChangeSummaryRewindDialogNoPreview), findsOneWidget);
    expect(find.byKey(const Key('file-rewind-error')), findsOneWidget);
  });
}
