import 'package:flutter/foundation.dart';
import 'usage_budget.dart';
export 'usage_budget.dart';
import 'db_profile.dart';
import 'execution_profile.dart';
export 'db_profile.dart';
export 'execution_profile.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

enum SettingsLocalePref { system, en, ar }

enum SettingsThemeMode { system, dark, zaiLight }

enum InterfaceMode { coding, office }

enum ToolSearchMode { auto, local, off }

enum InteractionBehavior { queue, guide }

/// Reference ReevPowerSettingsSection: powerMode defaults to balanced and the
/// reply-completion notification defaults to on (both readLocal fallbacks).
enum PowerMode { balanced, performance, saver }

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
    this.rawConfig = const {},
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

  /// The raw hub config map, unmodified. The edit form preloads through
  /// mcpFormFromConfig and mcpFormConfig merges over it, so keys the form
  /// does not show (headers, oauth, env, unknown extras) survive a save.
  final Map rawConfig;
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
    this.pluginId = '',
    this.pluginName = '',
    this.shadowedScopes = const [],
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

  /// Owning plugin on plugin-scope rows (hub skill-registry sends both
  /// keys on every row, JSON null elsewhere): the skills lane groups
  /// plugin rows by these. Empty when absent.
  final String pluginId;
  final String pluginName;

  /// Scopes whose copy of this skill lost the dedupe (hub sends
  /// `shadowedScopes` on the winning row). Empty means no shadowed copy, so
  /// the page shows one row and one switch instead of two.
  final List<String> shadowedScopes;

  /// a | b (bundle classification).
  final String skillClass;

  /// Ships in the builtin bundle: no delete action (reference: plugin-scope
  /// rows have no delete; the bundle is managed by the app, not the user).
  final bool builtIn;

  SkillItem copyWith({bool? enabled, String? pluginId, String? pluginName}) =>
      SkillItem(
        name: name,
        id: id,
        description: description,
        scope: scope,
        enabled: enabled ?? this.enabled,
        version: version,
        author: author,
        installPath: installPath,
        installState: installState,
        pluginId: pluginId ?? this.pluginId,
        pluginName: pluginName ?? this.pluginName,
        skillClass: skillClass,
        builtIn: builtIn,
      );
}

class CommandItem {
  const CommandItem({
    required this.name,
    this.description,
    this.scopeIsWorkspace = false,
    this.argumentHint = '',
    this.prompt = '',
    this.enabled = true,
    this.filePath = '',
    this.scope = 'user',
    this.pluginName,
    this.editable = true,
  });
  final String name;
  final String? description;
  final bool scopeIsWorkspace;

  /// Reference CommandCard: the hint renders next to the /name.
  final String argumentHint;

  /// Slash-command body (the .md file's prompt). The form requires it and
  /// the hub's write/updateCommandFile persists it - dropping it here is
  /// what used to make a saved command lose its prompt.
  final String prompt;

  /// Reference CommandCard row switch (commands/setCommandEnabled).
  final bool enabled;

  /// Hub file path; deleteCommandFile and setCommandEnabled address the
  /// command by it.
  final String filePath;

  /// user | workspace | plugin | skill | runtime (commands/listAll groups).
  final String scope;

  /// Plugin group label for plugin-scope rows.
  final String? pluginName;

  /// Reference isEditableUserCommand: only zcode-source user/workspace
  /// commands open the form; plugin, skill, runtime and imported
  /// (source "agents") rows are read-only.
  final bool editable;

  CommandItem copyWith({bool? enabled}) => CommandItem(
    name: name,
    description: description,
    scopeIsWorkspace: scopeIsWorkspace,
    argumentHint: argumentHint,
    prompt: prompt,
    enabled: enabled ?? this.enabled,
    filePath: filePath,
    scope: scope,
    pluginName: pluginName,
    editable: editable,
  );
}

class HookItem {
  const HookItem({
    required this.event,
    required this.command,
    this.scopeIsWorkspace = false,
    this.matcher = '',
    this.type = 'process',
    this.args = const [],
    this.shell = '',
    this.runAsync = false,
    this.timeout,
    this.statusMessage = '',
    this.custom,
    this.enabled = true,
    this.raw = const {},
  });
  final String event;
  final String command;
  final bool scopeIsWorkspace;

  /// Tool/glob matcher (reference HookForm; empty = all).
  final String matcher;

  /// process | command (reference HookType). Process runs with [args];
  /// command runs through [shell] and may run [runAsync].
  final String type;
  final List<String> args;

  /// Shell override for command-type hooks. The reference also allows the
  /// legacy boolean `shell: true`; that form is preserved through [raw],
  /// never edited here.
  final String shell;
  final bool runAsync;

  /// Seconds; null falls back to the reference default (60) on save.
  final int? timeout;
  final String statusMessage;

  /// Reference custom JSON object (advanced).
  final Map<String, Object?>? custom;

  /// Reference HooksList row switch. The hub persists the whole list
  /// (saveHooks), so toggling re-saves the list with this flipped.
  final bool enabled;

  /// The exact hub row this hook was loaded from. Save starts from it and
  /// overlays edited fields, so keys the form does not show survive the
  /// round-trip.
  final Map<String, Object?> raw;

  HookItem copyWith({
    String? event,
    String? command,
    bool? scopeIsWorkspace,
    String? matcher,
    String? type,
    List<String>? args,
    String? shell,
    bool? runAsync,
    int? timeout,
    String? statusMessage,
    Map<String, Object?>? custom,
    bool? enabled,
    Map<String, Object?>? raw,
  }) => HookItem(
    event: event ?? this.event,
    command: command ?? this.command,
    scopeIsWorkspace: scopeIsWorkspace ?? this.scopeIsWorkspace,
    matcher: matcher ?? this.matcher,
    type: type ?? this.type,
    args: args ?? this.args,
    shell: shell ?? this.shell,
    runAsync: runAsync ?? this.runAsync,
    timeout: timeout ?? this.timeout,
    statusMessage: statusMessage ?? this.statusMessage,
    custom: custom ?? this.custom,
    enabled: enabled ?? this.enabled,
    raw: raw ?? this.raw,
  );
}

/// One workspace hook declaration's trust state (hub hooks channel
/// workspaceStatus / trust / revokeTrust, rpc.rs:667-675): a workspace
/// hook's switch stays locked until its declaration digest is trusted.
class HookTrustItem {
  const HookTrustItem({
    required this.digest,
    this.trusted = false,
    this.event = '',
    this.command = '',
  });

  /// hookDeclarationDigest the trust commands address.
  final String digest;
  final bool trusted;
  final String event, command;
}

/// Live macOS permission state for computer use (reference
/// cuaPermissionService). The permission group renders only from this
/// list and stays hidden while it is empty - never a hardcoded status.
class CuaPermissionItem {
  const CuaPermissionItem({
    required this.id,
    required this.name,
    required this.purpose,
    this.granted,
  });

  /// accessibility | screenRecording.
  final String id;
  final String name, purpose;

