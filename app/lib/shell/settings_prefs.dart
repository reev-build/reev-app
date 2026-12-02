import 'dart:convert';

import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart' show KvStore;

/// One JSON blob for the SettingsController fields that have no other home
/// (appearance, locale, subagent limit and follow-up mode keep their own keys).
/// Without it every toggle reset when Settings was reopened.
const settingsPrefsKey = 'reev.settings.prefs.v1';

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
      'nativeSearchEnhancements': c.nativeSearchEnhancements,
      'askAutoResolve': c.askAutoResolve,
      'modelIoFullRetention': c.modelIoFullRetention,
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
  c.modelIoFullRetention = b('modelIoFullRetention') ?? c.modelIoFullRetention;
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
