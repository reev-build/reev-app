import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart' show PaneHeaderStyle;

/// Old-app conversation composer (video, measured): one flat #101010 box with
/// a hairline, no project zone, grey send circle, dark stop disc with a light
/// rounded square. Dark theme only; light keeps the glass card.
ReevComposerCardStyle? conversationComposerCardStyle(BuildContext context) {
  if (Theme.of(context).brightness != Brightness.dark) return null;
  return const ReevComposerCardStyle(
    fill: Color(0xFF101010),
    radius: 20,
    border: Color(0xFF1E1E1E),
    minHeight: 111.2,
    padding: EdgeInsetsDirectional.fromSTEB(14, 12, 6, 6),
    fieldFontSize: 13,
    fieldLineHeight: 20 / 13,
    hintColor: Color(0xFF555555),
    fieldInset: 0,
    fieldToToolbar: 25,
    sendDiameter: 41.3,
    sendFill: Color(0xFF898989),
    sendIconColor: Color(0xFF070707),
    sendActiveFill: Color(0xFFFFFFFF),
    sendActiveIconColor: Color(0xFF000000),
    sendIconSize: 22,
    plusSize: 20,
    stopFill: Color(0xFF1A1A1A),
    stopIconColor: Color(0xFFE6E6E6),
    stopIconSize: 12.5,
    compactModelGlyph: true,
    toolbarTextColor: Color(0xFFF8F8F8),
    toolbarDimColor: Color(0xFF8D8D8D),
    // toolbarFontSize 14 (video) overflowed the no-model toolbar at 390 wide
    // by 25px; keep the default size until the toolbar row is reflowed.
  );
}

/// Old-app conversation header (measured, pt): flat 43pt rings, 15.1pt
/// glyphs, regular 12pt title grouped with the folder glyph and centred.
PaneHeaderStyle? conversationHeaderStyle(BuildContext context) {
  if (Theme.of(context).brightness != Brightness.dark) return null;
  const glyph = Color(0xFFA8A8A8);
  return const PaneHeaderStyle(
    glyphSize: 20.1, // 24-grid glyph: 18/24 visible = 15.1pt square
    glyphColor: glyph,
    flatRingColor: Color(0xFF141416),
    circle: 43,
    pitch: 44.3,
    centerTitleGroup: true,
    titleStyle: TextStyle(fontSize: 12, fontWeight: FontWeight.w400, color: Color(0xFFE6E6E6)),
  );
}

/// Old-app orange alert-shield for the access-mode trigger (dark only).
Color? conversationShieldColor(BuildContext context) =>
    Theme.of(context).brightness == Brightness.dark ? const Color(0xFFE8742A) : null;