  /// null = unknown (probe pending).
  final bool? granted;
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
    this.listing,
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

  /// Store listing carried by plugins/overview installedPlugins when the
  /// marketplace entry still exists (icon, display name, author, links).
  final PluginStoreListing? listing;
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

/// One plugin's store listing, from plugins/overview `listing`
/// (reev-extensions plugins_agent.rs `listing()`): publisherType, displayName,
/// icon, category, homepage, privacyPolicy, termsOfService, heroImage, author,
/// authorUrl, displayName_i18n, description_i18n, examplePrompts,
/// requiresPaidPlan. Absent when the marketplace entry declares none of it.
///
/// Every URL here is third-party data. They are handed to the reader only
/// through the `*Url` getters, which return '' unless the value is https: a
/// store page that loads an http image, opens a `javascript:` intent or reads a
/// `file:` path is trusting whatever the marketplace author typed.
class PluginStoreListing {
  const PluginStoreListing({
    this.publisherType = '',
    this.displayName = '',
    this.icon = '',
    this.category = '',
    this.homepage = '',
    this.privacyPolicy = '',
    this.termsOfService = '',
    this.heroImage = '',
    this.author = '',
    this.examplePrompts = const [],
    this.displayNameI18n = const {},
    this.descriptionI18n = const {},
    this.requiresPaidPlan = false,
  });

  /// official | community | '' (the backend forwards only those two).
  final String publisherType;
  final String displayName;
  final String icon;
  final String category;
  final String homepage;
  final String privacyPolicy;
  final String termsOfService;
  final String heroImage;
  final String author;
  final List<String> examplePrompts;
  final Map<String, String> displayNameI18n;
  final Map<String, String> descriptionI18n;

  /// "This plugin works better with a paid plan" - a usage condition, not a
  /// price tag and not an install gate (reference PluginStoreCard:65).
  final bool requiresPaidPlan;

  bool get isCommunity => publisherType == 'community';

  String get iconUrl => _https(icon);
  String get heroImageUrl => _https(heroImage);
  String get homepageUrl => _https(homepage);
  String get privacyPolicyUrl => _https(privacyPolicy);
  String get termsOfServiceUrl => _https(termsOfService);

  static String _https(String v) => v.startsWith('https://') ? v : '';
}

/// Shared mapping. Null when the entry carries no listing fields at all, so
/// "no listing" and "a listing with nothing in it" stay the same fact.
PluginStoreListing? pluginStoreListingFrom(Object? raw) {
  if (raw is! Map) return null;
  String str(String k) => '${raw[k] ?? ''}'.trim();
  Map<String, String> strs(String k) {
    final v = raw[k];
    if (v is! Map) return const {};
    return {
      for (final e in v.entries)
        if (e.value is String && '${e.value}'.isNotEmpty) '${e.key}': '${e.value}',
    };
  }

  final prompts = [
    for (final p in (raw['examplePrompts'] as List? ?? const []))
      if (p is String && p.trim().isNotEmpty) p.trim(),
  ];
  final l = PluginStoreListing(
    publisherType: str('publisherType'),
    displayName: str('displayName'),
    icon: str('icon'),
    category: str('category'),
    homepage: str('homepage'),
    privacyPolicy: str('privacyPolicy'),
    termsOfService: str('termsOfService'),
    heroImage: str('heroImage'),
    author: str('author'),
    examplePrompts: prompts,
    displayNameI18n: strs('displayNameI18n'),
    descriptionI18n: strs('descriptionI18n'),
    requiresPaidPlan: raw['requiresPaidPlan'] == true,
  );
  final empty = l.publisherType.isEmpty &&
      l.displayName.isEmpty &&
      l.icon.isEmpty &&
      l.category.isEmpty &&
      l.homepage.isEmpty &&
      l.privacyPolicy.isEmpty &&
      l.termsOfService.isEmpty &&
      l.heroImage.isEmpty &&
      l.author.isEmpty &&
      l.examplePrompts.isEmpty &&
      l.displayNameI18n.isEmpty &&
      l.descriptionI18n.isEmpty &&
      !l.requiresPaidPlan;
  return empty ? null : l;
}

/// Picks the reader's language out of a listing's i18n map, falling back to
/// [base]. Exact tag first ("ar-EG"), then the language ("ar"): a marketplace
/// that translates Arabic but not ar-EG should still be read in Arabic.
String resolveLocalizedText(
  String locale,
  String base,
  Map<String, String> i18n,
) {
  if (i18n.isEmpty) return base;
  final exact = i18n[locale];
  if (exact != null && exact.isNotEmpty) return exact;
  final language = locale.split('-').first;
  for (final e in i18n.entries) {
    if (e.key.split('-').first == language && e.value.isNotEmpty) return e.value;
  }
  return base;
}

/// One store entry: the catalog row (plugins/overview availablePlugins) joined
/// with the install record of the same id, which is where the enable state, the
/// installed version and the update status come from.
class StorePluginItem {
  const StorePluginItem({
    required this.name,
    required this.marketplace,
    this.description,
    this.version = '',
    this.installed = false,
    this.enabled = true,
    this.updateTo,
    this.updateStatus = 'none',
    this.installedAt = '',
    this.orphaned = false,
    this.listing,
  });
  final String name;
  final String marketplace;
  final String? description;

  /// Installed version when there is one, otherwise the catalog version.
  final String version;
  final bool installed;
  final bool enabled;

  /// Version the marketplace offers when it differs from the installed one.
  final String? updateTo;

  /// none | update-available (plugins/overview installedPlugins).
  final String updateStatus;
  final String installedAt;

  /// Installed, but its marketplace is gone from the source list: still
  /// usable, and it can never be updated again (reference PluginStoreCard:357).
  final bool orphaned;
  final PluginStoreListing? listing;

  String get id => '$name@$marketplace';

  /// Listing display name when the marketplace declares one, else the id's
  /// plugin name.
  String get displayName {
    final l = listing?.displayName ?? '';
    return l.isEmpty ? name : l;
  }

  /// The reference's canUpdatePluginItem: an orphaned install keeps whatever
  /// update status its source last reported, and offering an update from a
  /// source that no longer exists is a button that cannot work.
  bool get hasUpdate => !orphaned && updateStatus == 'update-available';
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
    listing: pluginStoreListingFrom(e['listing']),
  );
}

