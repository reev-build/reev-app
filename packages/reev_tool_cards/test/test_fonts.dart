import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Fonts are loaded globally by test/flutter_test_config.dart (design-package assets).
Future<void> loadTestFonts() async {}

ThemeData goldenTheme({bool dark = false}) =>
    dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight();
