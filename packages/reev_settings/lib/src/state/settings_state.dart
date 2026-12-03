import 'package:flutter/foundation.dart';
import 'db_profile.dart';
export 'db_profile.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

enum SettingsLocalePref { system, en, ar }

enum SettingsThemeMode { system, dark, zaiLight }

enum InterfaceMode { coding, office }

enum ToolSearchMode { auto, local, off }

enum InteractionBehavior { queue, guide }

enum McpStatus { connected, connecting, failed, needsAuth, disabled }

class McpServerItem {
  const McpServerItem({
    required this.name,
    required this.type,
    required this.status,
    this.toolCount = 0,
    this.scopeIsWorkspace = false,
    this.pluginName,
    this.error,
    this.failureKind,
    this.command = '',
    this.args = '',
    this.url = '',
    this.enabled = true,
    this.editable = true,
  });
  final String name;
  final String type;
  final McpStatus status;
  final int toolCount;
  final bool scopeIsWorkspace;
  final String? pluginName;

  /// Reference row switch (mcp-sync set-enabled). Disabled servers render
  /// the muted dot and keep their config.
  final bool enabled;

  /// Reference canEdit: only zcode-source servers open the form; servers
  /// imported from other agents' config dirs (source "agents") are read-only.
  final bool editable;

  /// Hub-reported failure detail (overlay 84 mcp/list): [error] is the raw
  /// host text for diagnostics; [failureKind] picks the localized reason.
  final String? error;
  final String? failureKind;

  /// Last known config fields, for the edit form's initial values.
  final String command;
  final String args;
  final String url;
}

/// Phase of one hub-backed list load: connecting until the hub answers,
/// loading while a fetch is in flight, ready with data, error with a
/// message and a retry.
enum LoadPhase { connecting, loading, ready, error }

/// Load state of one hub-backed settings list. Every list surface reads
/// [phase], [error] and [retry] from this one shape instead of dropping
/// loading and error through `valueOrNull` and sitting on a misleading
/// empty list.
class LoadState {
  const LoadState(this.phase, {this.error, this.retry});
  final LoadPhase phase;
  final String? error;

  /// Re-run the fetch (app glue invalidates the backing provider).
  final Future<void> Function()? retry;
}

/// Maps one hub-backed list fetch to a [LoadState]: no provider value at
/// all or a data value of null (hub not connected) is connecting, an
/// in-flight fetch is loading, an error carries its message with the
/// "Exception: " prefix stripped, data is ready. [retry] is attached in
/// every phase so a surface can offer it wherever it helps (a connecting
/// state that never resolves earns it too). The single mapping every
/// settings list surface uses; app glue calls it from provider listeners.
LoadState loadStateOf<T>(
  AsyncValue<T>? value, {
  Future<void> Function()? retry,
}) {
  if (value != null && value.hasError) {
    var message = '${value.error}';
    const prefix = 'Exception: ';
    if (message.startsWith(prefix)) {
      message = message.substring(prefix.length);
    }
    return LoadState(LoadPhase.error, error: message, retry: retry);
  }
  if (value == null) return LoadState(LoadPhase.connecting, retry: retry);
  if (value.isLoading) return LoadState(LoadPhase.loading, retry: retry);
  if (value.valueOrNull == null) {
    return LoadState(LoadPhase.connecting, retry: retry);
  }
  return LoadState(LoadPhase.ready, retry: retry);
}

class SkillItem {
  const SkillItem({
    required this.name,
    this.id,
    this.description,
    this.scope = 'user',
    this.enabled = true,
    this.version = '',
    this.author = '',
    this.installPath = '',
    this.installState = 'ready',
    this.skillClass = 'a',
    this.builtIn = false,
  });
  final String name;

  /// Hub skill id (host/skill-registry/* commands); defaults to [name].
  final String? id;
  final String? description;

  /// builtin | user | workspace | plugin (host/skill-registry scopes).
  final String scope;
  final bool enabled;

  /// Detail-view fields (reference: SkillDetailField set). Empty = hidden.
  final String version;
  final String author;
  final String installPath;

  /// ready | needs-install (class-b skills with tool requirements).
  final String installState;

  /// a | b (bundle classification).
  final String skillClass;

  /// Ships in the builtin bundle: no delete action (reference: plugin-scope
  /// rows have no delete; the bundle is managed by the app, not the user).
  final bool builtIn;

  SkillItem copyWith({bool? enabled}) => SkillItem(
    name: name,
    id: id,
    description: description,
    scope: scope,
    enabled: enabled ?? this.enabled,
    version: version,
    author: author,
    installPath: installPath,
    installState: installState,
    skillClass: skillClass,
    builtIn: builtIn,
  );
}

class CommandItem {
  const CommandItem({
    required this.name,
    this.description,
    this.scopeIsWorkspace = false,
  });
  final String name;
  final String? description;
  final bool scopeIsWorkspace;
}

