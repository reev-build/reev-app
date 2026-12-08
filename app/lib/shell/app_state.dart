import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_settings/reev_settings.dart' show kCodeFontSizeDefault;

/// Appearance prefs. Persistence is wired later through reev_state prefs.
final themeModeProvider = StateProvider<ReevThemeMode>(
  (_) => ReevThemeMode.system,
);
/// Persisted theme library ids (ReevThemes). The settings page picks one per
/// brightness; the app applies ReevThemes.byIdTheme.
final darkVariantProvider = StateProvider<String>((_) => 'zai-dark');
final lightVariantProvider = StateProvider<String>((_) => 'zai-light');

abstract final class AppearanceKeys {
  static const dark = 'reev.theme.dark.v1';
  static const light = 'reev.theme.light.v1';
  static const mode = 'reev.theme.mode.v1';
  static const fontSize = 'reev.ui.fontSize.v1';
  static const locale = 'reev.ui.locale.v1';
}

final uiFontSizeProvider = StateProvider<double>((_) => 14);
final localeProvider = StateProvider<Locale>((_) => const Locale('en'));

/// Interaction behavior (original: zcodeInteractionBehavior, the app-level
/// source of truth): 'queue' (default) or 'guide'. The pane syncs it to the
/// active session via CAS setFollowupMode.
final followupModeProvider = StateProvider<String>((_) => 'queue');

/// Kv key for [followupModeProvider].
const followupModeKey = 'reev.followupMode.v1';

/// Workspace chrome state (original: isSidebarVisible / isSidePaneOpen /
/// isTerminalOpen). Sidebar and side pane are mutually exclusive overlays on
/// mobile.
class ChromeState {
  const ChromeState(
      {this.sidebar = false, this.sidePane = false, this.terminal = false});
  final bool sidebar, sidePane, terminal;
}

class ChromeNotifier extends Notifier<ChromeState> {
  @override
  ChromeState build() => const ChromeState();
  void toggleSidebar() =>
      state = ChromeState(sidebar: !state.sidebar, terminal: state.terminal);
  void toggleSidePane() =>
      state = ChromeState(sidePane: !state.sidePane, terminal: state.terminal);
  void openSidePane() =>
      state = ChromeState(sidePane: true, terminal: state.terminal);
  void toggleTerminal() => state = ChromeState(
      sidebar: state.sidebar,
      sidePane: state.sidePane,
      terminal: !state.terminal);
  void closeOverlays() => state = ChromeState(terminal: state.terminal);
}

final chromeProvider =
    NotifierProvider<ChromeNotifier, ChromeState>(ChromeNotifier.new);

/// Settings > General > "Show reasoning", mirrored app-wide so the session
/// timeline can filter reasoning rows (reference default: off; only each
/// turn's first reasoning row shows). SettingsScreen keeps this in sync with
/// the persisted SettingsController value.
final showReasoningProvider = StateProvider<bool>((_) => true);

/// The clock the session controller stamps a reply row with. Production reads
/// the wall clock. A golden test overrides it, because a master cut from a wall
/// clock records the minute it was cut and reds at every other minute.
final sessionClockProvider = Provider<DateTime Function()>((_) => DateTime.now);

/// Appearance > Code, mirrored app-wide so the code viewer and the diff pane
/// honour them (the reference maps the same two switches onto its code viewer
/// and its diff preview: `code-viewer.tsx` props `showLineNumbers` /
/// `wrapLongLines`, `lightweight-diff-preview.tsx` `codePreviewSettings`).
/// SettingsScreen keeps these in sync with the persisted SettingsController;
/// bootstrap seeds them from the stored blob so a saved choice holds before
/// Settings is ever opened.
final codeShowLineNumbersProvider = StateProvider<bool>((_) => true);
final codeWrapLongLinesProvider = StateProvider<bool>((_) => false);

/// Appearance > Code font size. The reference renders the setting itself: the
/// PreviewPane's code tab passes `codePreviewSettings.fontSizePx` to its code
/// viewer (previewPaneCodeContent.tsx:87) and the git change card passes the
/// same value to its diff views (GitPaneChangeCard.tsx:175,191).
final codeFontSizeProvider = StateProvider<double>(
  (_) => kCodeFontSizeDefault,
);

/// Appearance > Code themes, by the label we store. The surfaces take the half
/// that matches the app's brightness (see codePaletteForMode).
final codeLightThemeProvider = StateProvider<String>((_) => 'GitHub Light');
final codeDarkThemeProvider = StateProvider<String>((_) => 'GitHub Dark');

/// Bumped by the header "new task" button on home: HomeScreen is keyed with
/// this counter, so the draft composer is recreated from the (cleared) draft.
final homeDraftResetProvider = StateProvider<int>((_) => 0);