/// Joins the three overview lists into the one view the store draws
/// (reference buildStoreItems, pluginStoreListing.ts:262). A catalog entry
/// takes its install state from installedPlugins; an installed plugin the
/// catalog no longer lists stays visible and is [StorePluginItem.orphaned] only
/// when its marketplace is gone from the source list too - a marketplace that
/// is merely stale is not a missing source, and marking it missing would tell
/// the reader their plugin cannot update when it can.
List<StorePluginItem> buildStoreItems({
  required List<StorePluginItem> available,
  required List<PluginItem> installed,
  required List<PluginMarketplaceItem> marketplaces,
  bool marketplaceAvailabilityKnown = true,
}) {
  final byId = <String, PluginItem>{
    for (final i in installed)
      if ((i.id ?? '').isNotEmpty) i.id!: i,
  };
  final marketplaceIds = {for (final m in marketplaces) m.id};
  final seen = <String>{};
  final out = <StorePluginItem>[];
  for (final a in available) {
    final meta = byId[a.id];
    seen.add(a.id);
    out.add(
      StorePluginItem(
        name: a.name,
        marketplace: a.marketplace,
        description: (a.description ?? '').isNotEmpty
            ? a.description
            : meta?.description,
        version: (meta?.version ?? '').isNotEmpty ? meta!.version : a.version,
        installed: meta != null || a.installed,
        enabled: meta?.enabled ?? true,
        updateTo: meta?.updateTo,
        updateStatus: (meta?.updateTo ?? '').isNotEmpty
            ? 'update-available'
            : 'none',
        installedAt: meta?.installedAt ?? '',
        listing: a.listing ?? meta?.listing,
      ),
    );
  }
  for (final i in installed) {
    final id = i.id ?? '';
    if (id.isEmpty || seen.contains(id)) continue;
    out.add(
      StorePluginItem(
        name: i.name,
        marketplace: i.marketplace,
        description: i.description,
        version: i.version,
        installed: true,
        enabled: i.enabled,
        updateTo: i.updateTo,
        updateStatus: (i.updateTo ?? '').isNotEmpty
            ? 'update-available'
            : 'none',
        installedAt: i.installedAt,
        orphaned:
            marketplaceAvailabilityKnown && !marketplaceIds.contains(i.marketplace),
        listing: i.listing,
      ),
    );
  }
  return out;
}

/// One plugin awaiting executable review, from host/plugin-review/pending
/// (rpc.rs PluginReviewSvc: {id, executable: {hooks, mcpServers, scripts}}).
/// A plugin's hooks, MCP servers and scripts stay off until the user allows
/// that kind, so this is what the review surface lists before anything runs.
class PluginReviewItem {
  const PluginReviewItem({
    required this.id,
    this.hooks = false,
    this.mcpServers = const [],
    this.scripts = const [],
  });
  final String id;
  final bool hooks;
  final List<String> mcpServers;
  final List<String> scripts;

  String get name => id.split('@').first;

  /// The kinds this plugin ships, in the order the review surface shows them.
  List<String> get kinds => [
    if (hooks) 'hooks',
    if (mcpServers.isNotEmpty) 'mcp',
    if (scripts.isNotEmpty) 'scripts',
  ];
}

/// Shared mapping (app glue screens/settings_screen.dart calls this).
PluginReviewItem pluginReviewItemFromPending(Map e) {
  final exec = e['executable'] is Map ? e['executable'] as Map : const {};
  List<String> strs(String k) => [for (final v in (exec[k] as List? ?? const [])) '$v'];
  return PluginReviewItem(
    id: '${e['id'] ?? ''}',
    hooks: exec['hooks'] == true,
    mcpServers: strs('mcpServers'),
    scripts: strs('scripts'),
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
    this.description = '',
    this.pluginCount = 0,
    this.official = false,
    this.refreshFailed = false,
    this.lastUpdated = '',
    this.featured = const [],
  });
  final String id;
  final String name;
  final String source;
  final String description;
  final int pluginCount;
  final bool official;
  final bool refreshFailed;

  /// ISO timestamp of the last successful refresh; '' when never refreshed.
  /// The personal segment orders its groups by it, newest first, so a source
  /// the user just added is the one they see at the top.
  final String lastUpdated;

  /// Plugin names the marketplace's manifest puts on the featured shelf, in
  /// the manifest's order (reference selectFeaturedItems).
  final List<String> featured;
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
    description: str('description'),
    pluginCount: e['pluginCount'] is int ? e['pluginCount'] as int : 0,
    official: e['isOfficial'] == true,
    refreshFailed: e['refreshFailure'] != null,
    lastUpdated: str('lastUpdated'),
    featured: [
      for (final f in (e['featured'] as List? ?? const []))
        if (f is String && f.trim().isNotEmpty) f,
    ],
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
    listing: pluginStoreListingFrom(e['listing']),
  );
}

/// One row of plugins/overview `diagnostics` (reev-extensions plugins_agent.rs
/// :318 and its per-plugin entries at :510/:524/:695): {code, message,
/// severity, pluginId}. The message is the host's sentence, paths and all, and
/// is shown verbatim - rewording it would lose the one detail a reader needs.
class PluginDiagnosticItem {
  const PluginDiagnosticItem({
    required this.pluginId,
    required this.code,
    required this.message,
    required this.severity,
  });
  final String pluginId;
  final String code;
  final String message;
  final String severity;
}

/// A diagnostic without a plugin or a message cannot be placed on a page, so it
/// is dropped rather than rendered as an empty row.
PluginDiagnosticItem? pluginDiagnosticFromOverview(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  final pluginId = str('pluginId');
  final message = str('message');
  if (pluginId.isEmpty || message.isEmpty) return null;
  return PluginDiagnosticItem(
    pluginId: pluginId,
    code: str('code'),
    message: message,
    severity: str('severity'),
  );
}

List<PluginDiagnosticItem> pluginDiagnosticsFromOverview(List rows) {
  final out = <PluginDiagnosticItem>[];
  for (final e in rows) {
    if (e is! Map) continue;
    final d = pluginDiagnosticFromOverview(e);
    if (d != null) out.add(d);
  }
  return out;
}

/// One component a plugin ships, as plugins/describe reports it: the name it is addressed by and, when
/// the host could read one, its description.
class PluginComponentItem {
  const PluginComponentItem({required this.name, this.description});
  final String name;
  final String? description;
}

/// One kind of component a plugin ships, from plugins/describe `componentGroups`:
/// {kind, count, items:[{name, description}]}.
///
/// A kind the plugin does not ship is ABSENT from the list rather than present with a zero count:
/// "no hooks" and "hooks we could not report" are different facts and the card must not draw them the
/// same way.
class PluginComponentGroup {
  const PluginComponentGroup({
    required this.kind,
    required this.count,
    required this.items,
  });
  final String kind;
  final int count;
  final List<PluginComponentItem> items;
}

/// The order the reference draws component kinds in (pluginManagedResourceGroups.ts:22-28 @82a618d4), so the
/// card reads the same way on every plugin instead of following the host's emission order.
const componentKindOrder = ['agent', 'command', 'skill', 'hook', 'mcp'];

