// The settings availability gate is fed the real platform: a desktop env shows
// Computer use and Remote devices, a phone env shows neither.
import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/settings_screen.dart';
import 'package:reev_settings/reev_settings.dart';

void main() {
  test('env follows the platform, not a constant', () {
    final phone = settingsEnvFor(TargetPlatform.android);
    expect(phone.isDesktop, isFalse);
    expect(phone.isWindows || phone.isLinux || phone.isMac, isFalse);

    for (final p in [
      TargetPlatform.macOS,
      TargetPlatform.windows,
      TargetPlatform.linux
    ]) {
      expect(settingsEnvFor(p).isDesktop, isTrue, reason: '$p is desktop');
    }
    expect(settingsEnvFor(TargetPlatform.macOS).isMac, isTrue);
    expect(settingsEnvFor(TargetPlatform.windows).isWindows, isTrue);
    expect(settingsEnvFor(TargetPlatform.linux).isLinux, isTrue);
    // A web build is not a desktop even when the host OS is one.
    expect(settingsEnvFor(TargetPlatform.macOS, isWeb: true).isDesktop, isFalse);
  });

  test('the sections follow the env the app passes', () {
    List<SettingsSectionId> ids(TargetPlatform p) =>
        createSettingsPageConfig(isDesktop: settingsEnvFor(p).isDesktop)
            .sections
            .map((s) => s.id)
            .toList();

    for (final p in [
      TargetPlatform.macOS,
      TargetPlatform.windows,
      TargetPlatform.linux
    ]) {
      final d = ids(p);
      expect(d, contains(SettingsSectionId.computerUse), reason: '$p');
      expect(isSettingsSectionAvailable(SettingsSectionId.remoteDevices, true),
          isTrue);
    }

    final phone = ids(TargetPlatform.android);
    expect(phone, isNot(contains(SettingsSectionId.computerUse)));
    expect(isSettingsSectionAvailable(SettingsSectionId.remoteDevices, false),
        isFalse);
  });
}