class HookItem {
  const HookItem({
    required this.event,
    required this.command,
    this.scopeIsWorkspace = false,
  });
  final String event;
  final String command;
  final bool scopeIsWorkspace;
}

class PluginItem {
  const PluginItem({
    required this.name,
    required this.version,
    this.description,
    this.enabled = true,
    this.builtIn = false,
    this.updateTo,
    this.id,
    this.marketplace = '',
    this.scope = 'user',
    this.installedAt = '',
    this.installPath = '',
  });
  final String name;
  final String version;
  final String? description;
  final bool enabled;
  final bool builtIn;
  final String? updateTo;

  /// Hub plugin id `name@marketplace` (plugins/* commands); defaults to name.
  final String? id;
  final String marketplace;

  /// user | workspace (plugins/overview installed summary).
  final String scope;
  final String installedAt;
  final String installPath;
}

/// One withheld MCP tool from host/mcp-pins/pending (contract pinned with
/// the BE lane 2026-12-03): [{server, tool, status, description}] with
/// status "new" | "changed".
class McpPendingPinItem {
  const McpPendingPinItem({
    required this.server,
    required this.tool,
    required this.status,
    this.description,
  });
  final String server;
  final String tool;

  /// new | changed (rug-pull defense: a changed hash means the server
  /// altered a previously approved tool).
  final String status;
  final String? description;
}

/// Shared mapping (app glue shell/mcp_hub.dart calls this).
McpPendingPinItem mcpPendingPinFromHub(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  return McpPendingPinItem(
    server: str('server'),
    tool: str('tool'),
    status: str('status') == 'changed' ? 'changed' : 'new',
    description: str('description').isEmpty ? null : str('description'),
  );
}

/// One marketplace entry from plugins/overview availablePlugins
/// (plugins_agent.rs: {id "name@marketplace", name, marketplace, installed,
///  description?, version?, listing?}).
class StorePluginItem {
  const StorePluginItem({
    required this.name,
    required this.marketplace,
    this.description,
    this.version = '',
    this.installed = false,
  });
  final String name;
  final String marketplace;
  final String? description;
  final String version;
  final bool installed;

  String get id => '$name@$marketplace';
}

/// Shared mapping (app glue shell/plugins_settings_hub.dart calls this).
StorePluginItem storePluginItemFromOverview(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  return StorePluginItem(
    name: str('name'),
    marketplace: str('marketplace'),
    description: str('description').isEmpty ? null : str('description'),
    version: str('version'),
    installed: e['installed'] == true,
  );
}

/// One marketplace source from plugins/overview marketplaces
/// (plugins_agent.rs summary: {id, name, source, pluginCount, description?,
///  lastUpdated?, isOfficial?, featured?, refreshFailure?}).
class PluginMarketplaceItem {
  const PluginMarketplaceItem({
    required this.id,
    required this.name,
    required this.source,
    this.pluginCount = 0,
    this.official = false,
    this.refreshFailed = false,
  });
  final String id;
  final String name;
  final String source;
  final int pluginCount;
  final bool official;
  final bool refreshFailed;
}

/// Shared mapping (app glue shell/plugins_settings_hub.dart calls this).
PluginMarketplaceItem marketplaceFromOverview(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  final id = str('id');
  final src = e['source'];
  return PluginMarketplaceItem(
    id: id,
    name: str('name').isEmpty ? id : str('name'),
    source: src is String
        ? src
        : (src is Map
            ? '${src['url'] ?? src['path'] ?? src['repo'] ?? ''}'
            : ''),
    pluginCount: e['pluginCount'] is int ? e['pluginCount'] as int : 0,
    official: e['isOfficial'] == true,
    refreshFailed: e['refreshFailure'] != null,
  );
}

/// Maps one plugins/overview installedPlugins entry to a [PluginItem].
/// Shape (reev-extensions plugins_agent.rs installed_summary:234):
/// {id "name@marketplace", name, marketplace, enabled, scope, installPath,
///  version?, description?, installedAt?, updateStatus, latestVersion?}.
/// App glue (shell/plugins_settings_hub.dart) calls this so the page and
/// its tests share one mapping. updateStatus "update-available" carries
/// latestVersion, which the row shows as the update badge.
PluginItem pluginItemFromOverview(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  return PluginItem(
    id: str('id'),
    name: str('name').isEmpty ? str('id') : str('name'),
    version: str('version'),
    description: str('description').isEmpty ? null : str('description'),
    enabled: e['enabled'] != false,
    updateTo: str('updateStatus') == 'update-available'
        ? str('latestVersion')
        : null,
    marketplace: str('marketplace'),
    scope: str('scope') == 'workspace' ? 'workspace' : 'user',
    installedAt: str('installedAt'),
    installPath: str('installPath'),
  );
}

