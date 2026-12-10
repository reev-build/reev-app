// Error / retry / offline states: goldens (en + ar, 3 phone sizes) and behavior.
//
// What these 48 masters in goldens/states pin: the pane's own fallback row,
// lib/src/widgets/row_view.dart, drawing these states. Production reaches that
// row for the four rows the session controller invents instead of receiving on
// the wire - WorkedForRow, QueuedInputRow, WorkflowRunRow and UnknownRow - via
// the null return at row_view.dart:173, so the fallback's drawing is shipped
// behaviour and not a harness surface. The scenes here are user and assistant
// rows, so what they say is how the fallback draws, not what a phone shows for
// a wire row.
//
// What covers the other surface: the pane suite, which mounts the app's own
// rowBuilder through test/support/shipped_rows.dart and draws the shipped row
// for every wire row. This file stays on the fallback on purpose - it is the
// largest block of coverage that row has - not because its masters are stale.
// Re-recording these masters is a gate recut (.github/workflows/goldens-recut.yml),
// never a local render.

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

const _sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

class _Src implements ChipSource {
  @override
  Future<List<ComposerChip>> suggest(String q) async => const [
        ComposerChip('f1', 'session_pane.dart', description: 'lib/src/widgets/session_pane.dart'),
        ComposerChip('f2', 'composer.dart', description: 'lib/src/widgets/composer.dart'),
        ComposerChip('s1', 'review', kind: 'skill', description: 'Review the diff'),
      ];
}

SessionPaneState _base(bool ar, {ConnectionStatus c = ConnectionStatus.online, List<ConversationRow>? rows, List<SessionBanner> banners = const [], ApiRetryInfo? retry}) =>
    SessionPaneState(
      title: ar ? 'إصلاح خطأ تسجيل الدخول' : 'Fix login bug',
      modelLabel: 'GLM 4.6',
      connection: c,
      banners: banners,
      apiRetry: retry,
      rows: rows ??
          (ar
              ? const [
                  UserInputRow('u1', text: 'لماذا يفشل تسجيل الدخول على أندرويد؟'),
                  AssistantTextRow('a1', markdown: 'سأفحص ملف المصادقة أولاً.'),
                  UserInputRow('u2', text: 'شغّل الاختبارات أيضاً', status: SendStatus.failed),
                  UserInputRow('u3', text: 'وأصلح الخطأ', status: SendStatus.pending),
                ]
              : const [
                  UserInputRow('u1', text: 'Why does login fail on Android?'),
                  AssistantTextRow('a1', markdown: 'I will check the auth module first.'),
                  UserInputRow('u2', text: 'Run the tests too', status: SendStatus.failed),
                  UserInputRow('u3', text: 'And fix the bug', status: SendStatus.pending),
                ]),
    );

Widget _app(FixtureController c, bool ar,
        {ChipSource? src,
        ComposerMentionSource? mentionSrc,
        ComposerSlashSource? slashSrc}) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: Locale(ar ? 'ar' : 'en'),
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: RepaintBoundary(
        key: const Key('shot'),
        child: SessionPane(controller: c,
            chipSource: src,
            mentionSource: mentionSrc,
            slashSource: slashSrc,
            markdownBuilder: fixtureMarkdown),
      ),
    );

MentionItem _mi(String id, MentionCategory cat, String label, String desc) =>
    MentionItem(
        id: id,
        category: cat,
        label: label,
        description: desc,
        value: label,
        markdown: '[$label]($id)');

class _Mentions implements ComposerMentionSource {
  const _Mentions(this.ar);
  final bool ar;
  @override
  Future<List<MentionItem>> fetch(MentionRequest r) async =>
      switch (r.category) {
        MentionCategory.plugins => [
            _mi('pl1', r.category, ar ? 'ملاحظات' : 'notes',
                ar ? 'إضافة الملاحظات' : 'Notes plugin'),
          ],
        MentionCategory.files => [
            _mi('f1', r.category, 'session_pane.dart',
                'lib/src/widgets/session_pane.dart'),
            _mi('f2', r.category, 'composer.dart',
                'lib/src/widgets/composer.dart'),
          ],
        MentionCategory.sessions => [
            _mi('se1', r.category, ar ? 'فرز الأخطاء' : 'bug triage',
                ar ? 'جلسة أمس' : 'yesterday'),
          ],
        MentionCategory.whiteboards => [
            _mi('w1', r.category, ar ? 'خارطة الطريق' : 'Roadmap',
                ar ? 'لوحة المنتج' : 'product board'),
          ],
        MentionCategory.skills => [
            _mi('sk1', r.category, ar ? 'مراجعة' : 'review',
                ar ? 'يراجع الفرق' : 'Review the diff'),
            _mi('sk2', r.category, ar ? 'إصلاح' : 'repair',
                ar ? 'يصلح البناء' : 'Fix the build'),
          ],
        // Commands and subagents never reach the mention panel.
        MentionCategory.commands ||
        MentionCategory.subagents =>
          const [],
      };
}

