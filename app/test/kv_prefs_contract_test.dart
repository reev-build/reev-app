import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/file_kv_store.dart';
import 'package:reev_app/shell/settings_prefs.dart';
import 'package:reev_settings/reev_settings.dart';

/// The power setting has two readers: Dart writes it, and the Android host
/// reads it back by hand in ReevPowerSettings.kt to build the hub's start
/// config. That is one format with two implementations, so the coupling is
/// pinned here rather than remembered: if either the file name, the blob key or
/// the field names change, this test fails and the Kotlin reader gets fixed in
/// the same change.
void main() {
  test('the kv file name the Android reader opens', () {
    // ReevPowerSettings.kt: PREFS_FILE.
    expect(kvFileName, 'reev_prefs.json');
  });

  test('the blob key and the power fields the Android reader parses', () {
    // ReevPowerSettings.kt: PREFS_KEY, then powerMode.
    expect(settingsPrefsKey, 'reev.settings.prefs.v2');

    final c = SettingsController();
    c.powerMode = PowerMode.saver;
    c.powerTurnNotifications = false;

    final blob = settingsToPrefs(c);
    expect(blob['powerMode'], 'saver');
    expect(blob['powerTurnNotifications'], false);
    // The three names the hub's route accepts, and nothing else.
    expect(PowerMode.values.map((m) => m.name).toSet(),
        {'performance', 'balanced', 'saver'});
  });

  test('what lands on disk is one JSON object keyed by the blob key', () async {
    final dir = await Directory.systemTemp.createTemp('kvcontract');
    final file = File('${dir.path}/$kvFileName');
    final kv = await FileKvStore.open(file);
    final c = SettingsController()
      ..powerMode = PowerMode.performance
      ..powerTurnNotifications = true;
    saveSettingsPrefs(kv, c);
    await kv.flushed;

    final root = jsonDecode(await file.readAsString()) as Map;
    final blob = jsonDecode(root[settingsPrefsKey] as String) as Map;
    expect(blob['powerMode'], 'performance');
    expect(blob['powerTurnNotifications'], true);
    await dir.delete(recursive: true);
  });
}