/// Maps a plugins/describe `componentGroups` array to the card's rows the way the reference maps it
/// (describeResultToDisplayGroups / buildInstalledPluginDisplayGroups): a group with no items is
/// dropped, the count is the number of items the host actually listed, and known kinds come out in
/// [componentKindOrder]. A kind the reference does not order is kept after the known ones under its
/// own word rather than folded into a neighbour or dropped.
List<PluginComponentGroup> pluginComponentGroupsFromDescribe(Object? raw) {
  if (raw is! List) return const [];
  final byKind = <String, PluginComponentGroup>{};
  for (final e in raw) {
    if (e is! Map) continue;
    final kind = '${e['kind'] ?? ''}';
    if (kind.isEmpty) continue;
    final items = <PluginComponentItem>[];
    final rawItems = e['items'];
    if (rawItems is List) {
      for (final it in rawItems) {
        if (it is! Map) continue;
        final name = '${it['name'] ?? ''}';
        if (name.isEmpty) continue;
        final d = '${it['description'] ?? ''}';
        items.add(
          PluginComponentItem(name: name, description: d.isEmpty ? null : d),
        );
      }
    }
    if (items.isEmpty) continue;
    byKind[kind] = PluginComponentGroup(
      kind: kind,
      count: items.length,
      items: items,
    );
  }
  final ordered = <PluginComponentGroup?>[
    for (final k in componentKindOrder) byKind.remove(k),
    ...byKind.values,
  ];
  return [for (final g in ordered) if (g != null) g];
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
    this.levelMap = const {},
  });
  final String providerId, providerName, modelId, label;
  final List<({String value, String label})> levels;
  final String? defaultLevel;

  /// Wire level -> display level from config.optionSpecs.reasoningLevel.map
  /// ("low=minimal"); empty when the model has none.
  final Map<String, String> levelMap;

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
    this.supportsJsonSchemaOutput = false,
    this.supportsNativeWebSearch = false,
    this.supportsMidConversationSystem = false,
    this.useRecommendedConfig = true,
    this.inherited,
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

  /// What the model can do beyond text in and text out, declared rather than
  /// assumed (reference ProviderModelMetadataFields.tsx capability options,
  /// stored as config.properties.*; the hub accepts all three in
  /// MODEL_CONFIG_KEYS and writes them into properties).
  ///
  /// Structured output: the provider honours a JSON schema on the response.
  final bool supportsJsonSchemaOutput;

  /// The provider runs its own web search inside the turn.
  final bool supportsNativeWebSearch;

  /// A system message may arrive after the conversation has started.
  final bool supportsMidConversationSystem;

  /// Whether this model follows the recommended configuration (host row
  /// `useRecommendedConfig`). False means every field here is the user's own and
  /// nothing is refilled from a recommendation.
  final bool useRecommendedConfig;

  /// The recommendation this model identity inherits (host row
  /// `inheritedConfig`), or null when the host has no baseline for it - a
  /// sign-in account provider, or a model id the engine does not know. It is a
  /// fact about the model, not about [useRecommendedConfig]: the baseline is
  /// always reported, the flag says whether it is applied.
  final ProviderModelMeta? inherited;

  ProviderModelMeta copyWith({
    int? contextWindow,
    int? maxOutputTokens,
    bool? enabled,
    Set<String>? inputModalities,
    List<String>? reasoningLevels,
    String? reasoningMapping,
    bool? supportsJsonSchemaOutput,
    bool? supportsNativeWebSearch,
    bool? supportsMidConversationSystem,
    bool? useRecommendedConfig,
    ProviderModelMeta? inherited,
  }) => ProviderModelMeta(
    contextWindow: contextWindow ?? this.contextWindow,
    maxOutputTokens: maxOutputTokens ?? this.maxOutputTokens,
    enabled: enabled ?? this.enabled,
    inputModalities: inputModalities ?? this.inputModalities,
    reasoningLevels: reasoningLevels ?? this.reasoningLevels,
    reasoningMapping: reasoningMapping ?? this.reasoningMapping,
    supportsJsonSchemaOutput:
        supportsJsonSchemaOutput ?? this.supportsJsonSchemaOutput,
    supportsNativeWebSearch:
        supportsNativeWebSearch ?? this.supportsNativeWebSearch,
    supportsMidConversationSystem:
        supportsMidConversationSystem ?? this.supportsMidConversationSystem,
    useRecommendedConfig: useRecommendedConfig ?? this.useRecommendedConfig,
    inherited: inherited ?? this.inherited,
  );
}

/// Answer to `provider-settings.resolveModelConfig`: the recommendation for one
/// model identity and whether the model follows it. Both come from the host, so
/// the editor never reports a recommendation it has not read.
class ProviderModelResolution {
  const ProviderModelResolution({
    this.inherited,
    this.useRecommendedConfig = true,
  });
  final ProviderModelMeta? inherited;
  final bool useRecommendedConfig;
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
    this.maxOutputTokens,
    this.inputModalities = const [],
    this.inputLabel = '',
    this.outputLabel = '',
  });
  final String id;
  final int? contextWindow;
  final int? maxOutputTokens;

  /// Canonical input modality tokens (text/image/video/audio/pdf) exactly as
  /// the provider declared them; empty when it declared none.
  final List<String> inputModalities;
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
    this.audioTranscription = false,
    this.account,
    this.discovery,
  });
  final String id;
  final String name;
  final ProviderStatus status;
  final List<String> models;
  final String baseUrl;

  /// Wire api type: openai-chat-completions | openai-responses |
  /// anthropic-messages (legacy fixtures carry a display name).
  final String apiFormat;

  /// google-liveapi only: api.audioTranscription (default off).
  final bool audioTranscription;
  final bool builtIn;
  final bool apiKeySet;

  /// modelId -> display name (only models that have one).
  final Map<String, String> modelLabels;

  /// Provider-level enable toggle (reference: enable/disable provider).
  final bool enabled;

  /// modelId -> per-model metadata (context window, modalities, ...).
  final Map<String, ProviderModelMeta> modelMeta;

  /// Subscription-account state (a host account row); null for a provider
  /// configured with a base URL and key.
  final ProviderAccount? account;

  /// Provider-level discovery outcome (`config.discovery`); null when
  /// discovery has not run for this provider yet.
  final ProviderDiscovery? discovery;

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
    audioTranscription: audioTranscription,
    account: account,
    discovery: discovery,
  );

  ProviderItem copyWith({
    String? name,
    ProviderStatus? status,
    String? baseUrl,
    String? apiFormat,
    bool? audioTranscription,
    bool? apiKeySet,
    bool? enabled,
    Map<String, String>? modelLabels,
    Map<String, ProviderModelMeta>? modelMeta,
    ProviderAccount? account,
    ProviderDiscovery? discovery,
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
    audioTranscription: audioTranscription ?? this.audioTranscription,
    account: account ?? this.account,
    discovery: discovery ?? this.discovery,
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
    this.audioTranscription = false,
  });
  final String name, baseUrl, apiKey, apiFormat, modelId;

  /// Written to api.audioTranscription for google-liveapi only.
  final bool audioTranscription;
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

/// One model's share of the store's all-time tokens (groupBy "model").
class UsageModelRow {
  const UsageModelRow({
    required this.key,
    required this.tokens,
    required this.calls,
    this.inputTokens = 0,
    this.outputTokens = 0,
    this.cacheReadTokens = 0,
    this.cacheCreationTokens = 0,
    this.share = 0,
  });

