import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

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
    toolbarTextColor: Color(0xFFF8F8F8),
    toolbarDimColor: Color(0xFF8D8D8D),
    // toolbarFontSize 14 (video) overflowed the no-model toolbar at 390 wide
    // by 25px; keep the default size until the toolbar row is reflowed.
  );
}
