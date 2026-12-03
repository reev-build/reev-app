import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/markdown_context.dart';
import 'package:reev_app/shell/mermaid_wiring.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_markdown/reev_markdown.dart';

// 1x1 transparent PNG
final _png = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
);

class _FakeWorker implements MermaidWorker {
  int calls = 0;
  final seen = <String>[];
  @override
  Future<MermaidOutput> render(
    String code, {
    required Map<String, String> themeVariables,
  }) async {
    calls++;
    seen.add(code);
    return MermaidOutput(png: Uint8List.fromList(_png), svg: '<svg/>');
  }

  @override
  Future<void> dispose() async {}
}

void main() {
  testWidgets(
    'wiring path: MarkdownView mermaid fence reaches the app worker factory',
    (t) async {
      final fake = _FakeWorker();
      final container = ProviderContainer(
        overrides: [
          mermaidWorkerFactoryProvider.overrideWithValue(() => fake),
        ],
      );
      addTearDown(container.dispose);

      // The real provider chain builds the service from the (faked) factory.
      final svc = container.read(mermaidServiceProvider);
      expect(svc, isA<MermaidService>());

      await t.pumpWidget(
        UncontrolledProviderScope(
          container: container,
          child: MaterialApp(
            theme: ReevTheme.zaiDark(),
            home: Scaffold(
              body: MarkdownView(
                text: '```mermaid\ngraph TD\nA-->B\n```',
                streaming: false,
                context: markdownContextFor('en', null, mermaid: svc),
              ),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();

      // The fence went through ctx.mermaid -> MermaidBlock -> service.render
      // -> workerFactory, i.e. the path the app wires in production.
      expect(fake.calls, 1);
      expect(fake.seen.single, contains('A-->B'));
      expect(svc.renders, 1);
      expect(find.byType(Image), findsWidgets);
      expect(t.takeException(), isNull);
    },
  );

  test('markdownContextFor carries the service and stays cached', () {
    final fake = _FakeWorker();
    final svc = MermaidService(workerFactory: () => fake);
    addTearDown(svc.dispose);
    final ctx = markdownContextFor('en', null, mermaid: svc);
    expect(ctx.mermaid, same(svc));
    expect(
      identical(ctx, markdownContextFor('en', null, mermaid: svc)),
      isTrue,
    );
    // A context without the service is a different entry (plain code block).
    expect(
      identical(markdownContextFor('en', null), markdownContextFor('en', null)),
      isTrue,
    );
  });
}