  /// The store's group key, `provider/model`.
  final String key;
  final int tokens;
  final int calls;
  final int inputTokens;
  final int outputTokens;
  final int cacheReadTokens;
  final int cacheCreationTokens;

  /// This row's share of all mapped tokens, 0..1 (0 when the store sent none).
  final double share;

  /// Input tokens that missed the cache (input minus cache reads, floored).
  int get uncachedInput {
    final v = inputTokens - cacheReadTokens;
    return v < 0 ? 0 : v;
  }

  /// The model part of `provider/model`; [unknown] for an empty key.
  String label(String unknown) {
    final i = key.indexOf('/');
    final m = i >= 0 ? key.substring(i + 1) : key;
    return m.isEmpty ? unknown : m;
  }
}

/// One session from the store's ranked `topSessions` list, with its reasons.
class UsageTopSession {
  const UsageTopSession({
    required this.sessionId,
    required this.tokens,
    required this.calls,
    required this.why,
    this.costUsd,
  });
  final String sessionId;
  final int tokens;
  final int calls;

  /// The store's own reason strings (`usage.rs`); shown as sent when unknown.
  final List<String> why;
  final double? costUsd;
}

class UsageSnapshot {
  const UsageSnapshot({
    required this.totalTokens,
    required this.peakTokens,
    required this.currentStreak,
    required this.longestStreak,
    required this.cacheHitRate,
    required this.daily,
    this.costUsd,
    this.costEstimated = false,
    this.unpricedCalls = 0,
    this.calls = 0,
    this.activeDays = 0,
    this.models = const [],
    this.otherModels,
    this.topSessions = const [],
    this.fetchedAt,
  });
  final int totalTokens;
  final int peakTokens;
  final int currentStreak;
  final int longestStreak;
  /// Ratio 0..1, or null when the store did not report one. Null is not zero:
  /// a session with no cache usage reported has no hit rate to show.
  final double? cacheHitRate;

  /// daily token counts, oldest first
  final List<int> daily;

  /// All-time cost in USD (sum of the day rows' costUsd). null when the
  /// store sent no cost field at all; never a guessed 0.
  final double? costUsd;

  /// The store marked the cost as an estimate (price table, not a bill).
  final bool costEstimated;

  /// Calls the store could not price; the cost excludes them.
  final int unpricedCalls;

  /// Model calls recorded over the mapped days (`total.calls`).
  final int calls;

  /// Days with at least one call, over the mapped window.
  final int activeDays;

  /// Per-model all-time rows, largest first, capped at [usageModelRowCap].
  final List<UsageModelRow> models;

  /// The models past the cap, summed; null when every model is listed.
  final UsageModelRow? otherModels;

  /// The store's ranked sessions (at most 5) with its own reasons.
  final List<UsageTopSession> topSessions;

  /// When this snapshot was read from the hub (page shows it as-is).
  final DateTime? fetchedAt;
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

/// One usage window of a subscription account (session or weekly).
class ProviderUsageWindow {
  const ProviderUsageWindow({
    required this.remainingPercent,
    this.resetAt,
  });

  /// 0..100 exactly as the host reports it. Never computed here.
  final double remainingPercent;
  final DateTime? resetAt;
}

/// Subscription-account state of a provider row. [usageLoaded] is false while
/// the host has no successful usage read: the card then says so, it never
/// shows a zero. A null window means the payload had no such window.
class ProviderAccount {
  const ProviderAccount({
    this.signedIn = false,
    this.email = '',
    this.planUsageGranted,
    this.usageLoaded = false,
    this.plan,
    this.fetchedAt,
    this.session,
    this.weekly,
  });
  final bool signedIn;
  final String email;
  final bool? planUsageGranted;
  final bool usageLoaded;

  /// Plan name as the host reports it ("plus"); null when omitted.
  final String? plan;

  /// When the host made this read (its own clock, ms since the epoch). Null
  /// when the host did not say, and the card then treats the numbers as
  /// timeless rather than guessing an age for them.
  final DateTime? fetchedAt;
  final ProviderUsageWindow? session;
  final ProviderUsageWindow? weekly;
}

/// Provider-level discovery outcome, host `config.discovery`
/// (`{state, code, message}`). [code] is mapped to a catalog line and the
/// host's own message is never rendered. The host clears the field once a
/// fetch succeeds, so an absent value means discovery has not run.
class ProviderDiscovery {
  const ProviderDiscovery({required this.failed, this.code = ''});
  final bool failed;
  final String code;
}

/// Appearance > Code size, in px. This is the one place the number lives: the
/// controller's default, the app-wide mirror the code viewer and the diff read,
/// and the slider's range all come from here. The numbers are the reference's:
/// DEFAULT_CODE_PREVIEW_SETTINGS (packages/ui/src/lib/codePreviewSettings.ts:
/// 18-24) is 12 px, clamped to 12-20 (store/index.ts:104-107, :316-319). Ours
/// had drifted from it in both the default (13) and the range (11-18).
const double kCodeFontSizeDefault = 12;
const double kCodeFontSizeMin = 12;
const double kCodeFontSizeMax = 20;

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
    this.codeFontSize = kCodeFontSizeDefault,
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
    this.powerMode = PowerMode.balanced,
    this.powerTurnNotifications = true,
    this.askAutoResolve = false,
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
    this.hooksEnabled = true,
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

  PowerMode powerMode;
  bool powerTurnNotifications;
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

  /// Master hooks switch (hub hooks/loadHooks `hooksEnabled`, legacy
  /// disableAllHooks inverted). Read from the hub and carried here, but no
  /// section renders it and no glue sets it yet: this is state the hooks page
  /// still needs, not a control that exists. The switch lands with its renderer.
  bool hooksEnabled;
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

  /// Same load-state treatment for the remaining hub-backed lists (second
  /// pass after skills): the app glue maps each provider through
  /// loadStateOf so the sections can render connecting / loading /
  /// error + retry instead of a misleading empty list.
  LoadState subagentDefsLoad = const LoadState(LoadPhase.connecting);
  LoadState providersListLoad = const LoadState(LoadPhase.connecting);
  LoadState mcpServersLoad = const LoadState(LoadPhase.connecting);
  LoadState mcpPendingPinsLoad = const LoadState(LoadPhase.connecting);
  LoadState pluginsListLoad = const LoadState(LoadPhase.connecting);
  LoadState storePluginsListLoad = const LoadState(LoadPhase.connecting);
  LoadState pluginMarketplacesLoad = const LoadState(LoadPhase.connecting);

  /// Commands / hooks / workspace hook-trust load states (resources_hub
  /// commandsListProvider / hooksListProvider / hookTrustProvider). Same
  /// reason as the seven above: a list that renders only the loaded value
  /// can only show empty, and empty is indistinguishable from failed.
  LoadState commandsLoad = const LoadState(LoadPhase.connecting);
  LoadState hooksLoad = const LoadState(LoadPhase.connecting);
  LoadState hookTrustLoad = const LoadState(LoadPhase.connecting);
  LoadState usageLoad = const LoadState(LoadPhase.connecting);
  List<CommandItem> commands;
  List<HookItem> hooks;
  List<PluginItem> plugins;

