import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations, MaterialApp, Material;
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

Widget settingsApp({
  required SettingsSectionId section,
  bool rtl = false,
  bool dark = true,
  double textScale = 1,
  SettingsController? controller,
  SettingsEnv env = const SettingsEnv(isDesktop: true, isMac: true),
  bool withBack = true,
  bool hub = false,
  Widget? footer,
  ValueChanged<SettingsSectionId>? onSectionChanged,
  VoidCallback? onOnboarding,
}) {
  final c = controller ?? SettingsController.fixture();
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    locale: rtl ? const Locale('ar') : const Locale('en'),
    supportedLocales: ReevL10n.supportedLocales,
    localizationsDelegates: [ReevL10n.delegate, ...GlobalMaterialLocalizations.delegates],
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(textScale)),
      child: child!,
    ),
    home: Material(
      child: SettingsPage(
        controller: c,
        env: env,
        initialSection: section,
        phoneStartsAtHub: hub,
        onBack: withBack ? () {} : null,
        sidebarFooter: footer,
        onSectionChanged: onSectionChanged,
        onOnboarding: onOnboarding,
      ),
    ),
  );
}

Future<void> pumpAt(WidgetTester t, Widget w, Size size) async {
  t.view.physicalSize = size;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(w);
  await t.pumpAndSettle();
}

/// Drains test exceptions, ignoring the framework's locale notice that
/// material_ui's always-appended English-only default delegates trigger for `ar`.
Object? realException(WidgetTester t) {
  Object? e;
  while ((e = t.takeException()) != null) {
    if (e.toString().contains('is not supported by all of its localization')) continue;
    return e;
  }
  return null;
}