/// A model selection as the hub stores it: {providerId, modelId,
/// options:{reasoningLevel}}. Used for the per-agent model override
/// (host/subagents setBuiltInModelOverride / setPluginAgentModelOverride).
class SubagentModelSel {
  const SubagentModelSel(this.providerId, this.modelId, [this.reasoningLevel]);
  final String providerId, modelId;
  final String? reasoningLevel;

  @override
  bool operator ==(Object other) =>
      other is SubagentModelSel &&
      other.providerId == providerId &&
      other.modelId == modelId &&
      other.reasoningLevel == reasoningLevel;
  @override
  int get hashCode => Object.hash(providerId, modelId, reasoningLevel);
}

/// One selectable model for the override control (from the hub
/// model-selection view). [levels] are the reasoning levels the model
/// supports, low to high (value + label); empty means no reasoning control.
class SubagentModelChoice {
  const SubagentModelChoice({
    required this.providerId,
    required this.providerName,
    required this.modelId,
    required this.label,
    this.levels = const [],
    this.defaultLevel,
  });
  final String providerId, providerName, modelId, label;
  final List<({String value, String label})> levels;
  final String? defaultLevel;

  /// The hub sends no default level. Use [defaultLevel] when present, else
  /// "medium" when the model has it, else the first level.
  String pickDefaultLevel() {
    for (final want in [defaultLevel, 'medium']) {
      if (want != null && levels.any((l) => l.value == want)) return want;
    }
    return levels.first.value;
  }
}

class SubagentItem {
  const SubagentItem({
    required this.name,
    this.description,
    this.toolsCount,
    this.builtIn = false,
    this.enabled = true,
    this.id,
    this.path,
    this.color,
    this.systemPrompt = '',
    this.tools,
    this.injectAgentsMd = true,
    this.scopeIsWorkspace = false,
    this.fromPlugin = false,
    this.extra = const {},
    this.modelSelection,
    this.modelOverride,
    this.pluginName,
  });
  final String name;
  final String? description;

  /// null = all tools
  final int? toolsCount;
  final bool builtIn;
  final bool enabled;

  /// Hub fields (host/subagents/list). [id] and [path] address the agent for
  /// setEnabled / updateAgent / deleteAgent. [tools] null or ['*'] = all.
  final String? id, path, color;
  final String systemPrompt;
  final List<String>? tools;
  final bool injectAgentsMd, scopeIsWorkspace, fromPlugin;

  /// Hub config keys the form does not edit (model, permissionMode,
  /// maxTurns, skills, disallowedTools, background). Kept and re-sent on
  /// update so an edit never drops them.
  final Map<String, Object?> extra;

  /// Effective model (agent.modelSelection) and the user override
  /// (agent.modelSelectionOverride, null = none) from the hub list.
  final SubagentModelSel? modelSelection, modelOverride;

  /// Owning plugin's name for plugin agents (the list groups by it).
  final String? pluginName;

  /// Built-in and plugin agents are read-only profiles; their model and
  /// reasoning effort are overridden inline (reference: supportsModelOverride).
  bool get supportsModelOverride => (builtIn && (name == 'general-purpose' || name == 'Explore')) || fromPlugin;

  SubagentItem withOverride(SubagentModelSel? sel) => SubagentItem(
    name: name,
    description: description,
    toolsCount: toolsCount,
    builtIn: builtIn,
    enabled: enabled,
    id: id,
    path: path,
    color: color,
    systemPrompt: systemPrompt,
    tools: tools,
    injectAgentsMd: injectAgentsMd,
    scopeIsWorkspace: scopeIsWorkspace,
    fromPlugin: fromPlugin,
    extra: extra,
    modelSelection: modelSelection,
    modelOverride: sel,
    pluginName: pluginName,
  );

  SubagentItem copyWith({bool? enabled}) => SubagentItem(
    name: name,
    description: description,
    toolsCount: toolsCount,
    builtIn: builtIn,
    enabled: enabled ?? this.enabled,
    id: id,
    path: path,
    color: color,
    systemPrompt: systemPrompt,
    tools: tools,
    injectAgentsMd: injectAgentsMd,
    scopeIsWorkspace: scopeIsWorkspace,
    fromPlugin: fromPlugin,
    extra: extra,
    modelSelection: modelSelection,
    modelOverride: modelOverride,
    pluginName: pluginName,
  );
}

enum ProviderStatus { connected, notConfigured, error }

/// Per-model metadata edited in the model editor sheet (reference:
/// ProviderModelMetadataDialog). All fields optional except [enabled];
/// a missing entry in [ProviderItem.modelMeta] means defaults.
class ProviderModelMeta {
  const ProviderModelMeta({
    this.contextWindow,
    this.maxOutputTokens,
    this.enabled = true,
    this.inputModalities = const {'text'},
    this.reasoningLevels = const [],
    this.reasoningMapping = '',
  });

  /// Context capacity in tokens (settingsModelProviderContextWindow).
  final int? contextWindow;
  final int? maxOutputTokens;
  final bool enabled;

