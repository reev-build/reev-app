import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'l10n/app_localization.dart';
import 'router.dart';
import 'shell/app_state.dart';
import 'shell/slots.dart';

class ReevApp extends ConsumerStatefulWidget {
  const ReevApp({super.key, this.slots = const ReevSlots(), this.router});
  final ReevSlots slots;
  final GoRouter? router;
  @override
  ConsumerState<ReevApp> createState() => _ReevAppState();
}

class _ReevAppState extends ConsumerState<ReevApp> {
  late final GoRouter _router = widget.router ?? buildRouter();

  @override
  Widget build(BuildContext context) {
    final mode = ref.watch(themeModeProvider);
    final size = ref.watch(uiFontSizeProvider);
    final locale = ref.watch(localeProvider);
    final platform = MediaQuery.platformBrightnessOf(context);
    // Fonts come from ReevTheme (package-prefixed bundled Noto). No font
    // redeclaration here and no system fonts.
    final light = ReevThemes.byIdTheme(ref.watch(lightVariantProvider), uiFontSize: size);
    final dark = ReevThemes.byIdTheme(ref.watch(darkVariantProvider), uiFontSize: size);
    final dim = mode == ReevThemeMode.system
        ? (platform == Brightness.dark ? ThemeMode.dark : ThemeMode.light)
        : (mode == ReevThemeMode.zaiDark ? ThemeMode.dark : ThemeMode.light);
    return ReevSlotsScope(
      slots: widget.slots,
      child: MaterialApp.router(
        title: 'REEV',
        debugShowCheckedModeBanner: false,
        theme: light,
        darkTheme: dark,
        themeMode: dim,
        locale: locale,
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        localeResolutionCallback: (l, supported) => supported.firstWhere(
          (s) => s.languageCode == l?.languageCode,
          orElse: () => AppL10n.defaultLocale,
        ),
        routerConfig: _router,
      ),
    );
  }
}
