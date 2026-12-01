import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

final _png = Uint8List.fromList(
  base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  ),
);

class _Worker implements MermaidWorker {
  _Worker({this.hang = false});
  final bool hang;
  @override
  Future<MermaidOutput> render(
    String code, {
    required Map<String, String> themeVariables,
  }) async {
    if (hang) await Completer<void>().future;
    return MermaidOutput(png: _png, svg: '<svg/>');
  }

  @override
  Future<void> dispose() async {}
}

const doc = r'''
# عنوان Heading

Text with `code` and a [file](src/app.ts:12) and [site](https://example.com).

::zcode-file-citation{path="docs/report.pdf" purpose="output"}

![tiny](./x.png)

```mermaid
graph TD; A-->B
```

```dart
void main() {}
```

| a | b |
|---|---|
| 1 | 2 |

$$x^2$$
''';

Widget host(
  double scale,
  TextDirection dir, {
  MdContext? ctx,
  bool noAnim = false,
}) => MaterialApp(
  builder: (c, child) => MediaQuery(
    data: MediaQuery.of(
      c,
    ).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: noAnim),
    child: child!,
  ),
  home: Directionality(
    textDirection: dir,
    child: Scaffold(
      body: SingleChildScrollView(
        child: MarkdownView(
          text: doc,
          context:
              ctx ??
              MdContext(
                renderCitations: true,
                workspacePath: '/w',
                onOpenFile: (_) {},
                onOpenUrl: (_) {},
                images: MdImageResolver(readLocalImage: (p) async => _png),
                mermaid: MermaidService(workerFactory: () => _Worker()),
                labels: dir == TextDirection.rtl
                    ? const MdLabels.ar()
                    : const MdLabels(),
              ),
        ),
      ),
    ),
  ),
);

/// MermaidService keeps a 60s idle-dispose timer by design; let it fire.
Future<void> _drain(WidgetTester t) async {
  await t.pumpWidget(const SizedBox());
  await t.pump(const Duration(minutes: 2));
}

void main() {
  for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
    for (final scale in [1.0, 2.0]) {
      testWidgets(
        'a11y A1-A3 $dir x$scale (tap targets, labels, no overflow)',
        (t) async {
          final h = t.ensureSemantics();
          await t.pumpWidget(host(scale, dir));
          await t.pumpAndSettle(const Duration(milliseconds: 100));
          expect(find.byKey(const ValueKey('mermaid-image')), findsOneWidget);
          expect(find.byKey(const ValueKey('citation-card')), findsOneWidget);
          await expectLater(t, meetsGuideline(androidTapTargetGuideline));
          await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
          await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
          h.dispose();
          await _drain(t);
        },
      );
    }
  }

  testWidgets(
    'A1 semantics: every tappable has a label; Arabic labels used in RTL',
    (t) async {
      final h = t.ensureSemantics();
      await t.pumpWidget(host(1.0, TextDirection.rtl));
      await t.pumpAndSettle(const Duration(milliseconds: 100));
      expect(find.bySemanticsLabel(RegExp('فتح المخطط')), findsOneWidget);
      expect(find.bySemanticsLabel(RegExp('فتح الصورة')), findsOneWidget);
      expect(find.byTooltip('نسخ'), findsOneWidget);
      expect(find.bySemanticsLabel(RegExp('ملف: file:12')), findsOneWidget);
      h.dispose();
      await _drain(t);
    },
  );

  testWidgets(
    'A4 reduced motion: mermaid loading is static, settles immediately',
    (t) async {
      await t.pumpWidget(
        host(
          1.0,
          TextDirection.ltr,
          noAnim: true,
          ctx: MdContext(
            mermaid: MermaidService(workerFactory: () => _Worker(hang: true)),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byType(CircularProgressIndicator), findsNothing);
      expect(find.byIcon(Icons.hourglass_empty), findsOneWidget);
      // animated spinner when animations are on
      await t.pumpWidget(
        host(
          1.0,
          TextDirection.ltr,
          ctx: MdContext(
            mermaid: MermaidService(workerFactory: () => _Worker(hang: true)),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byType(CircularProgressIndicator), findsOneWidget);
      await _drain(t);
    },
  );

  testWidgets('A5 live region: image failure is announced', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(
      host(
        1.0,
        TextDirection.ltr,
        ctx: MdContext(
          images: MdImageResolver(
            readLocalImage: (p) async => throw StateError('nope'),
          ),
        ),
      ),
    );
    await t.pumpAndSettle(const Duration(milliseconds: 100));
    final node = t.getSemantics(find.byKey(const ValueKey('image-error')));
    expect(node.hasFlag(SemanticsFlag.isLiveRegion), isTrue);
    h.dispose();
    await _drain(t);
  });
}
