import 'dart:async';
import 'dart:ui' show Locale;

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart' show Provider;

/// Voice input for the composer (voice decision 2026-12-03: the app can speak
/// a reply but has no way to listen; every competitor takes dictation through
/// the phone keyboard at best, so this is a feature, not parity work).
///
/// The recognizer itself is Android-native behind MethodChannel `reev/speech`.
/// The UI talks only to [SpeechInputGateway], so tests fake it and a remote
/// transcription backend can be added later as another implementation of this
/// same contract, with no view change.
///
/// Channel contract (`reev/speech`), fixed with the Android lane (v3):
///   available() -> {'available': bool, 'onDevice': bool}
///   listen({languageTag: String?, onDeviceOnly: bool}) -> null normally, or
///     {'onDevice': bool, 'cancelled': true} when a cancel landed before the
///     engine was ready (permission prompt up, or before onReadyForSpeech).
///     That completion is a success, never a failure: no error is shown.
///   stop()      ends the utterance; the native side then sends `final`
///   cancel()    drops the utterance; the final that follows carries the last
///               partial, which the composer already has in the draft
/// and the native side calls back:
///   `partial` {'text': String}  interim hypothesis, replaces the previous one
///   `final`   {'text': String, 'onDevice': bool?}  the committed utterance;
///               extra keys are additive and ignored
///   `error`   {'code': String, 'message': String?}
/// A session ends exactly once: the native side answers a stop with a final
/// within 3 s (the last partial when recognition produced nothing), so a final
/// can arrive after the Dart side stopped listening. The composer drops its
/// subscription when it stops, so that final is ignored, and its text is
/// already in the draft.
/// Unknown callbacks are ignored (additive contract).
abstract class SpeechInputGateway {
  /// What this device can do. `available: false` hides the mic entirely;
  /// `onDevice` says an offline recognizer is installed (otherwise dictation
  /// depends on the network engine).
  Future<SpeechAvailability> available();

  /// Starts listening, replacing any session in progress. [languageTag] is a
  /// BCP-47 tag such as `ar-EG` or `en`; null keeps the engine default.
  Future<void> listen({String? languageTag, bool onDeviceOnly = false});

  /// Ends listening and delivers the result through [events] as `final`.
  Future<void> stop();

  /// Ends listening and discards the utterance: no `final` follows.
  Future<void> cancel();

  /// `partial` / `final` / `error` from the recognizer. Broadcast: a session
  /// only sees events while the UI is listening.
  Stream<SpeechEvent> get events;
}

/// Result of the availability probe.
class SpeechAvailability {
  const SpeechAvailability({required this.available, required this.onDevice});
  final bool available;
  final bool onDevice;

  /// No bridge at all: desktop, tests, a build without the plugin.
  static const unavailable = SpeechAvailability(available: false, onDevice: false);
}

/// One recognizer update.
sealed class SpeechEvent {
  const SpeechEvent();
}

/// Interim hypothesis: the text of the utterance so far.
class SpeechPartial extends SpeechEvent {
  const SpeechPartial(this.text);
  final String text;
}

/// The utterance as committed by the engine.
class SpeechFinal extends SpeechEvent {
  const SpeechFinal(this.text);
  final String text;
}

/// The session failed (`NO_MATCH`, `NETWORK`, `PERMISSION`, ...). [message] is
/// the engine's own text: for logs, never shown raw to the user.
class SpeechFailure extends SpeechEvent {
  const SpeechFailure(this.code, [this.message, this.permanent = false]);
  final String code;
  final String? message;

  /// The bridge's own distinction for a denied microphone (ReevSpeechPlugin.kt:
  /// "denied" vs "denied_permanent"): a permission the user can grant when the
  /// system asks, or one blocked for the app that only system settings can
  /// undo. The two need different sentences, so the flag travels with the
  /// failure instead of being flattened into the code.
  final bool permanent;
}

/// On-device backend: MethodChannel `reev/speech`, served by the Android
/// speech plugin. One instance per app: the channel carries a single method
/// handler, so [speechInputGatewayProvider] holds it for the process.
class ChannelSpeechInputGateway implements SpeechInputGateway {
  ChannelSpeechInputGateway({MethodChannel channel = const MethodChannel('reev/speech')})
      : channel = channel {
    channel.setMethodCallHandler(_onCall);
  }

