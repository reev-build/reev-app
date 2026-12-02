import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';

Future<ReevL10n> load(String code) => ReevL10n.delegate.load(Locale(code));

void main() {
  test('only en + ar are supported (no zh)', () {
    expect(ReevL10n.supportedLocales.map((l) => l.languageCode).toSet(), {'en', 'ar'});
  });

  group('Arabic plurals: all 6 CLDR categories', () {
    final cases = {0: 'zero', 1: 'one', 2: 'two', 3: 'few', 10: 'few', 11: 'many'};
    test('chatCodeComments ar', () async {
      final l = await load('ar');
      expect(l.chatCodeComments(0), '0 تعليق');
      expect(l.chatCodeComments(1), 'تعليق واحد');
      expect(l.chatCodeComments(2), 'تعليقان');
      expect(l.chatCodeComments(3), '3 تعليقات');
      expect(l.chatCodeComments(10), '10 تعليقات');
      expect(l.chatCodeComments(11), '11 تعليق');
      expect(l.chatCodeComments(100), '100 تعليق');
      expect(cases.length, greaterThan(5));
    });
    test('hand-written family (filesChanged) distinguishes all categories', () async {
      final l = await load('ar');
      final seen = {for (final n in [0, 1, 2, 3, 11, 100]) l.chatChangeSummaryFilesChanged(n)};
      expect(seen.length, 6);
    });
    test('every merged family prints 0,1,2,3,11,100 in en and ar without throwing', () async {
      final en = await load('en');
      final ar = await load('ar');
      final fns = <String Function(int)>[
        en.botsBoundGroupsCount, en.chatCodeComments, en.chatWebElements, en.chatToolCallExecuteGroupCommand,
        en.chatToolCallWorkflowListRunsCount, en.chatToolCallWorkflowGetRunHealthLeftover,
      ];
      final fnsAr = <String Function(int)>[
        ar.botsBoundGroupsCount, ar.chatCodeComments, ar.chatWebElements, ar.chatToolCallExecuteGroupCommand,
        ar.chatToolCallWorkflowListRunsCount, ar.chatToolCallWorkflowGetRunHealthLeftover,
      ];
      for (final f in [...fns, ...fnsAr]) {
        for (final n in [0, 1, 2, 3, 11, 100]) {
          expect(f(n), isNotEmpty);
        }
      }
    });
    test('english plural', () async {
      final l = await load('en');
      expect(l.chatCodeComments(1), '1 comment');
      expect(l.chatCodeComments(5), '5 comments');
      expect(l.chatToolCallExecuteGroupCommand(1), '1 command');
      expect(l.chatToolCallExecuteGroupCommand(2), '2 commands');
    });
  });

  group('bidi isolates', () {
    test('helper wraps and is idempotent', () {
      expect(isolate('/usr/bin/git'), '$fsi/usr/bin/git$pdi');
      expect(isolate(isolate('x')), isolate('x'));
      expect(isolate(''), '');
      expect(isolate(null), '');
      expect('gpt-5'.isolated.withoutIsolates, 'gpt-5');
      expect(isolateJoin(['a', 'b']), '${fsi}a$pdi, ${fsi}b$pdi');
    });
    test('Arabic String placeholders are auto-isolated by the pipeline', () async {
      final l = await load('ar');
      expect(l.notificationCommand('git status'), 'الأمر: ${fsi}git status$pdi');
      expect(l.notificationFile('/src/main.rs'), 'الملف: $fsi/src/main.rs$pdi');
      // pre-wrapping at the call site is harmless (nested isolates), the visible text is unchanged
      expect(stripIsolates(l.notificationCommand(isolate('git status'))), 'الأمر: git status');
    });
    test('English strings stay plain', () async {
      final l = await load('en');
      expect(l.notificationCommand('git status'), 'Command: git status');
    });
  });

  group('content', () {
    test('2 request-security keys (messages.ts) are present in en and ar', () async {
      final en = await load('en');
      final ar = await load('ar');
      expect(en.zcodeErrorProviderBusiness3007, contains('gateway security check'));
      expect(en.zcodeErrorModelSuspiciousEmpty, contains('no content'));
      expect(ar.zcodeErrorProviderBusiness3007, isNot(contains('gateway')));
      expect(ar.zcodeErrorModelSuspiciousEmpty.runes.any((r) => r >= 0x0600 && r <= 0x06FF), isTrue);
    });
    test('apostrophes survive ICU escaping', () async {
      final en = await load('en');
      expect(en.zcodeErrorProviderBusiness3002, "You're sending requests too quickly. Please try again later.");
    });
    test('Western digits policy', () {
      expect(formatCount(1234567), '1,234,567');
    });
    test('deferred (phase2) keys have a machine-drafted Arabic value', () async {
      final ar = await load('ar');
      expect(ar.remoteChooseLater.runes.any((r) => r >= 0x0600 && r <= 0x06FF), isTrue);
    });
  });
}