  /// Subset of text | image | video | audio | pdf; 'text' is required.
  final Set<String> inputModalities;

  /// Ordered low-to-high reasoning level ids.
  final List<String> reasoningLevels;

  /// CEL-style mapping expression (reference: reasoning level mapping).
  final String reasoningMapping;

  ProviderModelMeta copyWith({
    int? contextWindow,
    int? maxOutputTokens,
    bool? enabled,
    Set<String>? inputModalities,
    List<String>? reasoningLevels,
    String? reasoningMapping,
  }) => ProviderModelMeta(
    contextWindow: contextWindow ?? this.contextWindow,
    maxOutputTokens: maxOutputTokens ?? this.maxOutputTokens,
    enabled: enabled ?? this.enabled,
    inputModalities: inputModalities ?? this.inputModalities,
    reasoningLevels: reasoningLevels ?? this.reasoningLevels,
    reasoningMapping: reasoningMapping ?? this.reasoningMapping,
  );
}

/// One entry of the add-provider template catalog (reference:
/// ProviderTemplatePicker templates). Ship-time catalog data, not layout.
class ProviderTemplateItem {
  const ProviderTemplateItem({
    required this.id,
    required this.name,
    required this.baseUrl,
    required this.apiFormat,
    this.apiKeyUrl = '',
    this.official = false,
  });
  final String id;
  final String name;
  final String baseUrl;

  /// openai-chat-completions | openai-responses | anthropic-messages.
  final String apiFormat;

  /// Where the user gets an API key ("Get API key" link); empty hides it.
  final String apiKeyUrl;

  /// Reference: OFFICIAL_PROVIDER_TEMPLATE_IDS group renders first.
  final bool official;
}

/// One row of a provider model-discovery result (reference: model-list fetch
/// after the API key is saved).
class DiscoveredModelItem {
  const DiscoveredModelItem({
    required this.id,
    this.contextWindow,
    this.inputLabel = '',
    this.outputLabel = '',
  });
  final String id;
  final int? contextWindow;
  final String inputLabel;
  final String outputLabel;
}

class ProviderItem {
  const ProviderItem({
    required this.id,
    required this.name,
    required this.status,
    this.models = const [],
    this.baseUrl = '',
    this.apiFormat = 'OpenAI',
    this.builtIn = false,
    this.apiKeySet = false,
    this.modelLabels = const {},
    this.enabled = true,
    this.modelMeta = const {},
  });
  final String id;
  final String name;
  final ProviderStatus status;
  final List<String> models;
  final String baseUrl;

  /// Wire api type: openai-chat-completions | openai-responses |
  /// anthropic-messages (legacy fixtures carry a display name).
  final String apiFormat;
  final bool builtIn;
  final bool apiKeySet;

  /// modelId -> display name (only models that have one).
  final Map<String, String> modelLabels;

  /// Provider-level enable toggle (reference: enable/disable provider).
  final bool enabled;

  /// modelId -> per-model metadata (context window, modalities, ...).
  final Map<String, ProviderModelMeta> modelMeta;

  ProviderModelMeta metaFor(String modelId) =>
      modelMeta[modelId] ?? const ProviderModelMeta();

  ProviderItem copyWithModels(List<String> m) => ProviderItem(
    id: id,
    name: name,
    status: status,
    models: m,
    baseUrl: baseUrl,
    apiFormat: apiFormat,
    builtIn: builtIn,
    apiKeySet: apiKeySet,
    modelLabels: modelLabels,
    enabled: enabled,
    modelMeta: modelMeta,
  );

  ProviderItem copyWith({
    String? name,
    ProviderStatus? status,
    String? baseUrl,
    String? apiFormat,
    bool? apiKeySet,
    bool? enabled,
    Map<String, String>? modelLabels,
    Map<String, ProviderModelMeta>? modelMeta,
  }) => ProviderItem(
    id: id,
    name: name ?? this.name,
    status: status ?? this.status,
    models: models,
    baseUrl: baseUrl ?? this.baseUrl,
    apiFormat: apiFormat ?? this.apiFormat,
    builtIn: builtIn,
    apiKeySet: apiKeySet ?? this.apiKeySet,
    modelLabels: modelLabels ?? this.modelLabels,
    enabled: enabled ?? this.enabled,
    modelMeta: modelMeta ?? this.modelMeta,
  );
}

/// What the user typed in the add/edit provider form.
class ProviderDraft {
  const ProviderDraft({
    required this.name,
    required this.baseUrl,
    this.apiKey = '',
    this.apiFormat = 'openai-chat-completions',
    this.modelId = '',
  });
  final String name, baseUrl, apiKey, apiFormat, modelId;
}

class MemoryFileItem {
  const MemoryFileItem({
    required this.path,
    required this.updatedAt,
    required this.body,
  });
  final String path;
  final String updatedAt;
  final String body;
}

