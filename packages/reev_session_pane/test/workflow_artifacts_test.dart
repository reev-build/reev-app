import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/workflow_artifacts.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/artifacts.dart';

Widget wrap(Widget child,
    {Size size = const Size(390, 300), Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: MediaQuery(
      data: MediaQueryData(size: size),
      child: Scaffold(
        body: SizedBox(width: size.width, child: child),
      ),
    ),
  );
}

WorkflowCompletionArtifact artifact(
  String id, {
  WorkflowArtifactKind kind = WorkflowArtifactKind.file,
  String? title,
  int? version,
  int? bytes,
  String? sourcePath,
  int? itemCount,
  bool primary = false,
}) =>
    WorkflowCompletionArtifact(
      id: id,
      kind: kind,
      title: title,
      version: version,
      bytes: bytes,
      sourcePath: sourcePath,
      itemCount: itemCount,
      primary: primary,
    );

void main() {
  group('logic', () {
    test('kind set is closed; unknown kinds parse to null', () {
      expect(parseWorkflowArtifactKind('file'), WorkflowArtifactKind.file);
      expect(parseWorkflowArtifactKind('markdown'),
          WorkflowArtifactKind.markdown);
      expect(parseWorkflowArtifactKind('board'), WorkflowArtifactKind.board);
      expect(parseWorkflowArtifactKind('video'), isNull);
      expect(parseWorkflowArtifactKind('FILE'), isNull);
    });

    test('display title: trimmed title wins, id is the fallback', () {
      expect(artifactDisplayTitle(id: 'a1', title: '  Report '), 'Report');
      expect(artifactDisplayTitle(id: 'a1', title: '   '), 'a1');
      expect(artifactDisplayTitle(id: 'a1'), 'a1');
    });

    test('chip title truncates at 24 chars with an ellipsis', () {
      expect(truncateArtifactChipTitle('short'), 'short');
      final long = 'x' * 30;
      final t = truncateArtifactChipTitle(long);
      expect(t.length, 25);
      expect(t.endsWith('…'), isTrue);
    });

    test('bytes: B / one-decimal KB / two-decimal MB', () {
      expect(formatArtifactBytes(872), '872 B');
      expect(formatArtifactBytes(4096), '4.0 KB');
      expect(formatArtifactBytes(1258291), '1.20 MB');
    });

    test('file badge: sourcePath extension, then known contentType', () {
      expect(artifactFileBadge(sourcePath: 'out/report.pdf'), 'PDF');
      expect(artifactFileBadge(contentType: 'text/csv; charset=utf-8'), 'CSV');
      expect(artifactFileBadge(contentType: 'application/json'), 'JSON');
      expect(artifactFileBadge(contentType: 'application/x-markdown'), 'MD');
      expect(artifactFileBadge(), isNull);
    });

    test('detail text: file badge+size, markdown size only, preset items', () {
      expect(
        artifactDetailText(
            artifact('a', bytes: 4096, sourcePath: 'r.pdf'),
            itemsCount: (n) => '$n items'),
        'PDF · 4.0 KB',
      );
      expect(
        artifactDetailText(
            artifact('a', kind: WorkflowArtifactKind.markdown, bytes: 2048),
            itemsCount: (n) => '$n items'),
        '2.0 KB',
      );
      expect(
        artifactDetailText(
            artifact('a', kind: WorkflowArtifactKind.table, itemCount: 12),
            itemsCount: (n) => '$n items'),
        '12 items',
      );
      // Preset boards without a count and files without bytes say nothing.
      expect(
          artifactDetailText(artifact('a', kind: WorkflowArtifactKind.board),
              itemsCount: (n) => '$n items'),
          isNull);
      expect(artifactDetailText(artifact('a'), itemsCount: (n) => '$n items'),
          isNull);
    });

    test('primary: the flagged one; a lone item; never inferred from two', () {
      final a = artifact('a');
      final b = artifact('b', primary: true);
      expect(resolvePrimaryArtifact([a, b])?.id, 'b');
      expect(resolvePrimaryArtifact([a])?.id, 'a');
      expect(resolvePrimaryArtifact([a, artifact('c')]), isNull);
      expect(orderArtifactsPrimaryFirst([a, b]).map((x) => x.id), ['b', 'a']);
    });

    test('completion layout: caps, fold count, truncated door', () {
      final list =
          [for (var i = 0; i < 9; i++) artifact('a$i', primary: i == 0)];
      final l = completionArtifactLayout(list, truncated: false);
      expect(l.primary?.id, 'a0');
      expect(l.lines.length, 5); // 6 max, one row yields to the door
      expect(l.folded, 3);
      expect(l.more, isTrue);
      expect(completionArtifactCellCount(l), 1 + 5 + 1);
      expect(completionPreviewIds(l), {'a0'});

      final few = completionArtifactLayout(
          [artifact('x'), artifact('y')], truncated: false);
      expect(few.primary, isNull); // two unflagged: no delivery
      expect(few.lines.length, 2);
      expect(few.more, isFalse);

      final cut = completionArtifactLayout([artifact('x')], truncated: true);
      expect(cut.more, isTrue); // door even though nothing folded
      expect(cut.folded, 0);

      expect(completionArtifactLayout(const [], truncated: false).lines,
          isEmpty);
    });
  });

  group('strip', () {
    testWidgets('three visible + fold; empty renders nothing', (t) async {
      final arts = [
        artifact('a', title: 'Report'),
        artifact('b', title: 'Chart', kind: WorkflowArtifactKind.chart),
        artifact('c', title: 'Table', kind: WorkflowArtifactKind.table),
        artifact('d', title: 'Board', kind: WorkflowArtifactKind.board),
        artifact('e', title: 'Extra'),
      ];
      await t.pumpWidget(wrap(WorkflowArtifactStrip(artifacts: arts)));
      await t.pump();
      expect(find.text('Report'), findsOneWidget);
      expect(find.text('Board'), findsNothing); // folded
      expect(find.text('+2'), findsOneWidget);

      await t.pumpWidget(wrap(const WorkflowArtifactStrip(artifacts: [])));
      await t.pump();
      expect(find.byKey(const Key('workflow-artifact-strip')), findsNothing);
    });

    testWidgets('truncated fold writes an ellipsis', (t) async {
      await t.pumpWidget(wrap(WorkflowArtifactStrip(
          artifacts: [artifact('a')], truncated: true)));
      await t.pump();
      expect(find.text('+…'), findsOneWidget);
    });

    testWidgets('pill tap opens; disabled pill has no tap; version from v2',
        (t) async {
      final opened = <String>[];
      await t.pumpWidget(wrap(Row(children: [
        WorkflowArtifactPill(
            artifact: artifact('a', title: 'One', version: 3),
            onOpen: opened.add),
        WorkflowArtifactPill(artifact: artifact('b', title: 'Two')),
      ])));
      await t.pump();
      expect(find.text('v3'), findsOneWidget); // version badge
      expect(find.text('v1'), findsNothing); // v1 is noise
      await t.tap(find.text('One'));
      expect(opened, ['a']);
      await t.tap(find.text('Two'));
      expect(opened, ['a']); // no callback: quiet
    });
  });

  group('tile / row / index / completion', () {
    testWidgets('tile: sheet glyph fallback, badge detail, open tap',
        (t) async {
      final opened = <String>[];
      await t.pumpWidget(wrap(SizedBox(
        width: 220,
        child: WorkflowArtifactTile(
          artifact: artifact('a',
              title: 'Report', bytes: 4096, sourcePath: 'out/report.pdf'),
          onOpen: opened.add,
        ),
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-artifact-sheet')), findsOneWidget);
      expect(find.byKey(const Key('workflow-run-artifact-badge')),
          findsOneWidget);
      expect(find.text('PDF'), findsOneWidget);
      expect(find.text('4.0 KB'), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-artifact-tile-frame')));
      expect(opened, ['a']); // whole tile is the button
    });

    testWidgets('delivery row: title, description, kind · size detail',
        (t) async {
      await t.pumpWidget(wrap(WorkflowArtifactRow(
        artifact: WorkflowCompletionArtifact(
          id: 'a',
          kind: WorkflowArtifactKind.markdown,
          title: 'Notes',
          bytes: 2048,
          description: 'The sprint notes, cleaned up.',
          primary: true,
        ),
      )));
      await t.pump();
      expect(find.text('Notes'), findsOneWidget);
      expect(find.text('The sprint notes, cleaned up.'), findsOneWidget);
      expect(find.text('Document'), findsOneWidget);
      expect(find.text('2.0 KB'), findsOneWidget);
      expect(find.byKey(const Key('workflow-artifact-row-frame')),
          findsOneWidget);
    });

    testWidgets('index: lines + door; door opens the run', (t) async {
      var openedRun = 0;
      await t.pumpWidget(wrap(SizedBox(
        width: 500, // two columns at >= 460
        child: WorkflowArtifactIndex(
          artifacts: [artifact('a', title: 'One'), artifact('b', title: 'Two')],
          more: true,
          folded: 4,
          onOpenRun: () => openedRun++,
        ),
      )));
      await t.pump();
      expect(find.text('One'), findsOneWidget);
      expect(find.text('Two'), findsOneWidget);
      expect(find.text('4 more'), findsOneWidget);
      await t.tap(find.text('4 more'));
      expect(openedRun, 1);
    });

    testWidgets('completion: primary row + ruled index + door', (t) async {
      final arts = [
        artifact('p', title: 'Deck', primary: true, kind: WorkflowArtifactKind.file),
        artifact('x', title: 'X'),
        artifact('y', title: 'Y'),
      ];
      final layout = completionArtifactLayout(arts, truncated: false);
      await t.pumpWidget(wrap(SizedBox(
        width: 500,
        child: WorkflowCompletionArtifacts(
            layout: layout, artifactsTruncated: false),
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-completion-row')), findsOneWidget);
      expect(find.byKey(const Key('workflow-completion-index')),
          findsOneWidget);
      expect(find.text('Deck'), findsOneWidget);
      expect(find.text('X'), findsOneWidget);
      // No fold: no door.
      expect(find.byKey(const Key('workflow-artifact-more-line')),
          findsNothing);
    });

    testWidgets('completion: empty layout renders nothing', (t) async {
      await t.pumpWidget(wrap(const WorkflowCompletionArtifacts(
        layout: CompletionArtifactLayout(lines: [], folded: 0, more: false),
        artifactsTruncated: false,
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-completion-row')), findsNothing);
      expect(find.byKey(const Key('workflow-completion-index')), findsNothing);
    });

    testWidgets('Arabic: kind word + items plural render', (t) async {
      await t.pumpWidget(wrap(
          Column(children: [
            WorkflowArtifactRow(
              artifact: artifact('a',
                  title: 'نتائج',
                  kind: WorkflowArtifactKind.table,
                  itemCount: 4),
            ),
          ]),
          locale: const Locale('ar')));
      await t.pump();
      await t.pump();
      expect(find.text('جدول'), findsOneWidget);
      expect(find.text('4 عناصر'), findsOneWidget); // CLDR ar: 4 is few
      expect(t.takeException(), isNull);
    });
  });
}
