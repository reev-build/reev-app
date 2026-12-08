import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_markdown/reev_markdown.dart';

// The copy button acknowledges the copy: the glyph becomes a check for two
// seconds and then goes back (code-block.tsx:484 timeout = 2000, :520
// `const Icon = isCopied ? CheckIcon : CopyIcon`). The label does not change -
// the reference keeps it while the check shows (:525) - so these tests are
// about the glyph only.

Widget _host(String text) => MaterialApp(
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
          body: SingleChildScrollView(
            child: SelectionArea(child: MarkdownView(text: text)),
          ),
        ),
      ),
    );

const _fence = '```dart\nvoid main() {}\n```';

void main() {
  testWidgets('the copy button shows a check for two seconds, then a copy',
      (t) async {
    await t.pumpWidget(_host(_fence));
    await t.pumpAndSettle();

    expect(find.byIcon(Icons.copy), findsOneWidget);
    expect(find.byIcon(Icons.check), findsNothing);

    await t.tap(find.byKey(const ValueKey('code-copy')));
    await t.pump();

    expect(find.byIcon(Icons.check), findsOneWidget);
    expect(find.byIcon(Icons.copy), findsNothing);

    // Still the check just before the two seconds are up.
    await t.pump(const Duration(milliseconds: 1900));
    expect(find.byIcon(Icons.check), findsOneWidget);

    await t.pump(const Duration(milliseconds: 200));
    await t.pump();
    expect(find.byIcon(Icons.copy), findsOneWidget);
    expect(find.byIcon(Icons.check), findsNothing);
  });

  testWidgets('a second tap while the check shows copies nothing again',
      (t) async {
    final calls = <MethodCall>[];
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') calls.add(call);
        return null;
      },
    );
    addTearDown(() => t.binding.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null));

    await t.pumpWidget(_host(_fence));
    await t.pumpAndSettle();

    await t.tap(find.byKey(const ValueKey('code-copy')));
    await t.pump();
    await t.tap(find.byKey(const ValueKey('code-copy')));
    await t.pump();

    expect(calls, hasLength(1));
    expect(find.byIcon(Icons.check), findsOneWidget);

    // And once the check clears, the button copies again.
    await t.pump(const Duration(seconds: 2));
    await t.pump();
    await t.tap(find.byKey(const ValueKey('code-copy')));
    await t.pump();
    expect(calls, hasLength(2));
  });
}