class UsageSnapshot {
  const UsageSnapshot({
    required this.totalTokens,
    required this.peakTokens,
    required this.currentStreak,
    required this.longestStreak,
    required this.cacheHitRate,
    required this.daily,
  });
  final int totalTokens;
  final int peakTokens;
  final int currentStreak;
  final int longestStreak;
  final double cacheHitRate;

  /// daily token counts, oldest first
  final List<int> daily;
}

class ArchivedSession {
  const ArchivedSession({required this.title, required this.archivedAt, this.id = ''});
  final String id;
  final String title;
  final String archivedAt;
}

class ShortcutItem {
  const ShortcutItem({
    required this.command,
    required this.binding,
    this.scope = 'Global',
  });
  final String command;
  final String binding;
  final String scope;
}

/// Single source of truth for the settings screens. The app wires real
/// services into the same setters; screens never talk to services directly.
class SettingsController extends ChangeNotifier {
  SettingsController({
    this.locale = SettingsLocalePref.system,
    this.subagentMaxConcurrent = 4,
    this.interfaceMode = InterfaceMode.coding,
    this.officeSuggestions = true,
    this.themeMode = SettingsThemeMode.system,
    this.darkVariant = 'zai-dark',
    this.lightVariant = 'zai-light',
    this.uiFontSize = 14,
    this.codeFontSize = 13,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.lightCodeTheme = 'GitHub Light',
    this.darkCodeTheme = 'GitHub Dark',
    this.notificationEnabled = true,
    this.notificationSound = true,
    this.keepAwake = false,
    this.closeToTray = false,
    this.receivePreviewUpdates = false,
    this.autoInstallUpdates = true,
    this.toolSearchMode = ToolSearchMode.auto,
    this.nativeSearchEnhancements = true,
    this.interactionBehavior = InteractionBehavior.queue,
    this.askAutoResolve = false,
    this.modelIoFullRetention = false,
    this.showReasoning = true,
    this.showTodos = true,
    this.groupExplore = true,
    this.groupTerminal = true,
    this.groupChanges = true,
    this.terminalInheritProfile = true,
    this.taskAutoArchive = false,
    this.taskAutoArchiveDays = 14,
    this.taskAutoDeleteDays,
    this.httpProxy = '',
    this.httpProxyNoProxy = '',
    this.httpProxyCaCertPath = '',
    this.terminalFontFamily = '',
    this.dataBaseDir = '~',
    this.memoryEnabled = true,
    this.browserControlEnabled = false,
    this.allowInsecureCerts = false,
    this.computerUseEnabled = false,
    this.computerUseComposerEntry = true,
    this.mcpServers = const [],
    this.skills = const [],
    this.commands = const [],
    this.hooks = const [],
    this.plugins = const [],
    this.subagents = const [],
    this.providers = const [],
    this.memoryFiles = const [],
    this.usage,
    this.archived = const [],
    this.shortcuts = const [],
    this.userName,
    this.appVersion = '',
  });

  SettingsLocalePref locale;
  InterfaceMode interfaceMode;
  bool officeSuggestions;
  SettingsThemeMode themeMode;
  String darkVariant;
  String lightVariant;
  double uiFontSize;
  double codeFontSize;
  bool showLineNumbers;
  bool wrapLongLines;
  String lightCodeTheme;
  String darkCodeTheme;
  bool notificationEnabled;
  bool notificationSound;
  bool keepAwake;
  bool closeToTray;
  bool receivePreviewUpdates;
  bool autoInstallUpdates;
  ToolSearchMode toolSearchMode;
  bool nativeSearchEnhancements;
  InteractionBehavior interactionBehavior;
  bool askAutoResolve;
  bool modelIoFullRetention;
  bool showReasoning;
  bool showTodos;
  bool groupExplore;
  bool groupTerminal;
  bool groupChanges;
  bool terminalInheritProfile;
  bool taskAutoArchive;
  int taskAutoArchiveDays;

  /// null = never delete.
  int? taskAutoDeleteDays;
  String httpProxy;
  String httpProxyNoProxy;
  String httpProxyCaCertPath;
  String terminalFontFamily;
  String dataBaseDir;
  bool memoryEnabled;
  bool browserControlEnabled;
  bool allowInsecureCerts;
  bool computerUseEnabled;
  bool computerUseComposerEntry;
  List<McpServerItem> mcpServers;
  List<SkillItem> skills;

  /// Skills list load state (host/skill-registry/listSkills via
  /// shell/skills_hub.dart skillsListProvider); the section renders
  /// connecting / loading / error + retry instead of an empty list that
  /// may be a failed or in-flight fetch. Mapped by the app glue.
  LoadState skillsLoad = const LoadState(LoadPhase.connecting);
  List<CommandItem> commands;
  List<HookItem> hooks;
  List<PluginItem> plugins;
  List<SubagentItem> subagents;
  List<ProviderItem> providers;
  List<MemoryFileItem> memoryFiles;
  UsageSnapshot? usage;
  List<ArchivedSession> archived;
  List<ShortcutItem> shortcuts;
  String? userName;
  String appVersion;