  /// plugins/overview `diagnostics`: the host's own warnings, each naming the
  /// plugin it is about. Rendered in that plugin's detail - a warning that
  /// exists in the data and appears nowhere on screen is the failure the
  /// reference fixed with the same section (InstalledPluginManagement.tsx:133-137 @82a618d4).
  List<PluginDiagnosticItem> pluginDiagnostics = const [];
  List<SubagentItem> subagents;
  List<ProviderItem> providers;
  List<MemoryFileItem> memoryFiles;
  UsageSnapshot? usage;

  /// Spending budget (budget.get). null = not loaded or channel missing.
  UsageBudget? budget;
  LoadState budgetLoad = const LoadState(LoadPhase.connecting);

  /// Budget hooks (app layer). Each returns an error text or null. Without
  /// a hook the matching control is hidden. [onBudgetSet] null limit removes
  /// the limit.
  Future<String?> Function(double? limitUsd)? onBudgetSet;
  Future<BudgetApproveResult> Function()? onBudgetApprove;
  List<ArchivedSession> archived;
  List<ShortcutItem> shortcuts;
  String? userName;
  String appVersion;

  /// Remote Database (2P Mode) profile (hub host/db-profile). The section
  /// renders only while `dbProfile.availability.visible`. Hooks return an
  /// error text or null; save returns the fresh bundle.
  DbProfileBundle? dbProfile;

  /// Load state of the fetch above. Kept beside the bundle because a failed
  /// fetch and "nothing saved yet" are different things: an error has to be
  /// said out loud, while a successful empty bundle renders the form the
  /// reference shows on first run. A null bundle with no error means this
  /// platform has no profile channel at all, and the section stays out.
  LoadState dbProfileLoad = const LoadState(LoadPhase.connecting);
  Future<({String? error, DbProfileBundle? bundle})> Function(
    DbProfileDraft draft,
  )? onDbProfileSave;
  Future<({String? error, DbLastTest? test})> Function(DbProfileDraft draft)?
      onDbProfileTest;
  Future<String?> Function()? onDbProfileClear;

  /// Execution environment (host/execution-profile). Null until the hub
  /// bundle loads, which is what keeps the section off the page on a build
  /// whose hub has no such channel.
  ExecutionProfileBundle? execProfile;
  Future<({String? error, ExecutionProfileBundle? bundle})> Function(
    ExecutionProfileDraft draft,
  )? onExecutionProfileSave;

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

  /// Remote skill sync. The reference's skills remote sync is the remote workspace feature's skill
  /// sync, not a general one: it exists only for a session on an ssh or wsl target. Every value here
  /// is null (or true for the source flag) on a phone-only client, so the button is absent rather
  /// than present and failing on tap - see skillsRemoteSyncHiddenReason.
  String? skillsRemoteSessionId;
  String? skillsRemoteTargetKind;
  String? skillsRemoteClientMode;
  bool skillsRemoteHasLocalSource = true;
  void Function()? onSkillsRemoteSync;

  /// Subagent definitions (app layer, host/subagents). Save gets the item
  /// being edited (null = create); each returns an error text or null, and
  /// the app reloads [subagents] afterwards. Without a hook the Add entry is
  /// hidden and edits stay local.
  Future<String?> Function(SubagentItem? editing, SubagentItem next)?
  onSubagentSave;
  Future<String?> Function(SubagentItem item)? onSubagentDelete;

  /// Returns an error text, or null on success. On an error the page puts
  /// the switch back and shows the text.
  Future<String?> Function(SubagentItem item, bool enabled)? onSubagentToggle;

  /// Live list state (app layer): first load in flight with nothing to show,
  /// and the last load or action error. [onSubagentsRefresh] reloads.
  bool subagentsLoading = false;
  String? subagentsError;
  Future<void> Function()? onSubagentsRefresh;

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

  /// Sign out of the subscription account behind a provider row. Returns an
  /// error text, or null on success. Null hides the action.
  Future<String?> Function()? onAccountSignOut;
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

  /// Connectivity test against the card's CURRENT (possibly unsaved) base URL,
  /// API format and key, for the Discover sheet's per-model Test. Preferred
  /// over [onModelTest] there when set.
  Future<String?> Function(
    String providerId,
    String modelId,
    ProviderDraft draft,
  )?
      onModelTestDraft;

  /// Persist model metadata (context window, modalities, reasoning).
  Future<String?> Function(
    String providerId,
    String modelId,
    ProviderModelMeta meta,
  )?
      onModelMetaSave;

  /// Partial model-config write: only the keys in [patch] are written, so a
  /// freshly discovered model never overwrites inherited values its row did
  /// not carry (onModelMetaSave overwrites all five keys).
  Future<String?> Function(
    String providerId,
    String modelId,
    Map<String, Object?> patch,
  )?
      onModelConfigPatch;

  /// Recommended configuration for a model identity (smart configuration).
  /// A round trip: the editor reports nothing as recommended until this answers,
  /// so the switch is never shown with a value nobody read. Null hides the
  /// switch entirely.
  Future<ProviderModelResolution?> Function(String providerId, String modelId)?
      onModelResolveConfig;

  /// Model discovery: returns the provider's model list, or null when the
  /// backend has no discovery for this provider.
  Future<List<DiscoveredModelItem>?> Function(String providerId)?
      onModelsDiscover;

  /// Remove the stored API key. Returns null on success, an error text
  /// otherwise. Null hides the action (nothing can clear a key).
  Future<String?> Function(String providerId, ProviderDraft draft)?
      onProviderRemoveKey;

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

  /// Delete one archived session for good. The app sends the same
  /// `deleteSession` command the sidebar's row menu sends (the hub purges the
  /// session's directory), so the two surfaces cannot disagree about what
  /// deleting a task means. Returns an error text or null. Null hides the menu
  /// entry: a destructive item with no route reads as done once it is tapped.
  Future<String?> Function(String id)? onArchivedDelete;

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

  /// Opens the MCP import dialog (mcp-sync listLocalUserMcpCandidates +
  /// importMcpServers). The set is the names already on screen, so a candidate
  /// the host would skip says so before it is picked instead of after.
  void Function(Set<String> existingNames)? onMcpImport;

  /// Withheld MCP tools (host/mcp-pins/pending). Approve releases them to
  /// the live runtime (host/mcp-pins/approveLive); names == null approves
  /// every pending tool of the server. Returns an error text or null.
  List<McpPendingPinItem> mcpPendingPins = const [];
  Future<String?> Function(String server, List<String>? names)?
      onMcpPinApprove;
  Future<void> Function()? onMcpPinsRefresh;

  /// Plugin rows (plugins/setEnabled, plugins/uninstall, plugins/update)
  /// plus the store entry. Toggle, uninstall and update return an error text
  /// or null on success: a refused toggle has to put the switch back and say
  /// why, and a void callback cannot carry either.
  Future<String?> Function(PluginItem item, bool enabled)? onPluginToggle;

