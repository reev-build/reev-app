import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

// A rendered diagram carries a visible control that opens the full-screen pan
// and zoom, where the reference puts its preview button: in the code block's
// header action row (packages/ui/src/components/ai-elements/code-block.tsx:212,
// defined at :438-448). Ours had the full-screen route already but only a tap
// on the diagram opened it, which nothing announced visually.

final _png = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
);

class _Worker implements MermaidWorker {
  @override
  Future<MermaidOutput> render(String code,
          {required Map<String, String> themeVariables}) async =>
      MermaidOutput(png: Uint8List.fromList(_png), svg: '<svg/>');
  @override
  Future<void> dispose() async {}
}

Widget _host(Widget child) => MaterialApp(
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(body: SingleChildScrollView(child: child)),
      ),
    );

void main() {
  testWidgets('a rendered diagram has a visible control that opens the preview',
      (t) async {
    final svc = MermaidService(workerFactory: () => _Worker());
    await t.pumpWidget(_host(MarkdownView(
      text: '```mermaid\ngraph TD\nA-->B\n```',
      context: MdContext(mermaid: svc),
    )));
    await t.pump(const Duration(milliseconds: 10));
    await t.pump();

    expect(find.byKey(const ValueKey('mermaid-image')), findsOneWidget);
    expect(find.byKey(const ValueKey('mermaid-header')), findsOneWidget);
    expect(find.byKey(const ValueKey('mermaid-preview')), findsOneWidget);

    await t.tap(find.byKey(const ValueKey('mermaid-preview')));
    await t.pumpAndSettle();
    expect(find.byType(InteractiveViewer), findsOneWidget);

    await svc.dispose();
  });

  testWidgets('tapping the diagram still opens it', (t) async {
    final svc = MermaidService(workerFactory: () => _Worker());
    await t.pumpWidget(_host(MarkdownView(
      text: '```mermaid\ngraph TD\nA-->B\n```',
      context: MdContext(mermaid: svc),
    )));
    await t.pump(const Duration(milliseconds: 10));
    await t.pump();

    await t.tap(find.byKey(const ValueKey('mermaid-image')));
    await t.pumpAndSettle();
    expect(find.byType(InteractiveViewer), findsOneWidget);

    await svc.dispose();
  });
}