  /// Remote Database (2P Mode) profile (hub host/db-profile). The section
  /// renders only while `dbProfile.availability.visible`. Hooks return an
  /// error text or null; save returns the fresh bundle.
  DbProfileBundle? dbProfile;
  Future<({String? error, DbProfileBundle? bundle})> Function(
    DbProfileDraft draft,
  )? onDbProfileSave;
  Future<({String? error, DbLastTest? test})> Function(DbProfileDraft draft)?
      onDbProfileTest;
  Future<String?> Function()? onDbProfileClear;

  /// Apply a mutation and notify. Call sites pass the app-service write too.
  /// Live-service hook (app layer): called when the user toggles a skill.
  /// The row updates locally regardless; the app runs host/skills/setEnabled
  /// and reloads on failure.
  void Function(SkillItem item, bool enabled)? onSkillToggle;

  /// Skills page (app layer, host/skill-registry). All optional; without a
  /// hook the matching action is hidden (new/import) or local-only (delete
  /// keeps the row removed locally, refresh is a no-op).
  Future<void> Function()? onSkillsRefresh;
  Future<String?> Function(SkillItem item)? onSkillDelete;
  void Function()? onSkillCreate;
  void Function()? onSkillImport;

  /// Subagent definitions (app layer, host/subagents). Save gets the item
  /// being edited (null = create); each returns an error text or null, and
  /// the app reloads [subagents] afterwards. Without a hook the Add entry is
  /// hidden and edits stay local.
  Future<String?> Function(SubagentItem? editing, SubagentItem next)?
  onSubagentSave;
  Future<String?> Function(SubagentItem item)? onSubagentDelete;
  void Function(SubagentItem item, bool enabled)? onSubagentToggle;

  /// Model override for a built-in or plugin agent (null selection clears it
  /// back to the default). Returns an error text or null; saved on change.
  Future<String?> Function(SubagentItem item, SubagentModelSel? sel)?
  onSubagentModelOverride;

  /// Models the override control offers, and whether the list is still loading.
  List<SubagentModelChoice> subagentModels = const [];
  bool subagentModelsLoading = false;

  /// Provider hooks (app layer, hub provider-settings). Each returns an error
  /// text, or null on success; the app reloads [providers] afterwards.
  Future<String?> Function(ProviderDraft d)? onProviderCreate;
  Future<String?> Function(String id, ProviderDraft d)? onProviderSave;
  Future<String?> Function(String id)? onProviderDelete;
  Future<String?> Function(String providerId, String modelId)? onModelAdd;
  Future<String?> Function(String providerId, String modelId)? onModelDelete;
  Future<void> Function()? onProvidersRefresh;
  Future<String?> Function(String providerId, String modelId, String label)?
      onModelLabel;

  /// Redesign hooks (app layer, hub provider-settings). All optional; without
  /// a hook the edit stays local so the screen still works.
  Future<String?> Function(String id, bool enabled)? onProviderSetEnabled;
  Future<String?> Function(String providerId, String modelId, bool enabled)?
      onModelSetEnabled;
  Future<String?> Function(String providerId, List<String> modelIds)?
      onModelReorder;

  /// Connectivity test. Returns null on success, an error text otherwise.
  /// Without a hook the row reports the provider-unavailable message.
  Future<String?> Function(String providerId, String modelId)? onModelTest;

  /// Persist model metadata (context window, modalities, reasoning).
  Future<String?> Function(
    String providerId,
    String modelId,
    ProviderModelMeta meta,
  )?
      onModelMetaSave;

  /// Model discovery: returns the provider's model list, or null when the
  /// backend has no discovery for this provider.
  Future<List<DiscoveredModelItem>?> Function(String providerId)?
      onModelsDiscover;

  /// Discovery from the card's CURRENT (possibly unsaved) base URL, API
  /// format and key, so Discover works before Save. Preferred over
  /// [onModelsDiscover] when set; a thrown error's text is shown in the sheet.
  Future<List<DiscoveredModelItem>?> Function(
    String providerId,
    ProviderDraft draft,
  )?
      onModelsDiscoverDraft;

  /// Live template catalog override for the add-provider picker; null uses
  /// the ship-time catalog in provider_catalog.dart.
  List<ProviderTemplateItem>? providerTemplates;

  /// Opens an external URL (the template's "Get API key" page). Without a
  /// hook the link button is hidden.
  Future<void> Function(String url)? onLaunchUrl;

  /// All-files access: null hides the row (no plugin info yet).
  bool? allFilesAccess;
  Future<void> Function()? onRequestAllFiles;

  /// Archives (app layer): unarchive one session by id / all of them.
  Future<void> Function(String id)? onUnarchive;
  Future<void> Function()? onUnarchiveAll;

