import 'dart:async';
import 'package:flutter/widgets.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' show Icons, ListTile, MaterialPageRoute;
import 'package:reev_design/reev_design.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:path_provider/path_provider.dart'
    show getApplicationSupportDirectory, getTemporaryDirectory;
import 'package:url_launcher/url_launcher.dart';
import 'package:reev_session_pane/reev_session_pane.dart' show buildPluginMentionMarkdown;
import 'package:reev_state/reev_state.dart'
    show KvStore, composerDraftProvider, kvStoreProvider;

import '../l10n/app_localization.dart';
import '../shell/memory_proposal_dock.dart' show showMemoryApprovalsSheet;
import '../sidebar/connected_sidebar.dart'
    show archivedSessionsProvider, ArchivedSessionRow, deleteSession, setSessionFlag;
import '../router.dart';
import '../shell/app_state.dart';
import '../shell/background_notifier.dart'
    show reevRuntimeChannelProvider;
import '../shell/hub_http.dart';
import '../shell/power_hub.dart';
import 'active_composer_base.dart';
import 'session_screen.dart' show activeSessionIdProvider;
import '../shell/followup_sync.dart';
import '../shell/host_services.dart';
import '../shell/shortcut_intake.dart' show startNewTask;
import '../shell/hub_error_text.dart';
import '../shell/mcp_hub.dart';
import '../shell/all_files_access.dart';
import '../shell/model_registry_hub.dart';
import '../shell/network_state.dart';
import '../shell/db_profile_hub.dart';
import '../shell/execution_profile_hub.dart';
import '../shell/provider_hub.dart';
import '../shell/plugins_settings_hub.dart';
import '../shell/resources_hub.dart';
import '../shell/skills_hub.dart';
import '../shell/subagent_defs_hub.dart';
import '../shell/user_instructions_hub.dart';
import '../shell/project_management_hub.dart';
import '../shell/session_migration.dart' show sessionMigrationWireProvider;
import '../shell/settings_prefs.dart';
import '../shell/ask_auto_resolve_hub.dart';
import '../shell/subagent_limits.dart';
import '../shell/budget_hub.dart';
import '../shell/usage_hub.dart';
import '../shell/db_pool_idle_hub.dart';
import '../shell/permission_timeout_hub.dart';
import '../shell/storage_io.dart';
import '../shell/storage_usage.dart';
import '../shell/runtime_channel.dart' show ReevRuntimeChannel;
import '../shell/hub_native.dart' show HubNative;
import 'storage_usage_page.dart';

/// Settings env for the platform the app is actually running on. Pure, so the
/// gate can be tested from both directions without a desktop build.
SettingsEnv settingsEnvFor(TargetPlatform platform,
    {bool isWeb = false,
    String? workspacePath,
    PowerSettingsWire? powerWire,
    PermissionTimeoutWire? permissionTimeoutWire,
    AskAutoResolutionWire? askAutoResolutionWire,
    DbPoolIdleWire? dbPoolIdleWire,
    SessionMigrationWire? sessionMigration,
    UserInstructionsWire? userInstructionsWire,
    ProjectManagementWire? projectManagementWire,
    Future<bool> Function()? notificationsPermission,
    Future<bool> Function()? openNotificationSettings}) {
  final desktop = !isWeb &&
      (platform == TargetPlatform.macOS ||
          platform == TargetPlatform.windows ||
          platform == TargetPlatform.linux);
  return SettingsEnv(
    isDesktop: desktop,
    isWindows: platform == TargetPlatform.windows,
    isLinux: platform == TargetPlatform.linux,
    isMac: platform == TargetPlatform.macOS,
    powerWire: powerWire,
    permissionTimeoutWire: permissionTimeoutWire,
    askAutoResolutionWire: askAutoResolutionWire,
    dbPoolIdleWire: dbPoolIdleWire,
    workspacePath: workspacePath,
    sessionMigration: sessionMigration,
    userInstructionsWire: userInstructionsWire,
    projectManagementWire: projectManagementWire,
    notificationsPermission: notificationsPermission,
    openNotificationSettings: openNotificationSettings,
  );
}


/// Open an external page in the system browser (the provider template's
/// "Get API key" link). Kept top level so a test can drive it without a
/// widget: the settings page only ever passes the URL through.
Future<void> openExternalUrl(String url) =>
    launchUrl(Uri.parse(url), mode: LaunchMode.externalApplication);

class SettingsScreen extends ConsumerStatefulWidget {
  const SettingsScreen({super.key, this.controller, this.initialSection});
  final SettingsController? controller;