  static const String channelName = 'reev/speech';
  final MethodChannel channel;
  final StreamController<SpeechEvent> _events =
      StreamController<SpeechEvent>.broadcast();
  SpeechAvailability? _last;

  @override
  Stream<SpeechEvent> get events => _events.stream;

  /// The composer mounts on every screen (home, every session), and a mic that
  /// appears one frame late would reflow the toolbar on each mount, so a
  /// successful answer is remembered. Pass [refresh] after the user changes
  /// speech settings. Failures are never remembered.
  @override
  Future<SpeechAvailability> available({bool refresh = false}) async {
    final known = _last;
    if (known != null && !refresh) return known;
    try {
      final r = await channel.invokeMapMethod<String, Object?>('available');
      final a = SpeechAvailability(
        available: r?['available'] == true,
        onDevice: r?['onDevice'] == true,
      );
      _last = a;
      return a;
    } on MissingPluginException {
      // No bridge in this build: dictation is simply absent.
      return SpeechAvailability.unavailable;
    } on PlatformException {
      // Bridge present, no engine behind it: absent until one is installed.
      return SpeechAvailability.unavailable;
    }
  }

  @override
  Future<void> listen({String? languageTag, bool onDeviceOnly = false}) async {
    // Object?, not void: v3 answers a cancel that lands before the engine is
    // ready with {'onDevice': bool, 'cancelled': true}, and a cast to void
    // would turn that success into an exception the composer reports as a
    // failure. The cancel path already put the UI back to idle, so a
    // cancelled completion needs nothing here.
    final r = await channel.invokeMethod<Object?>('listen', <String, Object?>{
      if (languageTag != null && languageTag.isNotEmpty) 'languageTag': languageTag,
      'onDeviceOnly': onDeviceOnly,
    });
    if (r is Map && r['cancelled'] == true) return;
  }

  @override
  Future<void> stop() => channel.invokeMethod<Object?>('stop');

  @override
  Future<void> cancel() => channel.invokeMethod<Object?>('cancel');

  Future<Object?> _onCall(MethodCall call) async {
    switch (call.method) {
      case 'partial':
        _events.add(SpeechPartial(_textOf(call.arguments)));
      case 'final':
        _events.add(SpeechFinal(_textOf(call.arguments)));
      case 'error':
        final a = call.arguments;
        final m = a is Map ? a : const <Object?, Object?>{};
        _events.add(SpeechFailure(
          '${m['code'] ?? ''}'.trim(),
          m['message']?.toString(),
          m['permanent'] == true,
        ));
      // Anything else is a newer native side talking: ignored on purpose.
    }
    return null;
  }

  /// Tolerates both the documented `{'text': ...}` map and a bare string.
  static String _textOf(Object? a) {
    if (a is String) return a;
    if (a is Map) return '${a['text'] ?? ''}';
    return '';
  }

  /// Detaches the channel handler and closes [events].
  Future<void> dispose() async {
    channel.setMethodCallHandler(null);
    await _events.close();
  }
}

/// Silent backend for platforms without the bridge and for tests: nothing is
/// available, so the composer shows no mic.
class NoopSpeechInputGateway implements SpeechInputGateway {
  const NoopSpeechInputGateway();

  @override
  Future<SpeechAvailability> available() async => SpeechAvailability.unavailable;

  @override
  Stream<SpeechEvent> get events => const Stream<SpeechEvent>.empty();

  @override
  Future<void> listen({String? languageTag, bool onDeviceOnly = false}) async {}

  @override
  Future<void> stop() async {}

  @override
  Future<void> cancel() async {}
}

/// Dictation language from the app's resolved locale: a BCP-47 tag such as
/// `ar-EG`. Null when there is no locale above the composer (bare tests), which
/// keeps the engine default. Never a fixed language: Arabic is REEV's default
/// locale, so the tag has to follow the app, not a constant.
String? dictationLanguageTagOf(Locale? locale) => locale?.toLanguageTag();

/// The one gateway the composer talks to. Defaults to the on-device bridge;
/// the app (or a test) overrides it with another [SpeechInputGateway].
final speechInputGatewayProvider = Provider<SpeechInputGateway>((ref) {
  final gw = ChannelSpeechInputGateway();
  ref.onDispose(() => unawaited(gw.dispose()));
  return gw;
});
