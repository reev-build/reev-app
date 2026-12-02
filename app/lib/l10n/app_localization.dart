import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:cupertino_ui/cupertino_ui.dart'
    show GlobalCupertinoLocalizations;
import 'package:flutter/widgets.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_screens/reev_screens.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;

/// SINGLE entry point for app localization. When reev_l10n lands, replace the
/// body of [AppL10n.delegates] / [AppL10n.of] only; nothing else in the app
/// reads strings except through `context.l10n`.
class AppL10n {
  AppL10n(this.locale);
  final Locale locale;

  static const defaultLocale = Locale('ar');
  static const supportedLocales = [Locale('ar'), Locale('en')];

  static AppL10n of(BuildContext context) =>
      Localizations.of<AppL10n>(context, AppL10n) ?? AppL10n(defaultLocale);

  static const LocalizationsDelegate<AppL10n> delegate = _Delegate();

  static const List<LocalizationsDelegate<dynamic>> delegates = [
    delegate,
    ReevL10n.delegate,
    ScreensL10n.delegate,
    GlobalMaterialLocalizations.delegate,
    GlobalWidgetsLocalizations.delegate,
    GlobalCupertinoLocalizations.delegate,
  ];
}

class _Delegate extends LocalizationsDelegate<AppL10n> {
  const _Delegate();
  @override
  bool isSupported(Locale l) =>
      AppL10n.supportedLocales.any((s) => s.languageCode == l.languageCode);
  @override
  Future<AppL10n> load(Locale l) async => AppL10n(l);
  @override
  bool shouldReload(_Delegate old) => false;
}

extension AppL10nContext on BuildContext {
  AppL10n get l10n => AppL10n.of(this);
}

extension ReevL10nContext on BuildContext {
  ReevL10n get r => ReevL10n.of(this);
}
