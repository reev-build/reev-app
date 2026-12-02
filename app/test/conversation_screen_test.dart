import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/conversation_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

class _Transport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
  int subs = 0;
  final unsubbed = <String>[];
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subs++;
    this.onFrame = onFrame;
    return SubscribeAck('sub$subs');
  }

  @override
  Future<void> unsubscribe(String id) async => unsubbed.add(id);
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];
}

class _Port implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async => const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}

List<Row> _rows(int n) => [
      for (var i = 1; i <= n; i++)
        i.isOdd
            ? {'rowId': i, 'kind': 'userInput', 'origin': 'realUser', 'text': 'question $i', 'turnId': 't$i'}
            : {'rowId': i, 'kind': 'assistantText', 'text': 'answer $i', 'turnId': 't${i - 1}'},
    ];

ConversationFrame _snap(List<Row> rows, {int seq = 1}) => ConversationFrame.snapshot(
    ConversationSnapshot(
        seq: seq,
        rows: RowsWindow(
            window: rows, totalCount: rows.length, firstRowId: rows.isEmpty ? null : rowId(rows.first))),
    toSeq: seq);

void main() {
  setUpAll(loadReevTestFonts);

  Future<(_Transport, ProviderContainer)> mount(WidgetTester t,
      {String lang = 'en', double w = 390, double h = 844, bool composer = true}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = _Transport();
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      if (composer)
        activeComposerBaseProvider.overrideWith((_) =>
            (workspace: const WorkspaceKey('/w'), scope: const ComposerScope('ns', 'host', 'p'))),
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: Locale(lang),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        builder: (ctx, child) => MediaQuery(
            data: MediaQuery.of(ctx).copyWith(disableAnimations: true), child: child!),
        home: const Scaffold(body: ConversationScreen(sessionId: 's1')),
      ),
    ));
    await t.pump();
    await t.pump();
    return (tr, c);
  }

  testWidgets('subscribes and renders snapshot rows', (t) async {
    final (tr, _) = await mount(t);
    expect(tr.subs, 1);
    tr.onFrame!('sub1', _snap(_rows(4)));
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.textContaining('question 1'), findsOneWidget);
    expect(find.textContaining('answer 2'), findsWidgets);
    expect(t.takeException(), isNull);
  });

  testWidgets('appended delta shows the new row', (t) async {
    final (tr, _) = await mount(t);
    tr.onFrame!('sub1', _snap(_rows(2)));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.textContaining('question 3'), findsNothing);
    tr.onFrame!(
        'sub1',
        ConversationFrame.deltas([
          {
            'op': 'row.appended',
            'row': {'rowId': 3, 'kind': 'userInput', 'origin': 'realUser', 'text': 'question 3', 'turnId': 't3'}
          }
        ], fromSeq: 1, toSeq: 2, delivery: 'online'));
    await t.pump(const Duration(milliseconds: 200));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.textContaining('question 3'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('mounts only the newest 150 rows of a 400-row window', (t) async {
    final (tr, _) = await mount(t);
    tr.onFrame!('sub1', _snap(_rows(400)));
    await t.pump(const Duration(milliseconds: 200));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.textContaining('question 1'), findsNothing);
    expect(find.textContaining('answer 400'), findsWidgets);
    expect(tester(t), isNull);
    expect(ConversationScreen.windowSize, 150);
  });

  testWidgets('composer is pinned only when a composer base is set', (t) async {
    await mount(t, composer: false);
    expect(find.byType(ReevComposerView), findsNothing);
  });

  testWidgets('composer shown with follow-up hint when base set', (t) async {
    await mount(t);
    expect(find.byType(ReevComposerView), findsOneWidget);
  });

  for (final (w, h) in [(390.0, 844.0), (412.0, 915.0), (430.0, 932.0)]) {
    testWidgets('Arabic RTL, no overflow ${w}x$h', (t) async {
      final (tr, _) = await mount(t, lang: 'ar', w: w, h: h);
      tr.onFrame!('sub1', _snap(_rows(6)));
      await t.pump();
      expect(find.byType(ReevComposerView), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }
}

Object? tester(WidgetTester t) => t.takeException();
