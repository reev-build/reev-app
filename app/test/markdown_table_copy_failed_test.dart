import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/package_strings.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_markdown/reev_markdown.dart';

/// A failed table copy used to be announced by the package's bare default
/// ("تعذر نسخ الجدول"), because app/lib/l10n/package_strings.dart said the
/// catalog's {error} sentence "is a plain string and nothing reads it, so it is
/// not wired". The catalog sentence carries the reason, so it is wired through
/// the package's builder hook now, and the Arabic reader gets it in Arabic.
void main() {
  const table = '| الأداة | الحالة |\n|---|---|\n| قراءة ملف | تم |\n';

  test('the Arabic labels build the catalog sentence, with the reason', () {
    final ar = mdLabelsOf(const Locale('ar'));
    expect(ar.tableCopyFailedOf, isNotNull);
    final msg = ar.tableCopyFailedOf!('clipboard unavailable');
    expect(msg, contains('فشل نسخ الجدول'));
    expect(msg, contains('clipboard unavailable'));
    expect(msg, isNot(contains('Failed to copy table')));
  });

  test('the English labels build the English sentence', () {
    final en = mdLabelsOf(const Locale('en'));
    final msg = en.tableCopyFailedOf!('clipboard unavailable');
    expect(msg, contains('Failed to copy table'));
    expect(msg, isNot(contains('فشل')));
  });

  testWidgets('a failed copy shows the Arabic sentence, not the English one',
      (t) async {
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          throw PlatformException(code: 'unavailable');
        }
        return null;
      },
    );
    addTearDown(() => t.binding.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null));

    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Directionality(
        textDirection: TextDirection.rtl,
        child: Scaffold(
          body: SingleChildScrollView(
            padding: const EdgeInsets.all(12),
            child: MarkdownView(
              text: table,
              context: MdContext(labels: mdLabelsOf(const Locale('ar'))),
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    expect(t.takeException(), isNull);

    await t.tap(find.byTooltip('نسخ Markdown'));
    await t.pumpAndSettle();

    expect(find.textContaining('فشل نسخ الجدول'), findsOneWidget);
    expect(find.textContaining('Failed to copy table'), findsNothing);
  });
}
