/// The AskUserQuestion switch: read what the settings file holds, write a new value.
///
/// The engine seeds this switch from `<files>/agent/settings.json` at session start (inproc.rs:14-18,
/// `apply_ask_auto_resolution`) and the route writes that same file before it tells the running
/// registry, so the file a restart reads and the file this switch writes are one file.
///
/// It used to go through `host/setting/update`, which writes `.zcode/v2/setting.json` - a file the
/// engine never boots from. Switching it off was therefore lost at the next start: the engine re-seeded
/// from `agent/settings.json`, found no key, and took its default (on), while the screen still showed
/// off. That is why the route pair below is the source and the RPC setting is not.
///
/// The route answers with what the FILE holds after the call plus whether that value is the file's own
/// or the engine's default, so the row can say "default" instead of showing the default as a choice.
/// Two failures stay distinct: a 400 is the route refusing the value and saying why, and a 503 (or no
/// answer at all) is no route - "cannot save right now", never a 200 that stored nothing.
library;

import 'package:reev_settings/reev_settings.dart';

import 'hub_http.dart';

const askAutoResolutionPath = '/api/mobile/ask-auto-resolution';

/// `enabled == null` reads, a bool writes. Throws [AskAutoResolutionRejected] for a 400 and
/// [AskAutoResolutionUnavailable] for anything else that is not a usable 200, so a caller cannot
/// mistake "no answer" for "saved".
Future<AskAutoResolutionValue> askAutoResolution(
  HubHttp? http,
  bool? enabled,
) async {
  if (http == null) throw const AskAutoResolutionUnavailable();
  final reply = enabled == null
      ? await http.send('GET', askAutoResolutionPath)
      : await http.send('POST', askAutoResolutionPath, {'enabled': enabled});
  final res = reply.body;
  if (reply.status == 400) {
    // The route refused the value and said why. That message is what the row shows.
    final body = res ?? const <String, dynamic>{};
    throw AskAutoResolutionRejected(
      '${body['error'] ?? body['message'] ?? ''}',
    );
  }
  if (!reply.ok) throw const AskAutoResolutionUnavailable();
  if (res == null) throw const AskAutoResolutionUnavailable();
  if (res['error'] != null || res['ok'] == false) {
    throw AskAutoResolutionRejected(
      '${res['error'] ?? res['message'] ?? 'rejected'}',
    );
  }
  final v = res['enabled'];
  if (v is! bool) throw const AskAutoResolutionUnavailable();
  return AskAutoResolutionValue(enabled: v, isDefault: res['isDefault'] == true);
}