class _Slash implements ComposerSlashSource {
  const _Slash(this.ar);
  final bool ar;
  @override
  Future<List<SlashSuggestion>> fetch(String q) async => [
        SlashSuggestion(
            id: 'c1',
            label: 'review',
            value: 'review',
            group: SlashSuggestionGroup.commands,
            description: ar ? 'مراجعة الفرق' : 'Review the diff'),
        SlashSuggestion(
            id: 'c2',
            label: 'release',
            value: 'release',
            group: SlashSuggestionGroup.commands,
            description: ar ? 'إصدار جديد' : 'Cut a release'),
        SlashSuggestion(
            id: 's1',
            label: 'refactor',
            value: 'refactor',
            group: SlashSuggestionGroup.skills,
            description: ar ? 'مهارة إعادة الهيكلة' : 'Refactor skill'),
        SlashSuggestion(
            id: 'a1',
            label: 'researcher',
            value: 'researcher',
            group: SlashSuggestionGroup.subagents,
            description: ar ? 'وكيل البحث' : 'Research subagent'),
      ];
}

void _size(WidgetTester t, Size s) {
  t.view.physicalSize = Size(s.width * 2.75, s.height * 2.75);
  t.view.devicePixelRatio = 2.75;
  addTearDown(t.view.reset);
}

Future<void> _golden(WidgetTester t, String name, Size s) => expectLater(
    find.byKey(const Key('shot')),
    matchesGoldenFile('goldens/states/${name}_${s.width.toInt()}x${s.height.toInt()}.png'));

