import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/share_error.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// The share sheet used to put any hub fault through the generic error text,
/// which is why `safety_check_rejected` read as "try again" and a pending
/// safety check read as a failure. These are the codes the hub actually
/// raises; each one has to land on a sentence that tells the truth about what
/// the user can do next.
void main() {
  Future<ReevL10n> load(String code) => ReevL10n.delegate.load(Locale(code));

  test('every mapped code has a real sentence, in both shipped languages',
      () async {
    const codes = [
      'reev.error.3001',
      'reev.error.3002',
      'reev.error.3200',
      'reev.error.3201',
      'reev.error.3204',
      'reev.error.3205',
      'reev.error.3206',
      'reev.error.3208',
      'reev.error.3209',
      'reev.error.3210',
      'reev.error.3211',
      'reev.error.3212',
      'reev.error.3213',
      'reev.error.3217',
      'invalid_selection',
      'fault.service.unavailable',
    ];
    for (final code in const ['en', 'ar']) {
      final l = await load(code);
      for (final raw in codes) {
        final f = shareFailureFor(l, Exception(raw));
        expect(f.text, isNotNull, reason: '$raw ($code)');
        expect(f.text!.trim(), isNotEmpty, reason: '$raw ($code)');
        expect(f.stillWorking, isFalse, reason: '$raw ($code)');
        expect(f.canRetry, isTrue, reason: '$raw ($code)');
      }
    }
  });

  test('a safety rejection is a refusal, and offers no retry', () async {
    final l = await load('en');
    for (final raw in const ['reev.error.3216', 'safety_check_rejected']) {
      final f = shareFailureFor(l, Exception(raw));
      expect(f.text, l.conversationShareErrorSafetyCheckRejected, reason: raw);
      expect(f.canRetry, isFalse, reason: raw);
      expect(f.stillWorking, isFalse, reason: raw);
    }
  });

  test('a pending safety check is not shown as a failure', () async {
    final l = await load('en');
    for (final raw in const [
      'reev.error.3215',
      'PlatformException(reev.error.3215: safety_check_pending, null, null)',
    ]) {
      final f = shareFailureFor(l, Exception(raw));
      expect(f.stillWorking, isTrue, reason: raw);
      expect(f.text, isNull, reason: raw);
      expect(f.canRetry, isFalse, reason: raw);
    }
  });

  test('a disclosure requirement reads as an action, not a retry', () async {
    final l = await load('en');
    final f = shareFailureFor(l, Exception('reev.error.3206'));
    expect(f.text, l.conversationShareErrorDisclosureRequired);
    // The sheet leaves the tick and the button to the user: the acknowledgment
    // is the fix, so the button must not be permanently inert.
    expect(f.canRetry, isTrue);
  });

  test('codes with no honest sentence keep the generic line', () async {
    final l = await load('en');
    for (final raw in const [
      'boom',
      'reev.error.3203', // unsupported_schema_version
      'reev.error.3207', // unsafe_structure
      'fault.service.share',
      'fault.service.notSupported',
      'fault.bridge.badResult',
      'fault.connection.closed',
      'PlatformException(ChannelError, no implementation found, null, null)',
    ]) {
      final f = shareFailureFor(l, Exception(raw));
      expect(f.text, isNull, reason: raw);
      expect(f.canRetry, isTrue, reason: raw);
      expect(f.stillWorking, isFalse, reason: raw);
    }
  });

  test('a session-level sign-in fault keeps its own sentence', () async {
    final l = await load('en');
    final f = shareFailureFor(l, Exception('reev.error.NOT_SIGNED_IN: no session'));
    expect(f.text, l.hubErrorNotSignedIn);
    expect(f.canRetry, isTrue);
  });

  test('no error means no failure text', () async {
    final l = await load('en');
    for (final raw in <Object?>[null, '', '   ']) {
      final f = shareFailureFor(l, raw);
      expect(f.text, isNull);
      expect(f.stillWorking, isFalse);
      expect(f.canRetry, isTrue);
    }
  });
}
