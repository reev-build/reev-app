import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

void main() {
  testWidgets('streaming: closed blocks keep the same widget (no rebuild)', (
    t,
  ) async {
    final text = ValueNotifier('# T\n\npara one\n\npara two\n\ntail');
    var builds = 0;
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SingleChildScrollView(
            child: ValueListenableBuilder<String>(
              valueListenable: text,
              builder: (c, v, _) {
                builds++;
                return MarkdownView(text: v, streaming: true);
              },
            ),
          ),
        ),
      ),
    );
    final state = t.state(find.byType(MarkdownView)) as dynamic;
    final before = state.builtWidgets as int;
    for (var i = 0; i < 5; i++) {
      text.value += 'x';
      await t.pump();
    }
    // only the open tail is rebuilt per chunk
    expect((state.builtWidgets as int) - before, 5);
    expect(builds, 6);
  });

  testWidgets('MarkdownSliver builds lazily', (t) async {
    final doc = List.generate(300, (i) => 'paragraph $i').join('\n\n');
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: CustomScrollView(slivers: [MarkdownSliver(text: doc)]),
        ),
      ),
    );
    expect(find.text('paragraph 0'), findsOneWidget);
    expect(find.text('paragraph 299'), findsNothing);
    await t.drag(find.byType(CustomScrollView), const Offset(0, -100000));
    await t.pump();
    expect(find.text('paragraph 299'), findsOneWidget);
  });

  testWidgets(
    'ordered-list marker never touches text at 2.0x, both directions',
    (t) async {
      for (final d in TextDirection.values) {
        await t.pumpWidget(
          MaterialApp(
            builder: (c, child) => MediaQuery(
              data: MediaQuery.of(
                c,
              ).copyWith(textScaler: const TextScaler.linear(2.0)),
              child: Directionality(textDirection: d, child: child!),
            ),
            home: const Scaffold(
              body: MarkdownView(text: '1. الخطوة\n10. الخطوة'),
            ),
          ),
        );
        final m = t.getRect(find.text('1.'));
        final x = t.getRect(find.textContaining('الخطوة').first);
        // the list direction follows its first strong char (Arabic => RTL)
        final gap = [
          x.left - m.right,
          m.left - x.right,
        ].reduce((a, b) => a > b ? a : b);
        expect(gap, greaterThanOrEqualTo(4), reason: '$d');
      }
    },
  );

  test('protectPaths', () {
    expect(
      protectPaths('see src/app/main.dart now', rtl: false),
      'see src/app/main.dart now',
    );
    expect(
      protectPaths('see src/app/main.dart now', rtl: true),
      contains('\u2060/\u2060'),
    );
    expect(
      protectPaths('see src/app/main.dart', rtl: true),
      startsWith('see \u2066'),
    );
    expect(protectPaths('https://a.b/c/d', rtl: false), 'https://a.b/c/d');
    expect(
      protectPaths('1/2 and and/or', rtl: false).contains('1\u2060'),
      isFalse,
    );
    expect(protectPaths('no slash', rtl: true), 'no slash');
  });
}
