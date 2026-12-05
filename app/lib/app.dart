import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'l10n/app_localization.dart';
import 'router.dart';
import 'shell/app_state.dart';
import 'shell/background_notifier.dart';
import 'shell/connection_supervisor.dart';
import 'shell/mermaid_wiring.dart';
import 'shell/network_state.dart';
import 'shell/settings_watcher.dart';
import 'shell/slots.dart';
import 'shell/shortcut_intake.dart';
import 'shell/run_active_keeper.dart';

/// User ruling: every page transition is a horizontal slide, mirrored in RTL
/// (Arabic). Theme-level pages (Navigator pushes, MaterialPageRoute) use the
/// same reference motion as go_router navigation and ReevPageSlideRoute:
/// [reevPageSlideTransition].
class ReevSlidePageTransitionsBuilder extends PageTransitionsBuilder {
  const ReevSlidePageTransitionsBuilder();

  @override
  Widget buildTransitions<T>(
    PageRoute<T> route,
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) => reevPageSlideTransition(context, animation, secondaryAnimation, child);
}

const reevPageTransitions = PageTransitionsTheme(
  builders: {
    TargetPlatform.android: ReevSlidePageTransitionsBuilder(),
    TargetPlatform.iOS: ReevSlidePageTransitionsBuilder(),
    TargetPlatform.linux: ReevSlidePageTransitionsBuilder(),
    TargetPlatform.macOS: ReevSlidePageTransitionsBuilder(),
    TargetPlatform.windows: ReevSlidePageTransitionsBuilder(),
    TargetPlatform.fuchsia: ReevSlidePageTransitionsBuilder(),
  },
);

class ReevApp extends ConsumerStatefulWidget {
  const ReevApp({super.key, this.slots = const ReevSlots(), this.router});
  final ReevSlots slots;
  final GoRouter? router;
  @override
  ConsumerState<ReevApp> createState() => _ReevAppState();
}

/// The old app's dark screens are pure black (video: #000 on home and the
/// conversation), the token is #161616. Applied at the app level only, and
/// only to the stock dark background, so other variants keep their own.
ThemeData _pureBlack(ThemeData t) {
  final c = t.extension<ReevColors>();
  if (c == null || c.background != const Color(0xFF161616)) return t;
  const black = Color(0xFF000000);
  return t.copyWith(
    scaffoldBackgroundColor: black,
    canvasColor: black,
    extensions: [
      for (final e in t.extensions.values)
        if (e is ReevColors) c.copyWith(background: black) else e,
    ],
  );
}

class _ReevAppState extends ConsumerState<ReevApp> {
  late final GoRouter _router = widget.router ?? buildRouter();

  @override
  Widget build(BuildContext context) {
    final mode = ref.watch(themeModeProvider);
    final size = ref.watch(uiFontSizeProvider);
    final locale = ref.watch(localeProvider);
    // Hub provider-settings / model-selection onDidChange -> live refreshes.
    ref.watch(settingsViewWatcherProvider);
    // Connectivity source of truth: mounted once here so it is live for the
    // whole session (composer gate, offline strip, network-only actions).
    ref.watch(networkWatchProvider);
    // Holds the Android wake lock while any run is active (the keeper is
    // driven by appBusyProvider; watching it here keeps it alive app-wide).
    ref.watch(runActiveKeeperProvider);
    final platform = MediaQuery.platformBrightnessOf(context);
    // Fonts come from ReevTheme (package-prefixed bundled Noto). No font
    // redeclaration here and no system fonts.
    final light = ReevThemes.byIdTheme(ref.watch(lightVariantProvider), uiFontSize: size)
        .copyWith(pageTransitionsTheme: reevPageTransitions);
    final dark = _pureBlack(
        ReevThemes.byIdTheme(ref.watch(darkVariantProvider), uiFontSize: size)
            .copyWith(pageTransitionsTheme: reevPageTransitions));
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
        // Launcher quick actions (res/xml/shortcuts.xml) land here: they
        // navigate _router onto routes the app already has.
        builder: (c, child) => ShortcutHost(
            router: _router,
            child: ReevConnectionHost(
                child: ReevBackgroundHost(
                    child: ReevMermaidHost(
                        child: child ?? const SizedBox.shrink())))),
      ),
    );
  }
}
