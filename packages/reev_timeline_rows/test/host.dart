import 'package:cupertino_ui/cupertino_ui.dart' show GlobalCupertinoLocalizations;
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// The same delegate set the app itself installs (app/lib/l10n/app_localization.dart):
/// the material and cupertino delegates come from the material_ui and
/// cupertino_ui forks, not from flutter_localizations. With the
/// flutter_localizations ones the fork's MaterialApp appends its English-only
/// DefaultMaterialLocalizations and every ar test warns that the locale is
/// unsupported.
const List<LocalizationsDelegate<dynamic>> reevDelegates = [
  ReevL10n.delegate,
  GlobalMaterialLocalizations.delegate,
  GlobalWidgetsLocalizations.delegate,
  GlobalCupertinoLocalizations.delegate,
];

/// Shared test host for this package.
///
/// The catalog delegate has to be in the tree, or ReevL10n.of(context) throws.
/// The locale is always named explicitly: a host that does not say which
/// language it renders is how an ar golden ends up testing English.
Widget hostApp({
  required Widget home,
  Locale locale = const Locale('en'),
  ThemeData? theme,
  bool debugShowCheckedModeBanner = false,
  Widget Function(BuildContext, Widget?)? builder,
}) =>
    MaterialApp(
      theme: theme,
      debugShowCheckedModeBanner: debugShowCheckedModeBanner,
      locale: locale,
      localizationsDelegates: reevDelegates,
      supportedLocales: ReevL10n.supportedLocales,
      builder: builder,
      home: home,
    );
