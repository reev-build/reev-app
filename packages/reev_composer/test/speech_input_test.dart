import 'dart:async';
import 'dart:ui' show Locale;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';

/// ChannelSpeechInputGateway contract against a mocked `reev/speech` channel:
/// argument shapes, availability mapping, and the partial/final/error
/// callbacks the Android side sends back.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  const channel = MethodChannel('reev/speech');
  final log = <MethodCall>[];
  Object? availableReply;
  Object? listenReply;

  /// Simulates a call coming from the native side.
  Future<void> nativeCall(String method, Object? args) =>
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(MethodCall(method, args)),
        (_) {},
      );

  setUp(() {
    log.clear();
    availableReply = null;
    listenReply = null;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
      log.add(call);
      return switch (call.method) {
        'available' => availableReply,
        'listen' => listenReply,
        _ => null,
      };
    });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });

  test('available maps the reply and remembers it', () async {
    availableReply = {'available': true, 'onDevice': false};
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);

    final a = await gw.available();
    expect(a.available, isTrue);
    expect(a.onDevice, isFalse);
    expect(log.single.method, 'available');

    // The composer mounts once per screen; a known answer is reused so the
    // mic does not appear a frame late and reflow the toolbar each time.
    await gw.available();
    expect(log, hasLength(1));
    await gw.available(refresh: true);
    expect(log, hasLength(2));
  });

  test('available is false when no bridge is registered', () async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    expect((await gw.available()).available, isFalse);
  });

  test('listen sends languageTag and onDeviceOnly', () async {
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    await gw.listen(languageTag: 'ar-EG', onDeviceOnly: true);
    expect(log.single.method, 'listen');
    expect(log.single.arguments, {'languageTag': 'ar-EG', 'onDeviceOnly': true});
  });

  test('a listen cancelled before the engine was ready completes as a success',
      () async {
    // v3: a cancel that lands during the permission prompt or before
    // onReadyForSpeech comes back as a result map, not an exception. The
    // composer must not report that as a failure.
    listenReply = {'onDevice': false, 'cancelled': true};
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    await expectLater(gw.listen(languageTag: 'ar-EG'), completes);
    expect(log.single.method, 'listen');
  });

  test('listen omits an empty languageTag', () async {
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    await gw.listen();
    expect(log.single.arguments, {'onDeviceOnly': false});
  });

  test('stop and cancel invoke their own methods', () async {
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    await gw.stop();
    await gw.cancel();
    expect(log.map((c) => c.method), ['stop', 'cancel']);
  });

  test('partial, final and error callbacks become events', () async {
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    final got = <SpeechEvent>[];
    final sub = gw.events.listen(got.add);
    addTearDown(sub.cancel);

    await nativeCall('partial', {'text': 'سلا'});
    // v3 may add keys to final; only `text` matters and nothing is rejected.
    await nativeCall('final', {'text': 'سلام', 'onDevice': true});
    await nativeCall('error', {'code': 'NO_MATCH', 'message': 'no speech'});
    // A newer native side may add callbacks: unknown ones are ignored.
    await nativeCall('volume', {'rms': 3});
    await Future<void>.delayed(Duration.zero);

    expect(got, hasLength(3));
    expect((got[0] as SpeechPartial).text, 'سلا');
    expect((got[1] as SpeechFinal).text, 'سلام');
    final f = got[2] as SpeechFailure;
    expect(f.code, 'NO_MATCH');
    expect(f.message, 'no speech');
    // A cause with no flag is not a permanent one.
    expect(f.permanent, isFalse);
  });

  test('a blocked microphone keeps the bridge distinction', () async {
    final gw = ChannelSpeechInputGateway();
    addTearDown(gw.dispose);
    final got = <SpeechEvent>[];
    final sub = gw.events.listen(got.add);
    addTearDown(sub.cancel);

    // ReevSpeechPlugin.kt sends "denied" and "denied_permanent" as the same
    // code with different details. The sentence differs, so the flag travels.
    await nativeCall('error',
        {'code': 'PERMISSION_DENIED', 'message': 'blocked', 'permanent': true});
    await Future<void>.delayed(Duration.zero);

    expect(got, hasLength(1));
    final f = got.single as SpeechFailure;
    expect(f.code, 'PERMISSION_DENIED');
    expect(f.permanent, isTrue);
  });

  test('the dictation tag follows the app locale, never a fixed language', () {
    expect(dictationLanguageTagOf(const Locale('ar', 'EG')), 'ar-EG');
    expect(dictationLanguageTagOf(const Locale('ar')), 'ar');
    expect(dictationLanguageTagOf(const Locale('en', 'US')), 'en-US');
    expect(dictationLanguageTagOf(null), isNull);
  });

  test('the noop gateway reports nothing and swallows every call', () async {
    const gw = NoopSpeechInputGateway();
    expect((await gw.available()).available, isFalse);
    expect(await gw.events.isEmpty, isTrue);
    await gw.listen(languageTag: 'ar');
    await gw.stop();
    await gw.cancel();
  });
}
