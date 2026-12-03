import 'package:flutter/services.dart';

/// Spoken-reply output (voice decision 2026-12-03, BE final: offline
/// Android-native TextToSpeech - no keys, no per-character cost, works
/// offline, private; the reference app has no TTS, so no parity constraint).
///
/// UI talks only to this interface. A backend TTS endpoint can be routed
/// through the same gateway later (a remote implementation of this same
/// contract) without any UI change; [ChannelSpeechOutputGateway] is the
/// on-device backend over MethodChannel `reev/tts`.
///
/// [speak] completes when the utterance ends: the returned bool is false
/// when it played to the end, true when a newer [speak] or [stop]
/// interrupted it. Engine failures throw [PlatformException]
/// (`INIT_FAILED`, `LANG_UNSUPPORTED`, `TTS_ERROR`).
abstract class SpeechOutputGateway {
  /// Speaks [text], replacing any utterance in progress. [languageTag] is a
  /// BCP-47 tag such as `en` or `ar-EG`; null keeps the engine default.
  Future<bool> speak(String text, {String? languageTag});

  /// Interrupts the current utterance, if any.
  Future<void> stop();
}

/// On-device backend: MethodChannel `reev/tts` served by ReevTtsPlugin.kt.
class ChannelSpeechOutputGateway implements SpeechOutputGateway {
  ChannelSpeechOutputGateway([this.channel = const MethodChannel('reev/tts')]);

  final MethodChannel channel;

  @override
  Future<bool> speak(String text, {String? languageTag}) async {
    final result = await channel.invokeMethod<Object?>('speak', <String, Object?>{
      'text': text,
      if (languageTag != null) 'languageTag': languageTag,
    });
    return result == 'stopped';
  }

  @override
  Future<void> stop() => channel.invokeMethod<void>('stop');
}

/// Silent backend for platforms without a TTS bridge and for tests: [speak]
/// completes immediately with false. Lets callers hold one gateway
/// unconditionally.
class NoopSpeechOutputGateway implements SpeechOutputGateway {
  const NoopSpeechOutputGateway();

  @override
  Future<bool> speak(String text, {String? languageTag}) async => false;

  @override
  Future<void> stop() async {}
}
