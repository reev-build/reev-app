import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';

/// ChannelSpeechOutputGateway contract against a mocked `reev/tts` channel:
/// argument shape, completion mapping (null -> played, "stopped" ->
/// interrupted), error propagation, and stop().
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  const channel = MethodChannel('reev/tts');
  final log = <MethodCall>[];
  Object? reply;
  bool throwOnSpeak = false;

  setUp(() {
    log.clear();
    reply = null;
    throwOnSpeak = false;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
      log.add(call);
      if (throwOnSpeak && call.method == 'speak') {
        throw PlatformException(code: 'TTS_ERROR', message: 'utterance failed (1)');
      }
      return call.method == 'speak' ? reply : null;
    });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });

  test('speak sends text and optional languageTag, completes false on done', () async {
    final gw = ChannelSpeechOutputGateway();
    final interrupted = await gw.speak('hello', languageTag: 'ar-EG');
    expect(interrupted, isFalse);
    expect(log, hasLength(1));
    expect(log.single.method, 'speak');
    expect(log.single.arguments, {'text': 'hello', 'languageTag': 'ar-EG'});
  });

  test('speak omits languageTag when null', () async {
    final gw = ChannelSpeechOutputGateway();
    await gw.speak('hello');
    expect(log.single.arguments, {'text': 'hello'});
  });

  test('speak completes true when the engine reports stopped', () async {
    reply = 'stopped';
    final gw = ChannelSpeechOutputGateway();
    expect(await gw.speak('hello'), isTrue);
  });

  test('speak propagates engine errors as PlatformException', () async {
    throwOnSpeak = true;
    final gw = ChannelSpeechOutputGateway();
    await expectLater(
      gw.speak('hello'),
      throwsA(isA<PlatformException>().having((e) => e.code, 'code', 'TTS_ERROR')),
    );
  });

  test('stop invokes stop on the channel', () async {
    final gw = ChannelSpeechOutputGateway();
    await gw.stop();
    expect(log.single.method, 'stop');
  });

  test('noop gateway completes silently', () async {
    const gw = NoopSpeechOutputGateway();
    expect(await gw.speak('hello'), isFalse);
    await gw.stop();
  });
}
