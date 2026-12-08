import 'dart:convert';

import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart' show KvStore;

/// One JSON blob for the SettingsController fields that have no other home
/// (appearance, locale, subagent limit and follow-up mode keep their own keys).
/// Without it every toggle reset when Settings was reopened.
const settingsPrefsKey = 'reev.settings.prefs.v2';
const _legacySettingsPrefsKey = 'reev.settings.prefs.v1';

/// Raw blob for restore, with v1 migration: a v1 blob could carry a persisted
/// showReasoning: true from when the default was true (any later pref save
/// froze it). The user asked for thinking rows hidden by default, so the
/// migration drops that one key; everything else carries over.
String? loadSettingsPrefsRaw(KvStore? kv) {
  if (kv == null) return null;
  final v2 = kv.getItem(settingsPrefsKey);
  if (v2 != null) return v2;
  final v1 = kv.getItem(_legacySettingsPrefsKey);
  if (v1 == null) return null;
  try {
    final d = jsonDecode(v1);
    if (d is Map<String, dynamic>) {
      d.remove('showReasoning');
      final migrated = jsonEncode(d);
      kv.setItem(settingsPrefsKey, migrated);
      return migrated;
    }
  } catch (_) {}
  return null;
}

/// Appearance > Code switches, read straight from the stored blob: the code
/// viewer and the diff pane need them before Settings has ever been opened.
/// Defaults are the widgets' own (numbers on, no wrap), so a missing or
/// damaged blob leaves rendering exactly as it was.
({double fontSize, bool showLineNumbers, bool wrapLongLines,
    String lightTheme, String darkTheme})
loadCodePreviewPrefs(KvStore? kv) {
  const fallback = (
    fontSize: kCodeFontSizeDefault,
    showLineNumbers: true,
    wrapLongLines: false,
    lightTheme: 'GitHub Light',
    darkTheme: 'GitHub Dark',
  );
  final raw = loadSettingsPrefsRaw(kv);
  if (raw == null || raw.isEmpty) return fallback;
  try {
    final d = jsonDecode(raw);
    if (d is! Map<String, dynamic>) return fallback;
    final stored = d['codeFontSize'] is num
        ? (d['codeFontSize'] as num).toDouble()
        : fallback.fontSize;
    return (
      // Clamped on the way in, the way the reference's store load clamps
      // (store/index.ts:104-107): a size stored under the old 11-18 range, or
      // a hand-edited blob, must not reach the slider outside its bounds.
      fontSize: stored.clamp(kCodeFontSizeMin, kCodeFontSizeMax).toDouble(),
      showLineNumbers: d['showLineNumbers'] is bool
          ? d['showLineNumbers'] as bool
          : fallback.showLineNumbers,
      wrapLongLines: d['wrapLongLines'] is bool
          ? d['wrapLongLines'] as bool
          : fallback.wrapLongLines,
      // Each half is kept on its own side: the select only offers its side, and
      // a pref saved before the split can hold a dark theme in the light half.
      lightTheme: coerceLightCodeTheme(
        d['lightCodeTheme'] is String
            ? d['lightCodeTheme'] as String
            : fallback.lightTheme,
      ),
      darkTheme: coerceDarkCodeTheme(
        d['darkCodeTheme'] is String
            ? d['darkCodeTheme'] as String
            : fallback.darkTheme,
      ),
    );
  } catch (_) {
    return fallback;
  }
}

Map<String, Object?> settingsToPrefs(SettingsController c) => {
      'interfaceMode': c.interfaceMode.name,
      'officeSuggestions': c.officeSuggestions,
      'codeFontSize': c.codeFontSize,
      'showLineNumbers': c.showLineNumbers,
      'wrapLongLines': c.wrapLongLines,
      'lightCodeTheme': c.lightCodeTheme,
      'darkCodeTheme': c.darkCodeTheme,
      'notificationEnabled': c.notificationEnabled,
      'notificationSound': c.notificationSound,
      'keepAwake': c.keepAwake,
      'closeToTray': c.closeToTray,
      'receivePreviewUpdates': c.receivePreviewUpdates,
      'autoInstallUpdates': c.autoInstallUpdates,
      'toolSearchMode': c.toolSearchMode.name,
      'powerMode': c.powerMode.name,
      'powerTurnNotifications': c.powerTurnNotifications,
      'nativeSearchEnhancements': c.nativeSearchEnhancements,
      'askAutoResolve': c.askAutoResolve,
      'showReasoning': c.showReasoning,
      'showTodos': c.showTodos,
      'groupExplore': c.groupExplore,
      'groupTerminal': c.groupTerminal,
      'groupChanges': c.groupChanges,
      'terminalInheritProfile': c.terminalInheritProfile,
      'taskAutoArchive': c.taskAutoArchive,
      'taskAutoArchiveDays': c.taskAutoArchiveDays,
      'taskAutoDeleteDays': c.taskAutoDeleteDays,
      'httpProxy': c.httpProxy,
      'httpProxyNoProxy': c.httpProxyNoProxy,
      'httpProxyCaCertPath': c.httpProxyCaCertPath,
      'terminalFontFamily': c.terminalFontFamily,
      'dataBaseDir': c.dataBaseDir,
      'memoryEnabled': c.memoryEnabled,
      'browserControlEnabled': c.browserControlEnabled,
      'allowInsecureCerts': c.allowInsecureCerts,
      'computerUseEnabled': c.computerUseEnabled,
      'computerUseComposerEntry': c.computerUseComposerEntry,
    };

