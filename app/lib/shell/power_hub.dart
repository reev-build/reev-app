import 'dart:convert';

import 'package:reev_settings/reev_settings.dart';

import 'hub_http.dart';

/// The hub's own power route (reev-protocol http_routes.rs): it accepts the
/// three modes and answers in band with what it took, which is the confirmation
/// the settings card gates on. Anything it does not recognise comes back as
/// balanced/true, so the echo - not our local value - is the truth.
const powerSettingsPath = '/api/mobile/power-settings';

Map<String, Object?> powerSettingsBody(PowerMode mode, bool turnNotifications) =>
    {'powerMode': mode.name, 'turnNotifications': turnNotifications};

/// Pushes the setting and returns the hub's echo, or null when the hub did not
/// confirm (no connection, non-200, no `ok`).
Future<PowerSettingsEcho?> pushPowerSettings(
    HubHttp? http, PowerMode mode, bool turnNotifications) async {
  final res = await http?.postJson(
      powerSettingsPath, powerSettingsBody(mode, turnNotifications));
  if (res == null || res['ok'] != true) return null;
  return PowerSettingsEcho(
    mode: PowerMode.values.firstWhere((m) => m.name == '${res['powerMode']}',
        orElse: () => PowerMode.balanced),
    turnNotifications: res['turnNotifications'] as bool? ?? turnNotifications,
  );
}

/// The stored values, read from the same raw prefs blob the settings screen
/// loads, so the boot push needs no controller and no widget.
(PowerMode, bool) storedPowerSettings(String? raw) {
  if (raw == null || raw.isEmpty) return (PowerMode.balanced, true);
  try {
    final v = jsonDecode(raw);
    if (v is! Map) return (PowerMode.balanced, true);
    final mode = PowerMode.values.firstWhere((m) => m.name == '${v['powerMode']}',
        orElse: () => PowerMode.balanced);
    final notif = v['powerTurnNotifications'];
    return (mode, notif is bool ? notif : true);
  } catch (_) {
    return (PowerMode.balanced, true);
  }
}

/// Boot push: the stored setting has to reach the hub before the user opens
/// Settings, otherwise the persisted value never arrives at all.
Future<void> pushStoredPowerSettings(HubHttp? http, String? raw) async {
  final (mode, notif) = storedPowerSettings(raw);
  await pushPowerSettings(http, mode, notif);
}