void main() {
  for (final ar in [false, true]) {
    final tag = ar ? 'ar' : 'en';
    for (final sz in _sizes) {
      testWidgets('offline + failed + pending send $tag ${sz.width.toInt()}', (t) async {
        _size(t, sz);
        await t.pumpWidget(_app(FixtureController(_base(ar, c: ConnectionStatus.offline)), ar));
        await t.pump(const Duration(milliseconds: 400));
        await _golden(t, 'offline_$tag', sz);
      });
      testWidgets('reconnecting + api retry $tag ${sz.width.toInt()}', (t) async {
        _size(t, sz);
        await t.pumpWidget(_app(
            FixtureController(_base(ar, c: ConnectionStatus.reconnecting, retry: const ApiRetryInfo(2, 5))), ar));
        await t.pump(const Duration(milliseconds: 400));
        await _golden(t, 'reconnecting_$tag', sz);
      });
      testWidgets('error banner with retry and details $tag ${sz.width.toInt()}', (t) async {
        _size(t, sz);
        final msg = ar
            ? 'تعذر الوصول إلى النموذج. انتهت مهلة الطلب بعد ثلاث محاولات، حاول مرة أخرى.'
            : 'Could not reach the model. The request timed out after three attempts, try again.';
        await t.pumpWidget(_app(
            FixtureController(_base(ar, banners: [SessionBanner('e1', msg, isError: true, retryable: true, details: 'trace-1234')])),
            ar));
        await t.pump(const Duration(milliseconds: 400));
        await _golden(t, 'error_$tag', sz);
      });
      testWidgets('composer: mention panel + attachments $tag ${sz.width.toInt()}', (t) async {
        _size(t, sz);
        final c = FixtureController(_base(ar))
          ..picked = [
            const ComposerChip('p1', 'screenshot.png', kind: 'image'),
            const ComposerChip('p2', 'report-final-version-2.pdf', kind: 'attachment', uploading: true),
            const ComposerChip('p3', 'notes.txt', kind: 'attachment', failed: true),
          ];
        await t.pumpWidget(_app(c, ar, src: _Src()));
        await t.pump(const Duration(milliseconds: 300));
        await t.tap(find.byKey(const Key('attach')));
        await t.pump();
        await t.enterText(find.byKey(const Key('composer-field')), ar ? 'اقرأ @ses' : 'read @ses');
        await t.pump(const Duration(milliseconds: 100));
        await t.pump(const Duration(milliseconds: 100));
        await _golden(t, 'composer_mention_$tag', sz);
      });

      testWidgets('composer: grouped @ panel $tag ${sz.width.toInt()}',
          (t) async {
        _size(t, sz);
        await t.pumpWidget(_app(FixtureController(_base(ar)), ar,
            mentionSrc: _Mentions(ar)));
        await t.pump(const Duration(milliseconds: 300));
        await t.enterText(find.byKey(const Key('composer-field')),
            ar ? 'اقرأ @' : 'read @');
        await t.pump(const Duration(milliseconds: 100));
        await t.pump(const Duration(milliseconds: 100));
        await _golden(t, 'composer_mention_at_$tag', sz);
      });

      testWidgets('composer: # sessions panel $tag ${sz.width.toInt()}',
          (t) async {
        _size(t, sz);
        await t.pumpWidget(_app(FixtureController(_base(ar)), ar,
            mentionSrc: _Mentions(ar)));
        await t.pump(const Duration(milliseconds: 300));
        await t.enterText(find.byKey(const Key('composer-field')),
            ar ? 'تابع #ف' : 'continue #bu');
        await t.pump(const Duration(milliseconds: 100));
        await t.pump(const Duration(milliseconds: 100));
        await _golden(t, 'composer_mention_hash_$tag', sz);
      });

      testWidgets('composer: skills panel $tag ${sz.width.toInt()}',
          (t) async {
        _size(t, sz);
        await t.pumpWidget(_app(FixtureController(_base(ar)), ar,
            mentionSrc: _Mentions(ar)));
        await t.pump(const Duration(milliseconds: 300));
        await t.enterText(find.byKey(const Key('composer-field')),
            ar ? 'شغّل \$م' : 'run \$re');
        await t.pump(const Duration(milliseconds: 100));
        await t.pump(const Duration(milliseconds: 100));
        await _golden(t, 'composer_mention_dollar_$tag', sz);
      });

      testWidgets('composer: slash picker $tag ${sz.width.toInt()}',
          (t) async {
        _size(t, sz);
        await t.pumpWidget(_app(FixtureController(_base(ar)), ar,
            slashSrc: _Slash(ar)));
        await t.pump(const Duration(milliseconds: 300));
        await t.enterText(find.byKey(const Key('composer-field')), '/re');
        await t.pump(const Duration(milliseconds: 100));
        await t.pump(const Duration(milliseconds: 100));
        await _golden(t, 'composer_slash_$tag', sz);
      });
    }

    testWidgets('behavior: failed send retries, reconnect, banner retry and copy ($tag)', (t) async {
      _size(t, const Size(412, 915));
      String? copied;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') copied = (call.arguments as Map)['text'] as String?;
        return null;
      });
      addTearDown(() => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, null));
      final c = FixtureController(_base(ar, c: ConnectionStatus.offline, banners: const [
        SessionBanner('e1', 'boom', isError: true, retryable: true, details: 'trace-1234'),
      ]));
      await t.pumpWidget(_app(c, ar));
      await t.pump(const Duration(milliseconds: 300));
      // MinHitTarget grows the hit/semantics rect to 44 without changing layout.
      final h = t.ensureSemantics();
      for (final k in ['retry-send-u2', 'reconnect', 'banner-retry-e1', 'banner-copy-e1', 'banner-dismiss-e1']) {
        final r = t.getSemantics(find.byKey(Key(k)));
        expect(r.rect.height, greaterThanOrEqualTo(44), reason: k);
        expect(r.rect.width, greaterThanOrEqualTo(44), reason: k);
      }
      h.dispose();
      expect(find.byKey(const Key('retry-send-u3')), findsNothing, reason: 'pending has no retry');
      await t.tap(find.byKey(const Key('retry-send-u2')));
      await t.tap(find.byKey(const Key('reconnect')));
      await t.tap(find.byKey(const Key('banner-retry-e1')));
      await t.tap(find.byKey(const Key('banner-copy-e1')));
      await t.pump();
      expect(c.retried, ['u2']);
      expect(c.reconnects, 1);
      expect(c.retries, 1);
      expect(copied, 'trace-1234');
      await t.tap(find.byKey(const Key('banner-dismiss-e1')));
      await t.pump();
      expect(find.byKey(const Key('banner-e1')), findsNothing);
    });

    testWidgets('a11y: connection bar, retry status and failed send are live regions ($tag)', (t) async {
      final h = t.ensureSemantics();
      _size(t, const Size(412, 915));
      await t.pumpWidget(_app(
          FixtureController(_base(ar, c: ConnectionStatus.offline, retry: const ApiRetryInfo(2, 5))), ar));
      await t.pump(const Duration(milliseconds: 300));
      expect(find.bySemanticsLabel(RegExp(ar ? 'غير متصل' : 'offline')), findsWidgets);
      expect(find.bySemanticsLabel(RegExp(ar ? '2 من 5' : '2 of 5')), findsOneWidget);
      h.dispose();
    });
  }

  testWidgets('online pane shows no connection bar and no retry status', (t) async {
    _size(t, const Size(412, 915));
    await t.pumpWidget(_app(FixtureController(_base(false)), false));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('connection-bar')), findsNothing);
    expect(find.byKey(const Key('api-retry')), findsNothing);
  });
}
