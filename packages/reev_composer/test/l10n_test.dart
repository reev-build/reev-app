import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_l10n/reev_l10n.dart';

void main() {
  test('labels come from the catalog (en)', () async {
    final l = await ReevL10n.delegate.load(const Locale('en'));
    final c = composerLabelsFrom(l, hint: ComposerHintKind.newTask, mobile: false);
    expect(c.send, 'Send');
    expect(c.stop, 'Stop');
    expect(c.heldTitle, 'Send message?');
    expect(c.heldClear, 'Clear queue');
    expect(c.heldKeep, 'Send message');
    expect(c.remove('a.md'), contains('a.md'));
    expect(c.failed('a.md'), 'a.md, failed');
    expect(c.hint, startsWith('Ask Reev anything'));
    expect(composerLabelsFrom(l).hint, 'Ask for follow-up changes');
  });

  // Row 15: the count sentence must be a real plural, not an English sentence
  // with a number in it. Arabic needs its dual (2) and its many form (11); a
  // two-form plural cannot produce both, which is what this pins.
  test('the held-queue count sentence is a real plural in English and Arabic', () async {
    final en = await ReevL10n.delegate.load(const Locale('en'));
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final ce = composerLabelsFrom(en);
    final ca = composerLabelsFrom(ar);

    expect(ce.heldDescription(1), contains('1 previously queued message?'));
    expect(ce.heldDescription(3), contains('3 previously queued messages?'));

    final one = ca.heldDescription(1);
    final two = ca.heldDescription(2);
    final three = ca.heldDescription(3);
    final eleven = ca.heldDescription(11);
    for (final s in [one, two, three, eleven]) {
      expect(RegExp(r'[\u0600-\u06FF]').hasMatch(s), isTrue, reason: s);
    }
    // The dual names two messages instead of counting them.
    expect(two, isNot(contains('2')));
    expect(three, contains('3'));
    expect(eleven, contains('11'));
    // few (3) and many (11) must differ; one two-form plural would make them equal.
    expect(three, isNot(eleven));
    expect(one, isNot(two));
    expect(one, isNot(three));
  });

  test('labels exist in Arabic and are not the English fallback', () async {
    final l = await ReevL10n.delegate.load(const Locale('ar'));
    final c = composerLabelsFrom(l);
    expect(c.sendFailed, 'تعذّر الإرسال. تمت استعادة نصك.');
    expect(c.blocked, isNotEmpty);
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(c.heldTitle), isTrue);
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(c.remove('x')), isTrue);
  });

  // The mic labels and the failure line are catalog keys that already carry
  // Arabic. They were simply never passed, so the widget's English stand-ins
  // (view.dart:119-121 'Dictate' / 'Voice input failed.') shipped instead.
  test('mic and voice-failure labels come from the catalog, not the stand-ins',
      () async {
    final en = await ReevL10n.delegate.load(const Locale('en'));
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final ce = composerLabelsFrom(en);
    final ca = composerLabelsFrom(ar);

    expect(ce.mic, en.composerMic);
    expect(ce.micStop, en.composerMicStop);
    expect(ce.speechFailed, en.composerSpeechFailed);

    final arabic = RegExp(r'[\u0600-\u06FF]');
    expect(arabic.hasMatch(ca.mic), isTrue, reason: 'mic tooltip: ${ca.mic}');
    expect(arabic.hasMatch(ca.micStop), isTrue, reason: 'stop: ${ca.micStop}');
    expect(arabic.hasMatch(ca.speechFailed), isTrue,
        reason: 'failure line: ${ca.speechFailed}');
    expect(ca.mic, isNot('Dictate'));
    expect(ca.speechFailed, isNot('Voice input failed.'));
  });

  test('the queue placeholder is set for both composer kinds', () async {
    final l = await ReevL10n.delegate.load(const Locale('en'));
    for (final kind in ComposerHintKind.values) {
      final c = composerLabelsFrom(l, hint: kind);
      expect(c.queueHint, l.chatPlaceholderFollowUpQueue,
          reason: 'a running turn wins over the composer kind ($kind)');
      expect(c.hint, isNot(c.queueHint),
          reason: 'the idle placeholder stays the idle one');
    }
  });

  // The ring popup draws the reference's seven sources. Five of them reuse the
  // reference's own catalog ids; the two the engine publishes and the reference
  // never had (memory instructions, summary) are new ids. A source name is the
  // one thing in that popup a user reads as a label, so it must not fall back to
  // English in an Arabic app.
  test('the context sources are named in the catalog in both languages', () async {
    final en = await ReevL10n.delegate.load(const Locale('en'));
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final ce = composerLabelsFrom(en);
    final ca = composerLabelsFrom(ar);
    const keys = [
      'system',
      'tools',
      'memoryInstructions',
      'summary',
      'messages',
      'meta_user_context',
      'tool_prompt',
    ];

    expect(ce.contextSourceLabel('system'), 'System prompt');
    expect(ce.contextSourceLabel('tools'), 'System tools');
    expect(ce.contextSourceLabel('memoryInstructions'), 'Memory and instructions');
    expect(ce.contextSourceLabel('summary'), 'Summary');
    expect(ce.contextSourceLabel('messages'), 'Messages');
    expect(ce.contextSourceLabel('meta_user_context'), 'Meta context');
    expect(ce.contextSourceLabel('tool_prompt'), 'Tool prompt');

    final arabic = RegExp(r'[\u0600-\u06FF]');
    for (final key in keys) {
      final label = ca.contextSourceLabel(key);
      expect(arabic.hasMatch(label), isTrue, reason: '$key read "$label"');
      expect(label, isNot(ce.contextSourceLabel(key)),
          reason: '$key is still the English name in Arabic');
    }
    // An id the catalog has not named is still words, not the id.
    expect(ca.contextSourceLabel('brandNew_source'), 'Brand new source');

    for (final s in [
      ca.contextBreakdownUnavailable,
      ca.contextBreakdownFailed,
      ca.contextBreakdownEstimate,
      ca.contextProviderCaption,
      ca.contextNoProviderCount,
    ]) {
      expect(arabic.hasMatch(s), isTrue, reason: s);
    }
    expect(ca.contextBreakdownUnavailable, isNot(ce.contextBreakdownUnavailable));
    expect(ca.contextProviderCaption, isNot(ce.contextProviderCaption));
    expect(ca.contextNoProviderCount, isNot(ce.contextNoProviderCount));
  });
}