  /// Store page: available plugins and marketplace sources from
  /// plugins/overview. Install adds to the installed list; marketplace
  /// add/remove/refresh return an error text or null.
  List<StorePluginItem> availablePlugins = const [];
  List<PluginMarketplaceItem> marketplaces = const [];
  Future<String?> Function(StorePluginItem item)? onPluginInstall;

  /// Store "Try now" and the example-prompt pills: start a new task that
  /// references [item] with [prompt] prefilled, empty prompt meaning the
  /// reference alone. The app glue builds the canonical mention - the settings
  /// package does not own the composer's link syntax - so this hands over the
  /// parts, not a rendered string. Null hides both affordances.
  Future<void> Function(StorePluginItem item, String prompt)? onPluginTry;
  Future<String?> Function(String source)? onMarketplaceAdd;
  Future<String?> Function(PluginMarketplaceItem item)? onMarketplaceRemove;
  Future<String?> Function(PluginMarketplaceItem item)? onMarketplaceRefresh;
  Future<void> Function()? onStoreRefresh;
  Future<String?> Function(PluginItem item)? onPluginUninstall;
  Future<String?> Function(PluginItem item)? onPluginUpdate;
  Future<void> Function()? onPluginsRefresh;

  /// Reads one installed plugin's component groups (plugins/describe) when its detail is opened. The
  /// overview carries no components, so this is a call per opened plugin rather than a disk walk on the
  /// list path. Throws on failure; the section keeps the host's text and offers nothing to tap.
  Future<List<PluginComponentGroup>> Function(String pluginId)? onPluginDescribe;

  /// Plugin review (host/plugin-review/pending|allow|approved): the executable
  /// components a plugin ships stay off until each kind is allowed. Pending is
  /// what still needs a decision; allowed maps plugin id to the kinds already on.
  List<PluginReviewItem> pluginReviewPending = const [];
  Map<String, Set<String>> pluginReviewAllowed = const {};
  Future<String?> Function(String pluginId, String kind, bool allow)? onPluginAllow;
  Future<void> Function()? onPluginReviewRefresh;

  /// Commands (app layer, hub commands channel: listAll / writeCommandFile
  /// / updateCommandFile / deleteCommandFile / setCommandEnabled). Save
  /// gets the item being edited (null = create) and returns an error text
  /// or null; the app reloads [commands] afterwards. Without hooks the
  /// section is read-only.
  Future<void> Function()? onCommandsRefresh;
  Future<String?> Function(CommandItem? editing, CommandItem next)?
  onCommandSave;
  Future<String?> Function(CommandItem item)? onCommandDelete;
  void Function(CommandItem item, bool enabled)? onCommandToggle;

  /// Hooks (app layer, hub hooks channel: loadHooks / saveHooks). Same
  /// contract as commands; toggle re-saves the whole list with the row
  /// flipped and returns an error text or null.
  Future<void> Function()? onHooksRefresh;
  Future<String?> Function(HookItem? editing, HookItem next)? onHookSave;
  Future<String?> Function(HookItem item)? onHookDelete;
  Future<String?> Function(HookItem item, bool enabled)? onHookToggle;

  /// Master hooks switch (legacy disableAllHooks, inverted).
  void Function(bool enabled)? onHooksEnabledToggle;

  /// Workspace hook trust (hub hooks workspaceStatus / trust /
  /// revokeTrust). Empty list hides the trust notice.
  List<HookTrustItem> workspaceHookTrust = const [];
  Future<void> Function()? onHookTrustRefresh;
  Future<String?> Function(HookTrustItem item)? onHookTrustGrant;
  Future<String?> Function(HookTrustItem item)? onHookTrustRevoke;

  /// Memory page: the switch persists (app KV) and notifies the consumer;
  /// the viewer reloads through [onMemoryRefresh]. While onMemoryRefresh
  /// is null the refresh action is hidden (no hub memory channel yet).
  void Function(bool enabled)? onMemoryEnabledChanged;
  Future<void> Function()? onMemoryRefresh;

  /// Browser control switch: toggles the browser-use plugin through
  /// plugins/setPluginEnabled (reference BrowserSettingsSection). Returns
  /// an error text or null. [onAllowInsecureCertsChanged] persists the
  /// embedded-browser cert switch. Import / clear actions render only
  /// when their hook exists (no channel on the phone).
  Future<String?> Function(bool enabled)? onBrowserControlChanged;
  void Function(bool enabled)? onAllowInsecureCertsChanged;
  Future<String?> Function()? onBrowserImport;
  Future<String?> Function()? onBrowserClearCache;
  Future<String?> Function()? onBrowserClearAll;

  /// Computer use: the master switch toggles the zcode-cua plugin through
  /// plugins/setPluginEnabled; the composer entry switch persists
  /// separately (reference ComputerUseSection). [cuaPermissions] is the
  /// live macOS probe result; empty hides the permission group.
  Future<String?> Function(bool enabled)? onComputerUseChanged;
  void Function(bool enabled)? onComputerUseComposerEntryChanged;
  List<CuaPermissionItem> cuaPermissions = const [];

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
    // No placeholder rows: the page renders the live commands/listAll
    // catalog, and shows its empty state until the hub answers.
    commands: const [],
    // No placeholder rows: the page renders the live hooks/loadHooks list,
    // and shows its empty state until the hub answers.
    hooks: const [],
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
    // No placeholder rows: the viewer lists the real memory catalog once
    // a source exists, and shows its empty state until then.
    memoryFiles: const [],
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
  )
  // A fixture that provides a list is a completed load by definition:
  // every hub-backed load state seeds ready so a section opened on the
  // default fixture renders its rows or its empty state, never a spinner
  // that animates forever and times pumpAndSettle out.
  ..skillsLoad = const LoadState(LoadPhase.ready)
  ..subagentDefsLoad = const LoadState(LoadPhase.ready)
  ..providersListLoad = const LoadState(LoadPhase.ready)
  ..mcpServersLoad = const LoadState(LoadPhase.ready)
  ..dbProfileLoad = const LoadState(LoadPhase.ready)
  ..mcpPendingPinsLoad = const LoadState(LoadPhase.ready)
  ..pluginsListLoad = const LoadState(LoadPhase.ready)
  ..usageLoad = const LoadState(LoadPhase.ready)
  ..budgetLoad = const LoadState(LoadPhase.ready)
  ..storePluginsListLoad = const LoadState(LoadPhase.ready)
  ..pluginMarketplacesLoad = const LoadState(LoadPhase.ready)
  ..commandsLoad = const LoadState(LoadPhase.ready)
  ..hooksLoad = const LoadState(LoadPhase.ready)
  ..hookTrustLoad = const LoadState(LoadPhase.ready);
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
    // Plugin identity: a plugin row's id is plugin:<pluginId>:<name> and its
    // scope may arrive either bare ("plugin") or carrying that identity, so
    // both are matched by prefix. An exact == here would drop plugin rows into
    // the Installed group.
    scope: switch (str('scope')) {
      final v when v.startsWith('plugin') => 'plugin',
      'builtin' => 'builtin',
      'workspace' => 'workspace',
      _ when str('id').startsWith('plugin:') => 'plugin',
      _ => 'user',
    },
    enabled: e['enabled'] != false,
    version: str('version'),
    author: str('author'),
    installPath: str('installPath'),
    installState: str('installState').isEmpty ? 'ready' : str('installState'),
    skillClass: str('skillClass').isEmpty ? 'a' : str('skillClass'),
    builtIn: e['builtin'] == true,
    // The hub sends both keys on every row (strings on plugin rows, JSON
    // null elsewhere) - plain null-to-empty coercion, no presence check.
    pluginId: str('pluginId'),
    pluginName: str('pluginName'),
    // Additive: an older hub row without the key maps to an empty list.
    shadowedScopes: switch (e['shadowedScopes']) {
      final List l => [for (final v in l) '$v'],
      _ => const <String>[],
    },
  );
}

