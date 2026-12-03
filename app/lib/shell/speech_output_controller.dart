import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';

/// The reply being read aloud: session + row wire id. Null = silent.
typedef SpeakingReply = ({String sessionId, int rowId});

/// The one gateway the UI talks to. Defaults to the on-device TextToSpeech
/// bridge (MethodChannel reev/tts); a backend endpoint replaces this
/// provider's value with another SpeechOutputGateway, no UI change.
final speechOutputGatewayProvider = Provider<SpeechOutputGateway>(
    (_) => ChannelSpeechOutputGateway());

final speakingReplyProvider =
    NotifierProvider<SpeakingReplyController, SpeakingReply?>(
        SpeakingReplyController.new);

class SpeakingReplyController extends Notifier<SpeakingReply?> {
  @override
  SpeakingReply? build() => null;

  /// Tap on "Read aloud" / "Stop reading" for a reply. Same reply again =
  /// stop; another reply = the gateway replaces the running utterance. The
  /// speaking state clears on completion, on interruption by a newer reply
  /// (the newer one owns it), AND on failure, so a failed speak never leaves
  /// a row stuck on Stop.
  Future<void> toggle(String sessionId, int rowId, String markdown) async {
    final gw = ref.read(speechOutputGatewayProvider);
    final me = (sessionId: sessionId, rowId: rowId);
    if (state == me) {
      state = null;
      try {
        await gw.stop();
      } catch (_) {}
      return;
    }
    final text = speechTextOf(markdown);
    if (text.isEmpty) return;
    state = me;
    try {
      await gw.speak(text, languageTag: speechLanguageTagOf(text));
    } catch (_) {
      // Engine failure (init, unsupported language, TTS error): fall through
      // to the clear below; the row returns to "Read aloud".
    } finally {
      if (state == me) state = null;
    }
  }

  /// Stops any running utterance (leaving the conversation, app pause).
  Future<void> stopAll() async {
    if (state == null) return;
    state = null;
    try {
      await ref.read(speechOutputGatewayProvider).stop();
    } catch (_) {}
  }
}

/// Reply markdown to speakable text: code blocks dropped (reading code aloud
/// is noise), inline code kept as plain words, links reduced to their label,
/// headings/quotes/list markers and emphasis marks removed.
String speechTextOf(String markdown) {
  var s = markdown.replaceAll(RegExp(r'```[\s\S]*?```'), ' ');
  s = s.replaceAll(RegExp(r'!\[[^\]]*\]\([^)]*\)'), ' ');
  s = s.replaceAllMapped(RegExp(r'\[([^\]]+)\]\([^)]*\)'), (m) => m[1]!);
  s = s.replaceAll(RegExp(r'^\s{0,3}(#{1,6}|>|[-*+]|\d+[.)])\s+', multiLine: true), '');
  s = s.replaceAll(RegExp(r'[`*_~]+'), '');
  return s.replaceAll(RegExp(r'\s+'), ' ').trim();
}

/// `ar` when most letters are Arabic, else null (engine default).
String? speechLanguageTagOf(String text) {
  var arabic = 0, letters = 0;
  for (final r in text.runes) {
    if (r >= 0x0600 && r <= 0x06FF) {
      arabic++;
      letters++;
    } else if ((r >= 0x41 && r <= 0x5A) || (r >= 0x61 && r <= 0x7A)) {
      letters++;
    }
  }
  return letters > 0 && arabic * 2 > letters ? 'ar' : null;
}
