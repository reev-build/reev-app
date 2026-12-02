import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  String? clip;
  setUp(() {
    clip = null;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        clip = (call.arguments as Map)['text'] as String?;
        return null;
      }
      if (call.method == 'Clipboard.getData') {
        return <String, dynamic>{'text': clip};
      }
      return null;
    });
  });
  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null);
  });
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
    );

    testWidgets('hash long-press copies full hash $tag', (t) async {
      useSize(t);
      await t.pumpWidget(
        wrap(const Center(child: GitCode('abc1234', copyText: 'abc1234fullhash'))),
      );
      await t.longPress(find.text('abc1234'));
      await t.pumpAndSettle();
      expect(find.text(rtl ? 'نسخ' : 'Copy'), findsOneWidget);
      await t.tap(find.text(rtl ? 'نسخ' : 'Copy'));
      await t.pump();
      await t.pump(const Duration(seconds: 5)); // let the copied toast timer expire
      expect(clip, 'abc1234fullhash');
      expect(t.takeException(), isNull);
    });

    testWidgets('diff line long-press: copy and add note $tag', (t) async {
      useSize(t);
      final notes = GitReviewNotesController();
      const diff = GitDiffResult(
        path: 'lib/main.dart',
        availability: GitDiffAvailability.patch,
        patch: patch,
      );
      await t.pumpWidget(
        wrap(
          SingleChildScrollView(
            child: GitDiffBody(
              diff: diff,
              loading: false,
              strings: GitStrings.en,
              notes: notes,
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      final line = find.textContaining("print('b')");
      expect(line, findsOneWidget);
      await t.longPress(line);
      await t.pumpAndSettle();
      expect(find.text(rtl ? 'نسخ' : 'Copy'), findsOneWidget);
      expect(find.text(rtl ? 'إضافة ملاحظة' : 'Add note'), findsOneWidget);
      await t.tap(find.text(rtl ? 'إضافة ملاحظة' : 'Add note'));
      await t.pumpAndSettle();
      // Note sheet: write and save.
      await t.enterText(find.byType(TextField), 'looks good');
      await t.tap(find.text(rtl ? 'حفظ الملاحظة' : 'Save note'));
      await t.pumpAndSettle();
      expect(notes.notes.length, 1);
      expect(notes.notes.single.path, 'lib/main.dart');
      expect(notes.notes.single.body, 'looks good');
      expect(notes.notes.single.lineContent, contains("print('b')"));
      expect(t.takeException(), isNull);
    });

    testWidgets('diff line without notes controller: copy only $tag', (
      t,
    ) async {
      useSize(t);
      const diff = GitDiffResult(
        path: 'lib/main.dart',
        availability: GitDiffAvailability.patch,
        patch: patch,
      );
      await t.pumpWidget(
        wrap(
          const SingleChildScrollView(
            child: GitDiffBody(
              diff: diff,
              loading: false,
              strings: GitStrings.en,
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      await t.longPress(find.textContaining("print('b')"));
      await t.pumpAndSettle();
      expect(find.text(rtl ? 'نسخ' : 'Copy'), findsOneWidget);
      expect(find.text(rtl ? 'إضافة ملاحظة' : 'Add note'), findsNothing);
      await t.tap(find.text(rtl ? 'نسخ' : 'Copy'));
      await t.pump();
      await t.pump(const Duration(seconds: 5)); // let the copied toast timer expire
      expect(clip, contains("print('b')"));
      expect(t.takeException(), isNull);
    });
  }
}