  /// MCP servers (app layer, hub mcp-sync): persist an add/edit. The row
  /// updates locally as connecting; the app runs saveMcpToUserDirectory and
  /// reloads statuses from mcp/list. Returns an error text, or null.
  Future<String?> Function(McpServerItem item, Map<String, Object?> config)?
      onMcpSave;

  /// Row switch (reference: mcp-sync set-enabled), delete (mcp-sync delete
  /// action), header refresh (re-run mcp/list). Error text or null.
  void Function(McpServerItem item, bool enabled)? onMcpToggle;
  Future<String?> Function(McpServerItem item)? onMcpDelete;
  Future<void> Function()? onMcpRefresh;

  /// Withheld MCP tools (host/mcp-pins/pending). Approve releases them to
  /// the live runtime (host/mcp-pins/approveLive); names == null approves
  /// every pending tool of the server. Returns an error text or null.
  List<McpPendingPinItem> mcpPendingPins = const [];
  Future<String?> Function(String server, List<String>? names)?
      onMcpPinApprove;
  Future<void> Function()? onMcpPinsRefresh;

  /// Plugin rows (plugins/setEnabled, plugins/uninstall, plugins/update)
  /// plus the store entry. Uninstall/update return an error text or null.
  void Function(PluginItem item, bool enabled)? onPluginToggle;

  /// Store page: available plugins and marketplace sources from
  /// plugins/overview. Install adds to the installed list; marketplace
  /// add/remove/refresh return an error text or null.
  List<StorePluginItem> availablePlugins = const [];
  List<PluginMarketplaceItem> marketplaces = const [];
  Future<String?> Function(StorePluginItem item)? onPluginInstall;
  Future<String?> Function(String source)? onMarketplaceAdd;
  Future<String?> Function(PluginMarketplaceItem item)? onMarketplaceRemove;
  Future<String?> Function(PluginMarketplaceItem item)? onMarketplaceRefresh;
  Future<void> Function()? onStoreRefresh;
  Future<String?> Function(PluginItem item)? onPluginUninstall;
  Future<String?> Function(PluginItem item)? onPluginUpdate;
  Future<void> Function()? onPluginsRefresh;

  /// Max concurrent subagents (1..16). The app persists it and pushes it to
  /// the engine from [onSubagentMaxConcurrentChanged].
  int subagentMaxConcurrent;
  void Function(int value)? onSubagentMaxConcurrentChanged;
  void setSubagentMaxConcurrent(int v) {
    final n = v.clamp(1, 16);
    if (n == subagentMaxConcurrent) return;
    subagentMaxConcurrent = n;
    notifyListeners();
    onSubagentMaxConcurrentChanged?.call(n);
  }

  void update(void Function(SettingsController s) mutate) {
    mutate(this);
    notifyListeners();
  }

  /// Deterministic data for goldens and the emulator preview.
  factory SettingsController.fixture() => SettingsController(
    userName: 'Ahmed',
    appVersion: '3.16.2',
    // No placeholder rows: the page renders the live mcp-sync + mcp/list
    // merge, and shows its empty state until the hub answers.
    mcpServers: const [],
    // No placeholder rows: the page renders the live skill-registry
    // catalog, and shows its empty state until the hub answers.
    skills: const [],
    commands: const [
      CommandItem(
        name: 'review',
        description: 'Review the current diff for bugs.',
      ),
      CommandItem(
        name: 'ship',
        description: 'Run tests, commit and push.',
        scopeIsWorkspace: true,
      ),
    ],
    hooks: const [
      HookItem(event: 'PreToolUse', command: 'scripts/guard.sh'),
      HookItem(
        event: 'Stop',
        command: 'notify-send done',
        scopeIsWorkspace: true,
      ),
    ],
    // No placeholder rows: the page renders the live plugins/overview
    // list, and shows its empty state until the hub answers.
    plugins: const [],
    subagents: const [
      SubagentItem(
        name: 'code-reviewer',
        description: 'Reviews diffs and flags risks.',
        toolsCount: 8,
      ),
      SubagentItem(
        name: 'explorer',
        description: 'Read-only codebase exploration.',
        builtIn: true,
      ),
      SubagentItem(name: 'planner', builtIn: true, toolsCount: 5),
    ],
    providers: const [
      ProviderItem(
        id: 'reev',
        name: 'Reev',
        status: ProviderStatus.connected,
        builtIn: true,
        models: ['reev-4', 'reev-4-mini'],
      ),
      ProviderItem(
        id: 'openrouter',
        name: 'OpenRouter',
        status: ProviderStatus.connected,
        baseUrl: 'https://openrouter.ai/api/v1',
        models: ['anthropic/claude', 'meta/llama'],
      ),
      ProviderItem(
        id: 'local',
        name: 'Local',
        status: ProviderStatus.notConfigured,
        baseUrl: 'http://127.0.0.1:11434/v1',
      ),
    ],
    memoryFiles: const [
      MemoryFileItem(
        path: 'project/architecture.md',
        updatedAt: '2026-11-28',
        body: '# Architecture\nMonorepo with desktop, mobile and CLI.',
      ),
      MemoryFileItem(
        path: 'user/preferences.md',
        updatedAt: '2026-11-30',
        body: 'Prefers concise answers.',
      ),
    ],
    usage: const UsageSnapshot(
      totalTokens: 18420000,
      peakTokens: 2310000,
      currentStreak: 6,
      longestStreak: 21,
      cacheHitRate: 0.74,
      daily: [12, 30, 22, 48, 10, 0, 64, 70, 35, 52, 18, 40, 88, 61],
    ),
    archived: const [
      ArchivedSession(title: 'Fix login redirect', archivedAt: '2026-11-20'),
      ArchivedSession(
        title: 'Migrate settings to Flutter',
        archivedAt: '2026-11-25',
      ),
    ],
    shortcuts: const [
      ShortcutItem(command: 'New session', binding: 'Ctrl+N'),
      ShortcutItem(command: 'Open settings', binding: 'Ctrl+,'),
      ShortcutItem(command: 'Toggle sidebar', binding: 'Ctrl+B'),
    ],
  );
}

