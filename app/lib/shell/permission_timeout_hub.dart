/// The permission-timeout setting: read what the file holds, write a new value.
///
/// The engine reads `permissionTimeoutSeconds` from `<files>/agent/settings.json`
/// (inproc.rs:11-21: integer seconds, default 120, accepted range 30-3600, anything
/// else logs and falls back to 120). This is the app's half of that seam.
///
/// The route answers with what the FILE holds after the call plus whether that
/// value is the file's own or the default, so the row can say "default" instead
/// of showing 120 as if the user had chosen it. Two failures are distinct and
/// the row must show them differently:
///   - out of range comes back as a 400 with the range and the value echoed. It
///     is never clamped here: silently snapping 12 to 30 would tell the user they
///     saved something they did not.
///   - a route that is not there answers 503, not a 200 that stored nothing, so
///     "cannot save right now" is a visible state rather than an optimistic
///     toggle that looks like it worked.
library;

import 'package:reev_settings/reev_settings.dart';

import 'hub_http.dart';

const permissionTimeoutPath = '/api/mobile/permission-timeout';

/// `seconds == null` reads, a number writes. Throws [PermissionTimeoutRejected]
/// for a 400 and [PermissionTimeoutUnavailable] for anything else that is not a
/// usable 200, so a caller cannot mistake "no answer" for "saved".
Future<PermissionTimeoutValue> permissionTimeout(
  HubHttp? http,
  int? seconds,
) async {
  if (http == null) throw const PermissionTimeoutUnavailable();
  final reply = seconds == null
      ? await http.send('GET', permissionTimeoutPath)
      : await http.send('POST', permissionTimeoutPath, {'seconds': seconds});
  final res = reply.body;
  if (reply.status == 400) {
    // The route refused the number and echoed the range. This is the answer the
    // row shows; the value is never clamped on the way through.
    final body = res ?? const <String, dynamic>{};
    throw PermissionTimeoutRejected(
      message: '${body['error'] ?? body['message'] ?? ''}',
      min: body['min'] is num
          ? (body['min'] as num).toInt()
          : permissionTimeoutMinSeconds,
      max: body['max'] is num
          ? (body['max'] as num).toInt()
          : permissionTimeoutMaxSeconds,
      value: seconds ?? 0,
    );
  }
  if (!reply.ok) throw const PermissionTimeoutUnavailable();
  if (res == null) throw const PermissionTimeoutUnavailable();
  if (res['error'] != null || res['ok'] == false) {
    throw PermissionTimeoutRejected(
      message: '${res['error'] ?? res['message'] ?? 'rejected'}',
      min: res['min'] is num
          ? (res['min'] as num).toInt()
          : permissionTimeoutMinSeconds,
      max: res['max'] is num
          ? (res['max'] as num).toInt()
          : permissionTimeoutMaxSeconds,
      value: seconds ?? 0,
    );
  }
  final v = res['seconds'] ?? res['value'];
  if (v is! num) throw const PermissionTimeoutUnavailable();
  return PermissionTimeoutValue(
    seconds: v.toInt(),
    isDefault: res['isDefault'] == true || res['default'] == true,
  );
}