/// Applies a saved blob onto [c]. Unknown or mistyped keys are skipped so an
/// old or damaged blob never breaks Settings.
void applySettingsPrefs(SettingsController c, String? raw) {
  if (raw == null || raw.isEmpty) return;
  Map<String, dynamic> m;
  try {
    final d = jsonDecode(raw);
    if (d is! Map<String, dynamic>) return;
    m = d;
  } catch (_) {
    return;
  }
  bool? b(String k) => m[k] is bool ? m[k] as bool : null;
  String? s(String k) => m[k] is String ? m[k] as String : null;
  double? n(String k) => m[k] is num ? (m[k] as num).toDouble() : null;
  c.interfaceMode = InterfaceMode.values
          .where((e) => e.name == s('interfaceMode'))
          .firstOrNull ??
      c.interfaceMode;
  c.powerTurnNotifications =
      b('powerTurnNotifications') ?? c.powerTurnNotifications;
  c.powerMode = PowerMode.values
          .where((e) => e.name == s('powerMode'))
          .firstOrNull ??
      c.powerMode;
  c.toolSearchMode = ToolSearchMode.values
          .where((e) => e.name == s('toolSearchMode'))
          .firstOrNull ??
      c.toolSearchMode;
  c.officeSuggestions = b('officeSuggestions') ?? c.officeSuggestions;
  c.codeFontSize = n('codeFontSize') ?? c.codeFontSize;
  c.showLineNumbers = b('showLineNumbers') ?? c.showLineNumbers;
  c.wrapLongLines = b('wrapLongLines') ?? c.wrapLongLines;
  c.lightCodeTheme = s('lightCodeTheme') ?? c.lightCodeTheme;
  c.darkCodeTheme = s('darkCodeTheme') ?? c.darkCodeTheme;
  c.notificationEnabled = b('notificationEnabled') ?? c.notificationEnabled;
  c.notificationSound = b('notificationSound') ?? c.notificationSound;
  c.keepAwake = b('keepAwake') ?? c.keepAwake;
  c.closeToTray = b('closeToTray') ?? c.closeToTray;
  c.receivePreviewUpdates =
      b('receivePreviewUpdates') ?? c.receivePreviewUpdates;
  c.autoInstallUpdates = b('autoInstallUpdates') ?? c.autoInstallUpdates;
  c.nativeSearchEnhancements =
      b('nativeSearchEnhancements') ?? c.nativeSearchEnhancements;
  c.askAutoResolve = b('askAutoResolve') ?? c.askAutoResolve;
  c.showReasoning = b('showReasoning') ?? c.showReasoning;
  c.showTodos = b('showTodos') ?? c.showTodos;
  c.groupExplore = b('groupExplore') ?? c.groupExplore;
  c.groupTerminal = b('groupTerminal') ?? c.groupTerminal;
  c.groupChanges = b('groupChanges') ?? c.groupChanges;
  c.terminalInheritProfile =
      b('terminalInheritProfile') ?? c.terminalInheritProfile;
  c.taskAutoArchive = b('taskAutoArchive') ?? c.taskAutoArchive;
  c.taskAutoArchiveDays =
      n('taskAutoArchiveDays')?.round() ?? c.taskAutoArchiveDays;
  c.taskAutoDeleteDays = m.containsKey('taskAutoDeleteDays')
      ? n('taskAutoDeleteDays')?.round()
      : c.taskAutoDeleteDays;
  c.httpProxy = s('httpProxy') ?? c.httpProxy;
  c.httpProxyNoProxy = s('httpProxyNoProxy') ?? c.httpProxyNoProxy;
  c.httpProxyCaCertPath = s('httpProxyCaCertPath') ?? c.httpProxyCaCertPath;
  c.terminalFontFamily = s('terminalFontFamily') ?? c.terminalFontFamily;
  c.dataBaseDir = s('dataBaseDir') ?? c.dataBaseDir;
  c.memoryEnabled = b('memoryEnabled') ?? c.memoryEnabled;
  c.browserControlEnabled = b('browserControlEnabled') ?? c.browserControlEnabled;
  c.allowInsecureCerts = b('allowInsecureCerts') ?? c.allowInsecureCerts;
  c.computerUseEnabled = b('computerUseEnabled') ?? c.computerUseEnabled;
  c.computerUseComposerEntry =
      b('computerUseComposerEntry') ?? c.computerUseComposerEntry;
}

void saveSettingsPrefs(KvStore? kv, SettingsController c) =>
    kv?.setItem(settingsPrefsKey, jsonEncode(settingsToPrefs(c)));