/// Maps one `host/skill-registry/listSkills` response row to a [SkillItem].
/// The registry (backend skill_registry.rs `installed()` + `load_bundle()`)
/// is the catalog of record: it carries the 51-skill builtin bundle plus
/// user/workspace skills, keyed on the home dir, so it answers without an
/// active workspace. App glue (shell/skills_hub.dart) calls this so the
/// page and its tests share one mapping.
SkillItem skillItemFromRegistryRow(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  return SkillItem(
    id: str('id'),
    name: str('name').isEmpty ? str('id') : str('name'),
    description: str('description').isEmpty ? null : str('description'),
    scope: switch (str('scope')) {
      'builtin' => 'builtin',
      'workspace' => 'workspace',
      'plugin' => 'plugin',
      _ => 'user',
    },
    enabled: e['enabled'] != false,
    version: str('version'),
    author: str('author'),
    installPath: str('installPath'),
    installState: str('installState').isEmpty ? 'ready' : str('installState'),
    skillClass: str('skillClass').isEmpty ? 'a' : str('skillClass'),
    builtIn: e['builtin'] == true,
  );
}

/// Maps the `skills` array of a listSkills response.
List<SkillItem> skillItemsFromRegistryRows(List rows) => [
  for (final e in rows)
    if (e is Map) skillItemFromRegistryRow(e),
];

/// Merges one persisted mcp-sync server row with its live mcp/list status
/// snapshot into an [McpServerItem]. This is the shipping mapping: app glue
/// (shell/mcp_hub.dart) calls it, and the section tests drive it with the
/// exact backend payload shapes.
///
/// Backend shapes (cited):
/// - mcp-sync loadMcpFromUserDirectory (reev-extensions rpc.rs:800):
///   {name, config, enabled, source ("zcode"|"agents"), path}
/// - mcp/list statuses (reev-android mcp_status.rs Snap::to_json:65):
///   {status, transport, toolCount, updatedAt, error?, failureKind?};
///   status in connected|connecting|failed|disabled|disconnected;
///   failureKind in runtime_unavailable|process_start_failed|
///   connection_timeout|not_authenticated|connection_failed.
McpServerItem mcpServerItemFromHub(Map server, Map snap) {
  final config = server['config'] is Map ? server['config'] as Map : const {};
  String str(Map m, String k) => '${m[k] ?? ''}';
  final t = str(config, 'type');
  final snapStatus = str(snap, 'status');
  final enabled = server['enabled'] != false;
  final failureKind = snap['failureKind'] as String?;
  return McpServerItem(
    name: str(server, 'name'),
    type: snap['transport'] is String && (snap['transport'] as String).isNotEmpty
        ? snap['transport'] as String
        : (t == 'http' || t == 'sse')
            ? t
            : 'stdio',
    status: switch (snapStatus) {
      'connected' => McpStatus.connected,
      'connecting' => McpStatus.connecting,
      'failed' => failureKind == 'not_authenticated'
          ? McpStatus.needsAuth
          : McpStatus.failed,
      // No snapshot yet: an enabled server is attempting a connect.
      '' => enabled ? McpStatus.connecting : McpStatus.disabled,
      _ => McpStatus.disabled,
    },
    toolCount: (snap['toolCount'] as num?)?.toInt() ?? 0,
    error: snap['error'] as String?,
    failureKind: failureKind,
    command: str(config, 'command'),
    args: config['args'] is List
        ? (config['args'] as List).join(' ')
        : str(config, 'args'),
    url: str(config, 'url'),
    enabled: enabled,
    // Reference canEdit: only zcode-source servers open the form.
    editable: str(server, 'source') != 'agents',
  );
}
