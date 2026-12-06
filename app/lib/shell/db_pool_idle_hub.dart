/// The 2P pool idle window: read what the file holds, write a new value.
///
/// The worker reads `dbPoolIdleMinutes` from `<files>/agent/settings.json` at every idle check, so a
/// write lands on the next request with nothing to notify
/// (backend/crates/reev-services/src/db_profile.rs:10, backend/crates/reev-protocol/src/settings_file.rs:292:
/// integer minutes, default 90, accepted 0..=1440, 0 = never close by age). This is the app's half of
/// that seam; the row lives in reev_settings and knows nothing about a hub.
///
/// The route answers with what the FILE holds after the call and where that value came from, so the
/// row can say "default" instead of showing 90 as if the person had chosen it, and "never closes"
/// instead of showing 0 minutes as a number. Three outcomes are distinct:
///   - a refused number comes back 400 with the range and the value echoed, never clamped here:
///     silently snapping 2000 to 1440 would tell the user they saved something they did not.
///   - a file that cannot be written answers 409/500, and a route that is not there answers 503, so
///     "cannot save right now" is a visible state rather than an optimistic toggle that looks saved.
///   - a READ fault (`settings.dbPoolIdle.unusable` and friends) is not a failure of the row: the
///     worker falls back to the default, and the row says the stored value was ignored. It is carried
///     through on the value, not thrown.
library;

import 'package:reev_settings/reev_settings.dart';

import 'hub_http.dart';

const dbPoolIdlePath = '/api/mobile/db-pool-idle';

/// `minutes == null` reads, a number writes. Throws [DbPoolIdleRejected] for a refusal and
/// [DbPoolIdleUnavailable] for anything else that is not a usable answer.
Future<DbPoolIdleValue> dbPoolIdle(HubHttp? http, int? minutes) async {
  if (http == null) throw const DbPoolIdleUnavailable();

  if (minutes == null) {
    final reply = await http.send('GET', dbPoolIdlePath);
    final res = reply.body;
    if (!reply.ok || res == null) throw const DbPoolIdleUnavailable();
    final v = res['minutes'];
    if (v is! num) throw const DbPoolIdleUnavailable();
    return DbPoolIdleValue(
      minutes: v.toInt(),
      isDefault: res['isDefault'] == true,
      neverCloses: res['neverCloses'] == true,
      min: _int(res['min'], dbPoolIdleMinMinutes),
      max: _int(res['max'], dbPoolIdleMaxMinutes),
      defaultMinutes: _int(res['defaultMinutes'], dbPoolIdleDefaultMinutes),
      fault: res['fault'] is String ? res['fault'] as String : null,
    );
  }

  final reply =
      await http.send('POST', dbPoolIdlePath, {'minutes': minutes});
  final res = reply.body;
  final fault = res == null ? null : res['fault'];
  final refused = reply.status == 400 ||
      fault == 'settings.dbPoolIdle.outOfRange' ||
      fault == 'settings.dbPoolIdle.notAnInteger';
  if (refused) {
    // The route refused the number and echoed the range. This is the answer the row shows; the value
    // is never clamped on the way through.
    final body = res ?? const <String, dynamic>{};
    throw DbPoolIdleRejected(
      message: body['message'] is String ? body['message'] as String : '',
      min: _int(body['min'], dbPoolIdleMinMinutes),
      max: _int(body['max'], dbPoolIdleMaxMinutes),
      value: minutes,
    );
  }
  if (!reply.ok || res == null) throw const DbPoolIdleUnavailable();
  if (res['ok'] == false) throw const DbPoolIdleUnavailable();
  final v = res['minutes'];
  if (v is! num) throw const DbPoolIdleUnavailable();
  return DbPoolIdleValue(
    minutes: v.toInt(),
    isDefault: res['isDefault'] == true,
    neverCloses: res['neverCloses'] == true,
    min: _int(res['min'], dbPoolIdleMinMinutes),
    max: _int(res['max'], dbPoolIdleMaxMinutes),
    defaultMinutes: _int(res['defaultMinutes'], dbPoolIdleDefaultMinutes),
  );
}

int _int(Object? v, int fallback) => v is num ? v.toInt() : fallback;