  /// Deep link target (e.g. composer "Manage models"); null opens the hub.
  final SettingsSectionId? initialSection;
  @override
  ConsumerState<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends ConsumerState<SettingsScreen>
    with WidgetsBindingObserver {
  late final SettingsController _c = widget.controller ?? _initial();
  bool _atHub = true;

  SettingsController _initial() {
    final mode = ref.read(themeModeProvider);
    final lang = ref.read(localeProvider).languageCode;
    final c = SettingsController(
      themeMode: switch (mode) {
        ReevThemeMode.zaiDark => SettingsThemeMode.dark,
        ReevThemeMode.zaiLight => SettingsThemeMode.zaiLight,
        ReevThemeMode.system => SettingsThemeMode.system,
      },
      darkVariant: ref.read(darkVariantProvider),
      lightVariant: ref.read(lightVariantProvider),
      uiFontSize: ref.read(uiFontSizeProvider),
      locale: lang == 'en' ? SettingsLocalePref.en : SettingsLocalePref.ar,
      subagentMaxConcurrent: ref.read(subagentMaxConcurrentProvider),
      interactionBehavior: ref.read(followupModeProvider) == 'guide'
          ? InteractionBehavior.guide
          : InteractionBehavior.queue,
    );
    // Saved toggles (browser control, notifications, proxy, ...) survive a reopen.
    applySettingsPrefs(c, loadSettingsPrefsRaw(_kv()));
    return c;
  }

  @override
  void initState() {
    super.initState();
    // Seed hub-backed lists that may already be loaded: the ref.listen
    // registrations in build only fire on LATER changes, so a list fetched
    // before Settings opened (composer catalog, a previous visit) otherwise
    // left the section on its empty state ("No providers yet") until the
    // next invalidation.
    final seededProviders = ref.read(providersListProvider).valueOrNull;
    if (seededProviders != null) {
      _c.update((s) => s.providers = seededProviders);
    }
    final seededSubagents = ref.read(subagentDefsProvider).valueOrNull;
    if (seededSubagents != null) _c.update((s) => s.subagents = seededSubagents);
    _applySkillsValue(ref.read(skillsListProvider));
    final seededDb = ref.read(dbProfileProvider).valueOrNull;
    if (seededDb != null) _c.update((s) => s.dbProfile = seededDb);
    final seededExec = ref.read(executionProfileProvider).valueOrNull;
    if (seededExec != null) _c.update((s) => s.execProfile = seededExec);
    _c.update(
      (s) => s.dbProfileLoad = loadStateOf(
        ref.read(dbProfileProvider),
        retry: () async => ref.invalidate(dbProfileProvider),
      ),
    );
    final seededMcp = ref.read(mcpServersProvider).valueOrNull;
    if (seededMcp != null) _c.update((s) => s.mcpServers = seededMcp);
    final seededCommands = ref.read(commandsListProvider).valueOrNull;
    if (seededCommands != null) {
      _c.update((s) => s.commands = seededCommands);
    }
    final seededHooks = ref.read(hooksListProvider).valueOrNull;
    if (seededHooks != null) {
      _c.update((s) {
        s.hooks = seededHooks.hooks;
        s.hooksEnabled = seededHooks.hooksEnabled;
      });
    }
    final seededTrust = ref.read(hookTrustProvider).valueOrNull;
    if (seededTrust != null) {
      _c.update((s) => s.workspaceHookTrust = seededTrust);
    }
    // Seed the load states too: like skills, a list fetched before
    // Settings opened must not leave its section on the connecting state.
    _c.update((s) {
      s.subagentDefsLoad = loadStateOf(
        ref.read(subagentDefsProvider),
        retry: () async => ref.invalidate(subagentDefsProvider),
      );
      s.providersListLoad = loadStateOf(
        ref.read(providersListProvider),
        retry: () async => ref.invalidate(providersListProvider),
      );
      s.mcpServersLoad = loadStateOf(
        ref.read(mcpServersProvider),
        retry: () async => ref.invalidate(mcpServersProvider),
      );
      s.mcpPendingPinsLoad = loadStateOf(
        ref.read(mcpPendingPinsProvider),
        retry: () async => ref.invalidate(mcpPendingPinsProvider),
      );
      s.pluginsListLoad = loadStateOf(
        ref.read(pluginsListProvider),
        retry: () async => ref.invalidate(pluginsListProvider),
      );
      s.storePluginsListLoad = loadStateOf(
        ref.read(storePluginsListProvider),
        retry: () async => ref.invalidate(storePluginsListProvider),
      );
      s.pluginMarketplacesLoad = loadStateOf(
        ref.read(pluginMarketplacesProvider),
        retry: () async => ref.invalidate(pluginMarketplacesProvider),
      );
      s.commandsLoad = loadStateOf(
        ref.read(commandsListProvider),
        retry: () async => ref.invalidate(commandsListProvider),
      );
      s.hooksLoad = loadStateOf(
        ref.read(hooksListProvider),
        retry: () async => ref.invalidate(hooksListProvider),
      );
      s.hookTrustLoad = loadStateOf(
        ref.read(hookTrustProvider),
        retry: () async => ref.invalidate(hookTrustProvider),
      );
      final usageNow = ref.read(usageSummaryProvider);
      s.usageLoad = loadStateOf(
        usageNow,
        retry: () async => ref.invalidate(usageSummaryProvider),
      );
      s.usage = usageNow.valueOrNull?.snapshot;
      final budgetNow = ref.read(budgetProvider);
      s.budgetLoad = budgetLoadState(
        budgetNow,
        retry: () async => ref.invalidate(budgetProvider),
      );
      s.budget = budgetNow.valueOrNull;
    });
    final seededPins = ref.read(mcpPendingPinsProvider).valueOrNull;
    if (seededPins != null && seededPins.isNotEmpty) {
      _c.update((s) => s.mcpPendingPins = seededPins);
    }
    final seededPlugins = ref.read(pluginsListProvider).valueOrNull;
    if (seededPlugins != null) _c.update((s) => s.plugins = seededPlugins);
    final seededDiagnostics =
        ref.read(pluginDiagnosticsProvider).valueOrNull;
    if (seededDiagnostics != null) {
      _c.update((s) => s.pluginDiagnostics = seededDiagnostics);
    }
    final seededStore = ref.read(storePluginsListProvider).valueOrNull;
    final seededMkts = ref.read(pluginMarketplacesProvider).valueOrNull;
    if (seededStore != null || seededMkts != null) {
      _c.update((s) {
        if (seededStore != null) s.availablePlugins = seededStore;
        if (seededMkts != null) s.marketplaces = seededMkts;
      });
    }
    // Mirror the persisted preference app-wide (session timeline filter).
    ref.read(showReasoningProvider.notifier).state = _c.showReasoning;
    _syncCodePreview();
    _c.addListener(_sync);
    WidgetsBinding.instance.addObserver(this);
    _c.onRequestAllFiles = () => requestAllFilesAccess(ref);
    _setArchived(ref.read(archivedSessionsProvider));
    _c.onUnarchive =
        (id) => setSessionFlag(ref, id, 'setSessionArchived', 'archived', false);
    // The same command the sidebar's row menu sends, so "delete" means one
    // thing in both places. The failure text is the section's to show.
    _c.onArchivedDelete = (id) async {
      try {
        await deleteSession(ref, id);
        return null;
      } catch (e) {
        return '$e';
      }
    };
    _c.onUnarchiveAll = () async {
      for (final a in ref.read(archivedSessionsProvider)) {
        try {
          await setSessionFlag(ref, a.id, 'setSessionArchived', 'archived', false);
        } catch (_) {}
      }
    };
    unawaited(refreshAllFilesAccess(ref));
    // Live skills (host/skills): the row updates locally on tap; the hub
    // command runs here and a failure reloads (reverting the toggle).
    //
    // Max concurrent subagents: the engine reads the cap live and does NOT
    // persist it (subagent_limits.dart), so the app's stored value is the truth
    // and a push that did not land is retried on the next connect. The value
    // therefore stays where the person put it - but a push that failed in
    // silence is a control that cannot be checked, which is what this toast
    // exists to stop. The reference has no such control at all, so there is no
    // shape to copy here; the toast is the one this screen already uses.
    Future<void> pushLimits() async {
      final ok = await pushSubagentLimits(ref);
      if (ok || !mounted) return;
      ReevToaster.show(
        context,
        message: hubErrorText(context, 'fault.service.unavailable'),
        kind: ReevToastKind.warning,
      );
    }
    _c.onSubagentMaxConcurrentChanged = (v) {
      ref.read(subagentMaxConcurrentProvider.notifier).state = v;
      _kv()?.setItem(subagentMaxConcurrentKey, '$v');
      unawaited(pushLimits());
    };
    // Model providers (hub provider-settings): like the reference
    // (useProviderSettingsView.ts), a mutation that returns the authoritative
    // view is committed immediately; the list + composer registry providers
    // are invalidated as a backstop so a view-less mutation still refreshes.
    Future<String?> viaHub(Future<ProviderWrite> Function(HostRpc rpc) f) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      final (err, view) = await f(rpc);
      if (view != null) {
        _c.update((s) => s.providers = providersFromView(view));
      }
      ref.invalidate(providersListProvider);
      ref.invalidate(registryModelCatalogProvider);
      return err;
    }
    _c.onProviderCreate = (d) => viaHub((r) => createProvider(r, d));
    _c.onProviderSave = (id, d) => viaHub((r) => saveProvider(r, id, d));
    // Clearing a stored key is its own call: an absent apiKey means "keep".
    _c.onProviderRemoveKey = (id, d) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      final (err, _) = await removeProviderKey(rpc, id, d);
      return err;
    };
    _c.onProviderDelete = (id) => viaHub((r) => deleteProvider(r, id));
    // The template's "Get API key" page; the section hides the link when this
    // hook is null, which is why it never showed in the app before.
    _c.onLaunchUrl = openExternalUrl;
    _c.onModelAdd = (p, m) => viaHub((r) => addModel(r, p, m));
    _c.onModelDelete = (p, m) => viaHub((r) => deleteModel(r, p, m));
    _c.onModelLabel = (p, m, t) => viaHub((r) => setModelLabel(r, p, m, t));
    _c.onModelMetaSave = (p, m, meta) => viaHub((r) => setModelConfig(r, p, m, meta));
    _c.onModelConfigPatch = (p, m, patch) => viaHub((r) => patchModelConfig(r, p, m, patch));
    // Smart configuration: the recommendation is a host answer, not something
    // the editor can guess, so it is a round trip and null means "no answer".
    _c.onModelResolveConfig = (p, m) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return null;
      try {
        return await resolveModelConfig(rpc, p, m);
      } catch (_) {
        return null;
      }
    };
    _c.onProviderSetEnabled = (id, v) => viaHub((r) => setProviderEnabled(r, id, v));
    // Signing out is a host call; the list follows the sign-in state through
    // providersListProvider, so the account row leaves the list by itself.
    _c.onAccountSignOut = () => signOutChatGptAccount(ref);
    // Discovery and every provider mutation re-read both catalogs: the
    // settings list and the composer's picker read different host views, and
    // the picker keeps its old catalog if only the list is refreshed.
    _c.onProvidersRefresh = () async => refreshProviderCatalog(
        ProviderScope.containerOf(context, listen: false));
    // Remote Database (2P Mode): save answers the fresh bundle; test runs
    // against the unsaved form values; blank password keeps the secret.
    // Execution environment: save answers the fresh bundle (the same one
    // `host/execution-profile/get` returns), so the status line updates
    // without a second round trip.
    _c.onExecutionProfileSave = (d) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) {
        return (error: hubErrorText(context, 'fault.service.unavailable'), bundle: null);
      }
      try {
        final b = await saveExecutionProfile(rpc, d);
        ref.invalidate(executionProfileProvider);
        return (error: null, bundle: b);
      } catch (e) {
        if (!mounted) return (error: e.toString(), bundle: null);
        return (error: hubErrorText(context, e), bundle: null);
      }
    };
    _c.onDbProfileSave = (d) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) {
        return (error: hubErrorText(context, 'fault.service.unavailable'), bundle: null);
      }
      try {
        final b = await saveDbProfile(rpc, d);
        ref.invalidate(dbProfileProvider);
        return (error: null, bundle: b);
      } catch (e) {
        if (!mounted) return (error: e.toString(), bundle: null);
        return (error: hubErrorText(context, e), bundle: null);
      }
    };
    _c.onDbProfileTest = (d) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) {
        return (error: hubErrorText(context, 'fault.service.unavailable'), test: null);
      }
      try {
        final t = await testDbProfile(rpc, d);
        ref.invalidate(dbProfileProvider);
        return (error: null, test: t);
      } catch (e) {
        if (!mounted) return (error: e.toString(), test: null);
        return (error: hubErrorText(context, e), test: null);
      }
    };
    _c.onDbProfileClear = () async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      try {
        await clearDbProfile(rpc);
        ref.invalidate(dbProfileProvider);
        return null;
      } catch (e) {
        if (!mounted) return e.toString();
        return hubErrorText(context, e);
      }
    };
    // Spending budget: set (null limit removes it) and approve an overrun.
    // Both re-read the budget so the card shows the hub's answer.
    _c.onBudgetSet = (limit) async {
      final rpc = ref.read(hostRpcArgsProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      try {
        await setBudget(rpc, limit);
        ref.invalidate(budgetProvider);
        return null;
      } catch (e) {
        if (!mounted) return e.toString();
        return hubErrorText(context, e);
      }
    };
    _c.onBudgetApprove = () async {
      final rpc = ref.read(hostRpcArgsProvider);
      if (rpc == null) {
        return BudgetApproveResult(error: hubErrorText(context, 'fault.service.unavailable'));
      }
      // Never send an empty id: the backend accepts "" and would approve the
      // daily rows with no session behind it.
      final sid = ref.read(activeSessionIdProvider);
      if (sid == null || sid.trim().isEmpty) {
        return BudgetApproveResult(error: context.r.settingsBudgetNoSession);
      }
      try {
        final r = await approveBudgetOverrun(rpc, sid);
        ref.invalidate(budgetProvider);
        return BudgetApproveResult(dailyLifted: r.dailyLifted);
      } catch (e) {
        return BudgetApproveResult(error: mounted ? hubErrorText(context, e) : e.toString());
      }
    };
    _c.onSubagentSave = (editing, next) => saveSubagent(ref, editing, next);
    _c.onSubagentDelete = (item) => deleteSubagent(ref, item);
    _c.onSubagentToggle = (item, v) async {
      final ok = await setSubagentEnabled(ref, item, v);
      ref.invalidate(subagentDefsProvider);
      if (!mounted) return null;
      if (ok) return null;
      // Same shape as the browser and computer-use switches above: the row puts
      // the switch back on a non-null answer, and the toast carries the localized
      // sentence, because the hub's own reason is English prose and this screen
      // is drawn in Arabic too.
      ReevToaster.show(
        context,
        message: hubErrorText(context, 'fault.service.unavailable'),
        kind: ReevToastKind.warning,
      );
      return 'fault.service.unavailable';
    };
    _c.onSubagentsRefresh = () async {
      ref.invalidate(subagentDefsProvider);
    };
    _c.onSubagentModelOverride = (item, sel) => setSubagentModelOverride(ref, item, sel);
    // Discover + connectivity test run in the hub (it holds the stored key).
    _c.onModelsDiscover = (id) async {
      if (ref.read(networkStateProvider).isOffline) {
        throw Exception(context.r.settingsModelProviderTestModelErrorNetwork);
      }
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) throw Exception(hubErrorText(context, 'fault.service.unavailable'));
      return discoverModels(rpc, id);
    };
    // Unsaved card values (base URL, format, key) go to the hub with the id.
    _c.onModelsDiscoverDraft = (id, draft) async {
      if (ref.read(networkStateProvider).isOffline) {
        throw Exception(context.r.settingsModelProviderTestModelErrorNetwork);
      }
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) throw Exception(hubErrorText(context, 'fault.service.unavailable'));
      return discoverModels(rpc, id, draft: draft);
    };
    // Per-model enable switch and drag reorder were local-only before.
    _c.onModelSetEnabled = (p, m, v) => viaHub((r) => setModelEnabled(r, p, m, v));
    _c.onModelReorder = (p, ids) => viaHub((r) => reorderModels(r, p, ids));
    _c.onModelTest = (id, model) async {
      // The hub dials the provider for this one: with no network there is
      // nothing to dial, so answer here instead of waiting out a hub timeout.
      if (ref.read(networkStateProvider).isOffline) {
        return context.r.settingsModelProviderTestModelErrorNetwork;
      }
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      return testModelConnectivity(rpc, id, model);
    };
    // Discover sheet: test with the card's unsaved base URL / format / key.
    _c.onModelTestDraft = (id, model, draft) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      return testModelConnectivity(rpc, id, model, draft: draft);
    };
    _c.onSkillToggle = (item, v) async {
      final ok = await setSkillEnabled(ref, item, v);
      ref.invalidate(skillsListProvider);
      if (!ok && mounted) {
        ReevToaster.show(context,
            message: hubErrorText(context, 'fault.service.unavailable'),
            kind: ReevToastKind.warning);
      }
    };
    // Installed plugins (host/plugins): the row updates locally on tap; the hub
    // command runs here and the list reloads from the host either way. The
    // reason travels back to the row, which puts its switch back and shows it -
    // one place for the failure, and the host's words rather than ours.
    // The store draws the same plugins, so every one of these reloads the
    // overview the store's cards are joined from - otherwise an install,
    // disable or uninstall made on one page leaves the other page showing the
    // state before it.
    _c.onPluginToggle = (item, v) async {
      final err = await setPluginEnabled(ref, item, v);
      ref.invalidate(pluginsListProvider);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    _c.onPluginUninstall = (item) async {
      final err = await uninstallPlugin(ref, item);
      ref.invalidate(pluginsListProvider);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    _c.onPluginUpdate = (item) async {
      final err = await updatePlugin(ref, item);
      ref.invalidate(pluginsListProvider);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    _c.onPluginsRefresh = () async => ref.invalidate(pluginsListProvider);
    // Component groups come from plugins/describe, one call per plugin opened. Nothing here invalidates
    // a provider: the section caches the answer per plugin id, and a plugin that changed shape is a
    // different plugin id only after a reinstall.
    _c.onPluginDescribe = (id) => describePluginComponents(ref, id);
    // Pin approval releases tools into the live runtime; the MCP list and
    // statuses reload so tool counts pick them up.
    _c.onMcpPinApprove = (server, names) async {
      final err = await approveMcpPins(ref, server, names);
      ref.invalidate(mcpPendingPinsProvider);
      ref.invalidate(mcpServersProvider);
      return err;
    };
    _c.onMcpPinsRefresh = () async => ref.invalidate(mcpPendingPinsProvider);
    // Store page: install from a marketplace and manage sources. Every
    // mutation invalidates the overview so the lists reload.
    _c.onPluginInstall = (item) async {
      final err = await installPlugin(ref, item);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    // Store "Try now" and its example-prompt pills: a new task that references
    // the plugin, the way the @ picker writes one. The mention is built here
    // because the composer's link syntax is this app's, not the settings
    // package's; the draft is cleared first so the prompt is not appended to
    // whatever the reader had typed before.
    _c.onPluginTry = (item, prompt) async {
      final base = ref.read(activeComposerBaseProvider);
      if (base == null || !mounted) return;
      final locale = Localizations.localeOf(context).toLanguageTag();
      final mention = buildPluginMentionMarkdown(
        resolveLocalizedText(
          locale,
          item.displayName,
          item.listing?.displayNameI18n ?? const {},
        ),
        item.id,
      );
      final body = prompt.trim();
      startNewTask(ref, GoRouter.of(context));
      ref
          .read(composerDraftProvider(base.scope).notifier)
          .setText(body.isEmpty ? mention : '$mention $body');
    };
    // Plugin review: a plugin's hooks, MCP servers and scripts stay off until the
    // user allows each kind. The two reads are paired so a toggle cannot leave the
    // page showing an approval the backend did not record.
    _c.onPluginReviewRefresh = () async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return;
      try {
        final pend = (await rpc('host/plugin-review/pending', <String, dynamic>{})) as Map?;
        final appr = (await rpc('host/plugin-review/approved', <String, dynamic>{})) as Map?;
        final pending = [
          for (final p in (pend?['plugins'] as List? ?? const []))
            if (p is Map) pluginReviewItemFromPending(p),
        ];
        final allowed = <String, Set<String>>{};
        for (final p in (appr?['plugins'] as List? ?? const [])) {
          if (p is! Map) continue;
          final id = '${p['id'] ?? ''}';
          if (id.isEmpty) continue;
          final allowRaw = p['allow'];
          final allow = allowRaw is Map ? allowRaw : const <String, dynamic>{};
          final kinds = <String>{
            for (final k in const ['hooks', 'mcp', 'scripts'])
              if (allow[k] == true) k,
          };
          if (kinds.isNotEmpty) allowed[id] = kinds;
        }
        _c.update((s) {
          s.pluginReviewPending = pending;
          s.pluginReviewAllowed = allowed;
        });
      } catch (_) {
        // The review lists are additive to the store page: a host that cannot
        // answer leaves the page as it was rather than blocking the store.
      }
    };
    _c.onPluginAllow = (id, kind, allow) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return 'host unavailable';
      try {
        await rpc('host/plugin-review/allow', <String, dynamic>{
          'id': id,
          'kind': kind,
          'allow': allow,
        });
      } catch (e) {
        return '$e';
      }
      await _c.onPluginReviewRefresh?.call();
      return null;
    };
    _c.onMarketplaceAdd = (source) async {
      final err = await addPluginMarketplace(ref, source);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    _c.onMarketplaceRemove = (item) async {
      final err = await removePluginMarketplace(ref, item);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    _c.onMarketplaceRefresh = (item) async {
      final err = await refreshPluginMarketplace(ref, item);
      ref.invalidate(pluginsOverviewProvider);
      return err;
    };
    _c.onStoreRefresh =
        () async => ref.invalidate(pluginsOverviewProvider);
    // Reference header actions with a backend: refresh rescans the roots,
    // import copies the skills other agents left on this machine into the
    // user root, delete uninstalls. Create stays hidden, and not for the old
    // reason: the host has createSkill, but the reference's New is a composer
    // hand-off with skill-creator mentioned, not a form. Until the composer
    // can restore a chip from a draft, a New button would land literal
    // [$skill-creator](/path) text in the composer, so there is no button.
    _c.onSkillsRefresh = () async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return;
      final ws = ref.read(activeComposerBaseProvider)?.workspace;
      final ok = await refreshSkills(rpc, ws?.path);
      ref.invalidate(skillsListProvider);
      if (!ok && mounted) {
        ReevToaster.show(context,
            message: hubErrorText(context, 'fault.service.unavailable'),
            kind: ReevToastKind.warning);
      }
    };
    _c.onSkillImport = () async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return;
      await showSkillImportDialog(
        context,
        loadCandidates: () => listSkillImportCandidates(rpc),
        importNames: (names) => importLocalSkills(rpc, names),
      );
      // The import writes skills into the user root, so the registry has to
      // be asked again for the page to show them.
      ref.invalidate(skillsListProvider);
    };
    _c.onSkillDelete = (item) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return hubErrorText(context, 'fault.service.unavailable');
      final ws = ref.read(activeComposerBaseProvider)?.workspace;
      final ok = await uninstallSkill(rpc, ws?.path, item);
      ref.invalidate(skillsListProvider);
      if (!ok && mounted) {
        ReevToaster.show(context,
            message: hubErrorText(context, 'fault.service.unavailable'),
            kind: ReevToastKind.warning);
      }
      return ok ? null : hubErrorText(context, 'fault.service.unavailable');
    };
    // MCP servers (hub mcp-sync + mcp/list): persist add/edit, then reload
    // statuses; a failure reloads too (reverting the optimistic row).
    _c.onMcpSave = (item, config) async {
      final err = await saveMcpServer(
        ref.read(hostRpcProvider),
        item.name,
        config,
        enabled: item.enabled,
      );
      ref.invalidate(mcpServersProvider);
      if (err != null && mounted) {
        ReevToaster.show(context,
            message: hubErrorText(context, err),
            kind: ReevToastKind.warning);
      }
      return err;
    };
    _c.onMcpToggle = (item, v) async {
      final err = await toggleMcpServer(ref.read(hostRpcProvider), item.name, v);
      ref.invalidate(mcpServersProvider);
      if (err != null && mounted) {
        ReevToaster.show(context,
            message: hubErrorText(context, err),
            kind: ReevToastKind.warning);
      }
    };
    _c.onMcpDelete = (item) async {
      final err = await deleteMcpServer(ref.read(hostRpcProvider), item.name);
      ref.invalidate(mcpServersProvider);
      if (err != null && mounted) {
        ReevToaster.show(context,
            message: hubErrorText(context, err),
            kind: ReevToastKind.warning);
      }
      return err;
    };
    _c.onMcpRefresh = () async {
      ref.invalidate(mcpServersProvider);
      // Await the reload so the section spinner tracks the real refresh
      // and a hub failure surfaces where the action happened.
      await ref.read(mcpServersProvider.future);
    };
    // Import the MCP servers another agent left on this machine (mcp-sync
    // listLocalUserMcpCandidates + importMcpServers). The dialog owns the scan,
    // the selection and the per-row outcome; the page reloads once it closes,
    // so a row that appears is one the hub actually wrote.
    _c.onMcpImport = (existingNames) async {
      final rpc = ref.read(hostRpcProvider);
      if (rpc == null) return;
      await showMcpImportDialog(
        context,
        existingNames: existingNames,
        loadCandidates: () => listMcpImportCandidates(rpc),
        importServers: (chosen) => importMcpServers(rpc, chosen),
      );
      await _c.onMcpRefresh?.call();
    };
    // Slash commands (host/commands): form edits ride the hub file
    // commands; every mutation reloads the list so rows reflect the parsed
    // file, and a toggle failure reloads (reverting the optimistic row).
    _c.onCommandsRefresh = () async => ref.invalidate(commandsListProvider);
    _c.onCommandSave = (editing, next) async {
      final err = await saveCommand(ref, editing, next);
      ref.invalidate(commandsListProvider);
      if (err != null) {
        if (!context.mounted) return err;
        ReevToaster.show(context,
            message: hubErrorText(context, err),
            kind: ReevToastKind.warning);
      }
      return err;
    };
    _c.onCommandDelete = (item) async {
      final err = await deleteCommand(ref, item);
      ref.invalidate(commandsListProvider);
      return err;
    };
    _c.onCommandToggle = (item, v) async {
      final ok = await setCommandEnabled(ref, item, v);
      if (!ok) {
        ref.invalidate(commandsListProvider);
        if (mounted) {
          ReevToaster.show(context,
              message: hubErrorText(context, 'fault.service.unavailable'),
              kind: ReevToastKind.warning);
        }
      }
    };
    // Hooks (host/hooks): saveHooks rewrites the whole hooks array; each
    // edited hook is serialized with hookItemToHub, which merges over the
    // raw row it was loaded from so keys the form hides survive the save.
    _c.onHooksRefresh = () async => ref.invalidate(hooksListProvider);
    Future<String?> saveHooksWith(
      List<HookItem> Function(List<HookItem> list) f,
    ) async {
      final current =
          ref.read(hooksListProvider).valueOrNull?.hooks ?? _c.hooks;
      final err = await saveHooksList(ref, f(current));
      ref.invalidate(hooksListProvider);
      if (err != null) {
        if (!context.mounted) return err;
        ReevToaster.show(context,
            message: hubErrorText(context, err),
            kind: ReevToastKind.warning);
      }
      return err;
    }
    _c.onHookSave = (editing, next) => saveHooksWith((list) {
      if (editing == null) return [...list, next];
      final i = list.indexOf(editing);
      if (i < 0) return list;
      return [for (var j = 0; j < list.length; j++) j == i ? next : list[j]];
    });
    _c.onHookDelete = (item) => saveHooksWith(
      (list) => [for (final h in list) if (!identical(h, item)) h],
    );
    _c.onHookToggle = (item, v) => saveHooksWith(
      (list) => [
        for (final h in list)
          identical(h, item) ? h.copyWith(enabled: v) : h,
      ],
    );
    // Workspace hook trust (host/hooks workspaceStatus/trust/revokeTrust):
    // workspace hooks stay inert until their declaration digest is trusted.
    _c.onHookTrustRefresh = () async => ref.invalidate(hookTrustProvider);
    _c.onHookTrustGrant = (item) async {
      final err = await grantHookTrust(ref, item);
      ref.invalidate(hookTrustProvider);
      return err;
    };
    _c.onHookTrustRevoke = (item) async {
      final err = await revokeHookTrust(ref, item);
      ref.invalidate(hookTrustProvider);
      return err;
    };
    // Browser control + computer use ride the plugins channel (reference
    // BrowserSettingsSection / ComputerUseSection): each switch toggles its
    // official plugin; a failure reverts the row in the section.
    PluginItem findPlugin(String id) {
      for (final p in _c.plugins) {
        if (p.id == id || p.name == id) return p;
      }
      return PluginItem(name: id, version: '');
    }
    Future<String?> togglePlugin(String id, String shortName, bool v) async {
      var item = findPlugin(id);
      if (item.id == null && item.name == id) {
        for (final p in _c.plugins) {
          if (p.name == shortName) {
            item = p;
            break;
          }
        }
      }
      // setPluginEnabled answers with the host's reason on failure and null on success
      // (host/plugins/setPluginEnabled -> plugins/setEnabled), so a NON-NULL reason IS the failure
      // and the name says which side of the branch it is. The reason is returned to the caller, which
      // only tests it for null and puts the switch back; the toast stays on the localized sentence
      // on purpose - the host's reason is English prose, and putting it on screen would drop an
      // English technical sentence into an Arabic UI. Localizing host failures is the host's fix
      // (reason codes, not sentences), not this call site's.
      final reason = await setPluginEnabled(ref, item, v);
      ref.invalidate(pluginsListProvider);
      if (reason != null) {
        if (mounted) {
          ReevToaster.show(context,
              message: hubErrorText(context, 'fault.service.unavailable'),
              kind: ReevToastKind.warning);
        }
        return reason;
      }
      return null;
    }
    _c.onBrowserControlChanged =
        (v) => togglePlugin('browser-use@zcode-plugins-official', 'browser-use', v);
    _c.onComputerUseChanged = (v) => togglePlugin('zcode-cua', 'zcode-cua', v);
  }

  /// Maps skillsListProvider onto the controller's skills load state:
  /// no value yet (no hub rpc) is connecting, an in-flight fetch is loading,
  /// an error carries its message for the retry row, data is ready.
  void _applySkillsValue(AsyncValue<List<SkillItem>?> next) {
    _c.update((s) {
      s.skillsLoad = loadStateOf(
        next,
        retry: () async => ref.invalidate(skillsListProvider),
      );
      final items = next.valueOrNull;
      if (items != null) s.skills = items;
    });
  }

  void _setArchived(List<ArchivedSessionRow> rows) {
    String day(int? ms) => ms == null
        ? ''
        : DateTime.fromMillisecondsSinceEpoch(ms).toIso8601String().substring(0, 10);
    final next = [
      for (final a in rows)
        ArchivedSession(id: a.id, title: a.title, archivedAt: day(a.lastActivityAt)),
    ];
    // After the frame: this runs from build.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _c.update((s) => s.archived = next);
    });
  }

  KvStore? _kv() {
    try {
      return ref.read(kvStoreProvider);
    } catch (_) {
      return null; // not overridden (tests)
    }
  }

  /// Appearance > Code: the code viewer and the diff pane read these, so a
  /// toggle reaches them when it moves, not on the next app start.
  void _syncCodePreview() {
    ref.read(codeFontSizeProvider.notifier).state = _c.codeFontSize;
    ref.read(codeShowLineNumbersProvider.notifier).state = _c.showLineNumbers;
    ref.read(codeWrapLongLinesProvider.notifier).state = _c.wrapLongLines;
    ref.read(codeLightThemeProvider.notifier).state = _c.lightCodeTheme;
    ref.read(codeDarkThemeProvider.notifier).state = _c.darkCodeTheme;
  }

  void _sync() {
    ref.read(showReasoningProvider.notifier).state = _c.showReasoning;
    _syncCodePreview();
    ref.read(themeModeProvider.notifier).state = switch (_c.themeMode) {
      SettingsThemeMode.dark => ReevThemeMode.zaiDark,
      SettingsThemeMode.zaiLight => ReevThemeMode.zaiLight,
      SettingsThemeMode.system => ReevThemeMode.system,
    };
    ref.read(darkVariantProvider.notifier).state = _c.darkVariant;
    ref.read(lightVariantProvider.notifier).state = _c.lightVariant;
    ref.read(uiFontSizeProvider.notifier).state = _c.uiFontSize;
    final followup =
        _c.interactionBehavior == InteractionBehavior.guide ? 'guide' : 'queue';
    if (ref.read(followupModeProvider) != followup) {
      ref.read(followupModeProvider.notifier).state = followup;
      // Settings is the source of truth; push to the active session.
      pushFollowupMode(ref);
    }
    final kv = _kv();
    if (kv != null) {
      kv.setItem(AppearanceKeys.dark, _c.darkVariant);
      kv.setItem(AppearanceKeys.light, _c.lightVariant);
      kv.setItem(AppearanceKeys.mode, ref.read(themeModeProvider).name);
      kv.setItem(AppearanceKeys.fontSize, '${_c.uiFontSize}');
      kv.setItem(AppearanceKeys.locale, _c.locale == SettingsLocalePref.en ? 'en' : 'ar');
      kv.setItem(followupModeKey, followup);
      saveSettingsPrefs(kv, _c);
    }
    // "system" keeps the Arabic default of this build.
    ref.read(localeProvider.notifier).state =
        Locale(_c.locale == SettingsLocalePref.en ? 'en' : 'ar');
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // Back from the system all-files screen: re-read the grant.
    if (state == AppLifecycleState.resumed) unawaited(refreshAllFilesAccess(ref));
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _c.removeListener(_sync);
    if (widget.controller == null) _c.dispose();
    super.dispose();
  }

  /// Measured, not cached: the page asks for a fresh walk each time it opens
  /// or rescans, because a number that is minutes stale answers nothing.
  Future<StorageUsage> _loadStorageUsage() async {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) {
      // The page shows its own failed state; a fake zero would read as "the
      // app is using no space", which is the one wrong answer here.
      throw StateError('host RPC is not connected');
    }
    final d = await HubNative.dirs(
        getApplicationSupportDirectory, getTemporaryDirectory);
    // The app root is filesDir's parent: the directory the host rpc is not
    // rooted at, where the WebView keeps its data.
    final slash = d.filesDir.lastIndexOf('/');
    return loadStorageUsage(
        r: context.r,
        rpc: rpc,
        filesDir: d.filesDir,
        cacheDir: d.cacheDir,
        appRootDir: slash > 0 ? d.filesDir.substring(0, slash) : null,
        measureAppRoot: measureAppRootIo);
  }

  /// Send `<files>/disk-growth.json` out. The file is what leaves the device, by
  /// path and not by content: the ledger's own document is the measurement, and
  /// a copy re-serialised here would be a reader's account of it.
  Future<DiskGrowthShare> _shareDiskGrowth() async {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) return DiskGrowthShare.failed;
    final d = await HubNative.dirs(
        getApplicationSupportDirectory, getTemporaryDirectory);
    return shareDiskGrowth(
      rpc: rpc,
      filesDir: d.filesDir,
      share: (path) =>
          ReevRuntimeChannel().shareExternal(path, mime: 'application/json'),
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    ref.listen(dbProfileProvider, (_, next) {
      _c.update((s) {
        s.dbProfileLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(dbProfileProvider),
        );
        final b = next.valueOrNull;
        if (b != null) s.dbProfile = b;
      });
    });
    ref.listen(executionProfileProvider, (_, next) {
      final b = next.valueOrNull;
      if (b != null) _c.update((s) => s.execProfile = b);
    });
    final subModels = ref.watch(subagentModelChoicesProvider);
    _c.subagentModels = subModels.valueOrNull ?? const [];
    _c.subagentModelsLoading = subModels.isLoading;
    final defs = ref.watch(subagentDefsProvider);
    _c.subagentsLoading = defs.isLoading && !defs.hasValue;
    _c.subagentsError = defs.hasError ? '${defs.error}' : _c.subagentsError;
    ref.listen(subagentDefsProvider, (_, next) {
      _c.update((s) {
        s.subagentDefsLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(subagentDefsProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.subagents = items;
      });
    });
    // Live skills list replaces the placeholder rows once the hub answers.
    // Loading and error states map through too - valueOrNull alone dropped
    // both and left the section sitting on a misleading empty list.
    ref.listen(skillsListProvider, (_, next) => _applySkillsValue(next));
    // Live installed plugins (host/plugins/getOverview) replace the list.
    // The browser-control and computer-use switches derive from this list
    // (reference: both read the official plugin's enabled state).
    ref.listen(pluginDiagnosticsProvider, (_, next) {
      final diags = next.valueOrNull;
      if (diags != null) _c.update((s) => s.pluginDiagnostics = diags);
    });
    ref.listen(pluginsListProvider, (_, next) {
      final items = next.valueOrNull;
      if (items != null) {
        _c.update((s) {
          s.pluginsListLoad = loadStateOf(
            next,
            retry: () async => ref.invalidate(pluginsListProvider),
          );
          s.plugins = items;
          for (final p in items) {
            if (p.id == 'browser-use@zcode-plugins-official' ||
                p.name == 'browser-use') {
              s.browserControlEnabled = p.enabled;
            }
            if (p.id == 'zcode-cua' || p.name == 'zcode-cua') {
              s.computerUseEnabled = p.enabled;
            }
          }
        });
      }
    });
    // Slash commands, hooks and workspace hook trust ride the hub channels.
    ref.listen(commandsListProvider, (_, next) {
      _c.update((s) {
        s.commandsLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(commandsListProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.commands = items;
      });
    });
    ref.listen(hooksListProvider, (_, next) {
      _c.update((s) {
        s.hooksLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(hooksListProvider),
        );
        final v = next.valueOrNull;
        if (v != null) {
          s.hooks = v.hooks;
          s.hooksEnabled = v.hooksEnabled;
        }
      });
    });
    // Usage stats: the on-device usage store via host/usage/summary. A null
    // snapshot (empty store) is the empty state; load and error states map
    // through, and nothing here ever falls back to fixture numbers.
    ref.listen(usageSummaryProvider, (_, next) {
      _c.update((s) {
        s.usageLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(usageSummaryProvider),
        );
        final v = next.valueOrNull;
        if (v != null) s.usage = v.snapshot;
      });
    });
    ref.listen(budgetProvider, (_, next) {
      _c.update((s) {
        s.budgetLoad = budgetLoadState(
          next,
          retry: () async => ref.invalidate(budgetProvider),
        );
        s.budget = next.valueOrNull;
      });
    });
    ref.listen(hookTrustProvider, (_, next) {
      _c.update((s) {
        s.hookTrustLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(hookTrustProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.workspaceHookTrust = items;
      });
    });
    ref.listen(storePluginsListProvider, (_, next) {
      _c.update((s) {
        s.storePluginsListLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(storePluginsListProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.availablePlugins = items;
      });
    });
    ref.listen(pluginMarketplacesProvider, (_, next) {
      _c.update((s) {
        s.pluginMarketplacesLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(pluginMarketplacesProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.marketplaces = items;
      });
    });
    ref.listen(archivedSessionsProvider, (_, rows) => _setArchived(rows));
    ref.listen(allFilesAccessProvider, (_, v) {
      if (_c.allFilesAccess != v) _c.update((s) => s.allFilesAccess = v);
    });
    ref.listen(providersListProvider, (_, next) {
      _c.update((s) {
        s.providersListLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(providersListProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.providers = items;
      });
    });
    // Live MCP servers (hub mcp-sync + mcp/list) replace the empty list.
    ref.listen(mcpServersProvider, (_, next) {
      _c.update((s) {
        s.mcpServersLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(mcpServersProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.mcpServers = items;
      });
    });
    ref.listen(mcpPendingPinsProvider, (_, next) {
      _c.update((s) {
        s.mcpPendingPinsLoad = loadStateOf(
          next,
          retry: () async => ref.invalidate(mcpPendingPinsProvider),
        );
        final items = next.valueOrNull;
        if (items != null) s.mcpPendingPins = items;
      });
    });
    // SafeArea: content must clear the status bar and the system nav bar
    // (emulator a11y: top tiles drew under the status bar, last row cut off).
    void leave() =>
        context.canPop() ? context.pop() : context.go(Routes.home);
    // Android Back leaves Settings (emulator finding: Back did nothing and
    // the in-page back button stays).
    // Phone: reev_settings' own PopScope steps a section back to the hub; this
    // one only lets Back leave Settings while the hub is showing (_atHub).
    return PopScope(
      canPop: _atHub && context.canPop(),
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop && _atHub) leave();
      },
      child: SafeArea(
      child: Column(children: [
      // Entry points (emulator finding: subagents + ChatGPT sign-in had no
      // visible path from home). Settings is the phone hub, so they live here.
      ListTile(
        leading: const Icon(Icons.account_circle_outlined),
        title: Text(r.accountName('ChatGPT')),
        minTileHeight: 48,
        onTap: () => context.push(Routes.signInChatGpt),
      ),
      ListTile(
        leading: const Icon(Icons.groups_outlined),
        title: Text(r.subagentsPageActiveTitle),
        minTileHeight: 48,
        onTap: () => context.push(Routes.subagents),
      ),
      // Memory proposals the engine is holding for a yes or no. The reference has no
      // approval surface at all, so this entry is ours; its place in Settings follows the
      // reference's Memory section, which is where memory lives in both apps. The sheet
      // spans every session and names the workspace each row writes into.
      ListTile(
        leading: const Icon(Icons.psychology_outlined),
        title: Text(r.memoryApprovalsEntry),
        minTileHeight: 48,
        onTap: () => showMemoryApprovalsSheet(context),
      ),
      // Where the bytes are. Read-only instrument: it measures the
      // directories that can grow and shows the numbers, and it never clears
      // anything.
      ListTile(
        leading: const Icon(Icons.sd_storage_outlined),
        title: Text(r.resourceManagerStorageSummaryTotal),
        minTileHeight: 48,
        onTap: () => Navigator.of(context).push(MaterialPageRoute<void>(
          builder: (_) => StorageUsagePage(
              load: _loadStorageUsage, shareGrowth: _shareDiskGrowth),
        )),
      ),
      Expanded(
        child: SettingsPage(
          controller: _c,
          // The real platform. Without this the page keeps its default env
          // (isDesktop false), which hides Computer use and Remote devices on
          // every target, desktop included.
          env: settingsEnvFor(
            defaultTargetPlatform,
            isWeb: kIsWeb,
            // Android answers POST_NOTIFICATIONS once: after a deny the prompt
            // never returns, so the notifications row says the OS is blocking
            // them and opens the system page instead of flipping a preference
            // the OS overrules. Every other target keeps the plain switch.
            notificationsPermission: kIsWeb ||
                    defaultTargetPlatform != TargetPlatform.android
                ? null
                : () => ref
                    .read(reevRuntimeChannelProvider)
                    .notificationsPermission(),
            openNotificationSettings: kIsWeb ||
                    defaultTargetPlatform != TargetPlatform.android
                ? null
                : () => ref
                    .read(reevRuntimeChannelProvider)
                    .openNotificationSettings(),
            // The card only renders once the hub echoes the setting back, so a
            // host with no hub connection (web, desktop, tests) shows nothing.
            powerWire: kIsWeb
                ? null
                : (mode, notif) => pushPowerSettings(
                    ref.read(hubHttpProvider), mode, notif),
            // Reads on mount, writes on save; the row refills from the route's
            // answer so the file stays the truth.
            permissionTimeoutWire: kIsWeb
                ? null
                : (seconds) =>
                    permissionTimeout(ref.read(hubHttpProvider), seconds),
            // Reads on mount, writes on toggle; the row refills from the route's answer so the file
            // stays the truth. Same rule as the permission-timeout row beside it.
            askAutoResolutionWire: kIsWeb
                ? null
                : (enabled) =>
                    askAutoResolution(ref.read(hubHttpProvider), enabled),
            // The personalization document: read on open, written on save, and the wire compares the
            // route's answer with what was sent so a save that did not land is a failed save.
            userInstructionsWire: kIsWeb
                ? null
                : (content) =>
                    userInstructions(ref.read(hubHttpProvider), content),
            // The project tree: read once per open, read again at each removal click so the dialog's
            // session count is the count at that moment, and the repository's soft delete plus its
            // restore behind the two buttons. Null with no RPC, so the section says where projects
            // are managed rather than drawing a list it cannot act on.
            projectManagementWire: switch (ref.read(hostRpcProvider)) {
              final rpc? => HubProjectManagementWire(rpc),
              _ => null,
            },
            // The 2P pool's idle window: read on mount, written on save, and the
            // row refills from the route's answer so the file stays the truth.
            dbPoolIdleWire: kIsWeb
                ? null
                : (minutes) =>
                    dbPoolIdle(ref.read(hubHttpProvider), minutes),
            // The workspace the page was opened from, for the Migration section's
            // "current workspace" filter.
            workspacePath: ref.read(activeComposerBaseProvider)?.workspace.path,
            // One scan, shared with the first-run dialog: the section and the wizard
            // cannot disagree about which workspaces hold Claude sessions.
            sessionMigration: ref.read(sessionMigrationWireProvider),
          ),
          onHubChanged: (h) {
            if (h != _atHub) setState(() => _atHub = h);
          },
          initialSection:
              widget.initialSection ?? SettingsSectionId.general,
          phoneStartsAtHub: widget.initialSection == null,
          onBack: leave,
        ),
      ),
      ]),
      ),
    );
  }
}
