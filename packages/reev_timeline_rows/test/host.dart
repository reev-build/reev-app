import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';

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
      localizationsDelegates: ReevL10n.localizationsDelegates,
      supportedLocales: ReevL10n.supportedLocales,
      builder: builder,
      home: home,
    );