/// Maps the `skills` array of a listSkills response.
List<SkillItem> skillItemsFromRegistryRows(List rows) => [
  for (final e in rows)
    if (e is Map) skillItemFromRegistryRow(e),
];

/// Maps one commands/listAll row to a [CommandItem]. BE-confirmed row
/// shape (2026-12-03): the path key is filePath (skill rows are built with
/// path internally and the merge maps them to filePath), and prompt is
/// present on command-source rows only, never on skill or runtime rows.
CommandItem commandItemFromHub(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  var scope = str('scope');
  if (scope.isEmpty) scope = str('source');
  if (scope.isEmpty) scope = 'user';
  return CommandItem(
    name: str('name'),
    description: str('description').isEmpty ? null : str('description'),
    argumentHint: str('argumentHint'),
    prompt: str('prompt'),
    enabled: e['enabled'] != false,
    filePath: str('filePath'),
    scope: scope,
    scopeIsWorkspace: scope == 'workspace',
    pluginName: str('plugin').isEmpty ? null : str('plugin'),
    // Reference isEditableUserCommand: only user/workspace commands from
    // the zcode source open the form.
    editable:
        (scope == 'user' || scope == 'workspace') && str('source') != 'agents',
  );
}

/// Maps one hooks/loadHooks row to a [HookItem], keeping the raw row for
/// the save round-trip. BE-confirmed keys (hooks::from_legacy, 2026-12-03):
/// id, event, matcher?, type, command, url?, headers?, prompt?, builtin?,
/// params?, args?, async?, shell?, statusMessage?, timeout? (seconds),
/// enabled (default true). command is always present and may be empty, so
/// its absence is not a signal. Keys the form does not edit (url, headers,
/// prompt, builtin, params, id) stay in raw and round-trip through
/// hookItemToHub.
HookItem hookItemFromHub(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  final raw = <String, Object?>{
    for (final k in e.keys) '$k': e[k],
  };
  final t = str('type');
  return HookItem(
    event: str('event').isEmpty ? 'PreToolUse' : str('event'),
    matcher: str('matcher'),
    type: t == 'command' ? 'command' : 'process',
    command: str('command'),
    args: e['args'] is List
        ? [for (final a in e['args'] as List) '$a']
        : const [],
    // A legacy boolean `shell: true` stays in raw and round-trips; the
    // form only edits the string form.
    shell: e['shell'] is String ? e['shell'] as String : '',
    runAsync: e['async'] == true,
    timeout: (e['timeout'] as num?)?.toInt(),
    statusMessage: str('statusMessage'),
    custom:
        e['custom'] is Map ? (e['custom'] as Map).cast<String, Object?>() : null,
    enabled: e['enabled'] != false,
    scopeIsWorkspace: str('scope') == 'workspace',
    raw: raw,
  );
}

/// Serializes a [HookItem] for hooks/saveHooks. Starts from the hub row
/// the hook was loaded from ([HookItem.raw]) so keys the form does not
/// edit survive the round-trip, then overlays the edited fields. A field
/// the user cleared is removed, which is the edit itself.
Map<String, Object?> hookItemToHub(HookItem h) {
  final out = <String, Object?>{...h.raw};
  out['event'] = h.event;
  if (h.matcher.isEmpty) {
    out.remove('matcher');
  } else {
    out['matcher'] = h.matcher;
  }
  out['type'] = h.type;
  out['command'] = h.command;
  if (h.type == 'process') {
    if (h.args.isEmpty) {
      out.remove('args');
    } else {
      out['args'] = h.args;
    }
    out.remove('async');
    out.remove('shell');
  } else {
    out.remove('args');
    if (h.runAsync) {
      out['async'] = true;
    } else {
      out.remove('async');
    }
    if (h.shell.isNotEmpty) {
      out['shell'] = h.shell;
    } else if (h.raw['shell'] is! bool) {
      out.remove('shell');
    }
  }
  out['timeout'] = h.timeout ?? 60;
  if (h.statusMessage.isEmpty) {
    out.remove('statusMessage');
  } else {
    out['statusMessage'] = h.statusMessage;
  }
  if (h.custom == null) {
    out.remove('custom');
  } else {
    out['custom'] = h.custom;
  }
  out['enabled'] = h.enabled;
  return out;
}

/// Maps one hooks/workspaceStatus row to a [HookTrustItem]. The row shape
/// (hook_trust::status) is not in the audited tarball; digest and trusted
/// are defensive across the plausible keys.
/// Maps one hooks workspaceStatus row to a [HookTrustItem]. BE-confirmed
/// row shape (2026-12-03): the digest key is hookDeclarationDigest and the
/// state key is trustState with exactly trusted | untrusted | storeInvalid.
/// An invalid trust store reports storeInvalid for every hook and nothing
/// runs, so anything but 'trusted' renders as not trusted.
HookTrustItem hookTrustItemFromHub(Map e) {
  String str(String k) => '${e[k] ?? ''}';
  return HookTrustItem(
    digest: str('hookDeclarationDigest'),
    trusted: str('trustState') == 'trusted',
    event: str('event'),
    command: str('command'),
  );
}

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
    rawConfig: Map.unmodifiable(config),
    enabled: enabled,
    // Reference canEdit: only zcode-source servers open the form.
    editable: str(server, 'source') != 'agents',
  );
}

/// What the hub answered for the power settings. The hub accepts the three
/// modes and reports back what it took (anything else comes back as balanced /
/// notifications on), so this echo - not our local value - is the truth the
/// card renders.
class PowerSettingsEcho {
  const PowerSettingsEcho({required this.mode, required this.turnNotifications});
  final PowerMode mode;
  final bool turnNotifications;
}

/// The hub round trip behind the power card: returns what the hub accepted, or
/// null when it did not confirm.
typedef PowerSettingsWire = Future<PowerSettingsEcho?> Function(
    PowerMode mode, bool turnNotifications);
