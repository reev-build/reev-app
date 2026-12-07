import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../shell/app_state.dart' show localeProvider;
import '../shell/host_services.dart' show hostRpcProvider;

/// One suggestion the engine knows about, from the `client-scenes` channel.
///
/// The reference builds its chip row from this service and merges it over four
/// local fallbacks (v4/ConversationDraftSuggestedPromptsContainer.tsx:148-175 @82a618d4,
/// mapper in v4/draftSuggestedPromptItems.ts). Ours is the same shape: served
/// items when the channel answers with any, the local four otherwise.
class SceneSuggestion {
  const SceneSuggestion({
    required this.id,
    required this.label,
    required this.prompt,
    this.opensAutomations = false,
    this.icon,
  });

  /// The service's item id. Used for dedupe and for tests, never drawn.
  final String id;

  /// What the chip reads. Served, so it stays in the language the service sent.
  final String label;

  /// What tapping it puts in the composer.
  final String prompt;

  /// `on_finish` carries NAVIGATE:AUTOMATIONS or :OFFPEAK. The chip then opens
  /// automations instead of filling the composer, and is hidden entirely when
  /// the surface has nowhere to open.
  final bool opensAutomations;

  final IconData? icon;
}

/// The scene the reference reads its draft chips from.
const draftSuggestionScene = 'draft-suggestion';

const _navigateAutomations = 'NAVIGATE:AUTOMATIONS';
const _navigateAutomationsOffpeak = 'NAVIGATE:AUTOMATIONS:OFFPEAK';

/// Lucide canonical names the service sends (`img`), mapped to the icons this
/// row already used for the same four things. An unknown name is not an error:
/// the chip still works and falls back to a neutral glyph.
IconData sceneSuggestionIcon(String? img) => switch (img) {
      'alarm-clock-check' || 'alarm-clock' => Icons.alarm,
      'bug' => Icons.bug_report_outlined,
      'presentation' => Icons.slideshow_outlined,
      'moon' || 'clock' => Icons.schedule,
      _ => Icons.auto_awesome_outlined,
    };

String? _pick(Object? i18n, String lang) {
  if (i18n is! Map) return null;
  for (final k in [lang, 'en', 'cn']) {
    final v = i18n[k];
    if (v is String && v.trim().isNotEmpty) return v.trim();
  }
  return null;
}

/// Maps the channel's answer to chips. Pure on purpose: the shape is the thing
/// worth testing, and a transport in the test would hide it.
///
/// The response is the service's envelope - `{code, msg, data: [scene]}` - and
/// `code != 0` is a business failure, not an empty list, so it falls back too.
/// Anything unrecognised returns no chips, which the caller reads as "use the
/// fallbacks": the row must never come up empty.
List<SceneSuggestion> sceneSuggestionsFrom(
  Object? response, {
  required String languageCode,
}) {
  final body = response is Map ? response['data'] : response;
  if (response is Map && response['code'] is int && response['code'] != 0) {
    return const [];
  }
  if (body is! List) return const [];

  Map? scene;
  for (final s in body) {
    if (s is Map && s['scene'] == draftSuggestionScene) {
      scene = s;
      break;
    }
  }
  final options = scene?['options'];
  final prompts = options is Map ? options['prompts'] : null;
  final items = prompts is Map ? prompts['items'] : null;
  if (items is! List) return const [];

  final out = <SceneSuggestion>[];
  final seen = <String>{};
  for (final it in items) {
    if (it is! Map) continue;
    final id = '${it['id'] ?? ''}'.trim();
    if (id.isEmpty || !seen.add(id)) continue;
    final onFinish = '${it['on_finish'] ?? ''}';
    final opens = onFinish.split(',').map((t) => t.trim()).any((t) =>
        t == _navigateAutomations || t == _navigateAutomationsOffpeak);
    final label = _pick(it['labels'], languageCode) ??
        _pick(it['contents'], languageCode);
    final prompt = _pick(it['contents'], languageCode) ?? '';
    // A chip with nothing to insert and no destination is a dead button.
    if (label == null || (prompt.isEmpty && !opens)) continue;
    out.add(SceneSuggestion(
      id: id,
      label: label,
      prompt: prompt,
      opensAutomations: opens,
      icon: sceneSuggestionIcon(it['img'] as String?),
    ));
  }
  return out;
}

/// The served chips, or an empty list. Never throws: a channel that is missing,
/// slow, or answers with a business error leaves the local four in place.
final suggestedSceneChipsProvider =
    FutureProvider<List<SceneSuggestion>>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const [];
  final lang = ref.watch(localeProvider).languageCode;
  try {
    final r = await rpc('host/client-scenes/list', const {});
    return sceneSuggestionsFrom(r, languageCode: lang);
  } catch (_) {
    return const [];
  }
});
