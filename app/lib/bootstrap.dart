import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:path_provider/path_provider.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show AccessModeDropdown, AccessModeTrigger, ApprovalMode, PaneStrings;
import 'package:reev_state/reev_state.dart';


import 'app.dart';
import 'shell/plugins/plugin_pane_host.dart';
import 'shell/plugins/plugins_hub.dart';
import 'l10n/app_localization.dart';
import 'shell/credential_key_loss.dart';
import 'shell/db_profile_hub.dart';
import 'router.dart';
import 'screens/connect_screen.dart';
import 'screens/onboarding_gate.dart';
import 'screens/active_composer_base.dart';
import 'shell/no_model_banner.dart';
import 'shell/model_registry_hub.dart';
import 'shell/access_rpc.dart';
import 'shell/host_services.dart' show hostRpcArgsProvider, hostRpcProvider;
import 'shell/saved_workflows_hub.dart';
import 'shell/all_files_access.dart';
import 'screens/home_screen.dart';
import 'shell/access_mode.dart';
import 'shell/background_notifier.dart' show runtimeRestartProvider;
import 'shell/app_state.dart';
import 'shell/subagent_limits.dart';
import 'shell/hub_error_text.dart';
import 'shell/connection.dart';
import 'shell/hub_http.dart';
import 'shell/power_hub.dart';
import 'shell/cache_prune.dart';
import 'shell/hub_native.dart';
import 'shell/settings_prefs.dart';
import 'shell/hub_boot.dart';
import 'shell/connection_store.dart';
import 'shell/runtime_status.dart';
import 'shell/runtime_start_failed.dart';
import 'shell/demo.dart';
import 'shell/markdown_context.dart';
import 'shell/services.dart';
import 'shell/side_pane_tabs.dart';
import 'shell/slots.dart';

/// What a live connection provides: provider overrides for the transport and
/// composer, and the workspace list source.
class ConnectedEnv {
  const ConnectedEnv(
      {required this.overrides, required this.listWorkspaces, this.listProjects, this.dispose});
  final List<Override> overrides;
  final Future<WorkspaceList> Function() listWorkspaces;
  final Future<List<ProjectEntry>> Function()? listProjects;
  final void Function()? dispose;
}

typedef EnvFactory = ConnectedEnv Function(HubConnection c);

/// Builds the real WS env. The dart:io connector is passed in from main.dart
/// so this file (and tests) stay free of dart:io.
EnvFactory wsEnvFactory(WsConnector connector) => (c) {
      final client = ReevWsClient(
          ReevWsConfig(uri: c.uri, token: c.token, clientId: c.clientId, origin: c.origin),
          connector: connector);
      final transport = ReevWsConversationTransport(client);
      final api = ReevWorkspaceApi(transport);
      final registry = AttachmentRegistry();
      return ConnectedEnv(
        overrides: [
          ...reevTransportOverrides(
            transport: transport,
            attachments: registry,
            workspaceId: () => _activeWorkspaceId,
          ),
          zcodeSessionApiProvider.overrideWithValue(ZcodeSessionApi(client)),
          // The highspeed card's three calls ride the same socket; without this
          // the provider stays null and no card can ever be drawn.
          highspeedCardApiProvider.overrideWithValue(HighspeedCardApi(client)),
          // Hub-backed sessions index (conversation wire, sessions-index topic);
          // demo mode overrides this with DemoSessionsIndex instead.
          sessionsIndexTransportProvider
              .overrideWithValue(WsSessionsIndexTransport(client)),
        ],
        listWorkspaces: api.listWorkspaces,
        listProjects: api.listProjects,
      );
    };

String? _activeWorkspaceId;

/// Top of the app: no saved connection shows the connect screen; a saved one
/// builds the transport, loads the workspace list (ns 'mobile', persisted
/// clientId, host from the workspace) and mounts the app with the home hero.
class ReevBootstrap extends StatefulWidget {
  const ReevBootstrap(
      {super.key,
      required this.repo,
      required this.envFactory,
      this.initialConnection,
      this.embeddedStarter,
      this.embeddedReset,
      this.tableSaver});
  final TableSaver? tableSaver;
  final ConnectionRepository repo;
  final EnvFactory envFactory;

  /// In-process hub connection (Android embedded build). When set it wins
  /// over the saved connection; it is per-launch and never persisted.
  final HubConnection? initialConnection;

  /// Starts (or restarts) the embedded hub and returns a fresh connection, or
  /// null. Used to reconnect after the foreground service was idle-stopped.
  final Future<HubConnection?> Function()? embeddedStarter;

  /// Stops the hub and wipes local data (see ReevRuntimeChannel.resetLocalState).
  final Future<bool> Function()? embeddedReset;
  @override
  State<ReevBootstrap> createState() => _ReevBootstrapState();
}

class _ReevBootstrapState extends State<ReevBootstrap> {
  HubConnection? _conn;
  ConnectedEnv? _env;

  @override
  void initState() {
    super.initState();
    _embedded = !kReevDemo && widget.initialConnection != null;
    // A FAILED embedded start never adopts the saved connection: that silently
    // pointed the app at a stale endpoint. It shows the failed state instead.
    _use(kReevDemo
        ? demoConnection
        : (widget.initialConnection ??
            (embeddedStartError.value != null ? null : widget.repo.load())));
  }

  bool _embedded = false;
  bool _restarting = false;

  /// One automatic restart per launch. The supervisor restarts once per
  /// connection and every restart builds a new connection, so without this a hub
  /// that starts but never answers the handshake starts the service forever.
  /// Only the automatic path is rationed: a person pressing Retry is never
  /// refused.
  bool _autoRestarted = false;

  /// Idle-stop recovery: start the service again, then swap the connection.
  /// A changed port/token re-keys the ProviderScope below. Failure falls back
  /// to the failed-start panel (never the saved connection).
  ///
  /// [automatic] is the supervisor asking (runtimeRestartProvider); the panel's
  /// Retry and the user's own actions pass false. When the one automatic restart
  /// is spent the ask is refused and the screen is left as it is, instead of
  /// starting the service again on every new connection.
  Future<void> _restartEmbedded({bool automatic = true}) async {
    final starter = widget.embeddedStarter;
    if (starter == null || _restarting || !mounted) return;
    if (automatic && _autoRestarted) {
      // The one automatic restart is spent. Nothing is torn down and no reason
      // is invented: the connection that failed its handshake keeps retrying
      // (connection_supervisor.dart), and its own failed load is already the
      // status screen with a Retry and a Change server - both the user's to
      // press. Dropping the connection here would swap that for a panel.
      return;
    }
    if (automatic) _autoRestarted = true;
    _restarting = true;
    try {
      final c = await starter();
      if (!mounted) return;
      setState(() {
        _embedded = c != null;
        _use(c ?? (embeddedStartError.value != null ? null : widget.repo.load()));
      });
    } finally {
      _restarting = false;
    }
  }

  Future<void> _resetLocal() async {
    final reset = widget.embeddedReset;
    var ok = false;
    try {
      ok = reset != null && await reset();
    } catch (_) {}
    if (!mounted) return;
    if (!ok) {
      embeddedStartError.value = 'reset failed';
      setState(() => _use(null));
      return;
    }
    widget.repo.clear();
    await _restartEmbedded(automatic: false);
  }

  void _use(HubConnection? c) {
    _env?.dispose?.call();
    _conn = c;
    _env = c == null ? null : (kReevDemo ? demoEnv() : widget.envFactory(c));
    // Boot push: the stored power setting has to reach the hub before anyone
    // opens Settings, or the persisted value never arrives at all. Fire and
    // forget - a hub that does not answer leaves the setting where it was.
    if (c != null && !kReevDemo) {
      unawaited(pushStoredPowerSettings(
        HubHttp(hubHttpBase(c.uri), c.token),
        loadSettingsPrefsRaw(widget.repo.kv),
      ));
    }
  }

  @override
  void dispose() {
    _env?.dispose?.call();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final env = _env;
    if (env == null) {
      return _ConnectHost(
        clientId: widget.repo.clientId(),
        // The failure panel is the first thing a user sees when the hub does
        // not come up: it must be in the language they saved, not the default.
        locale: _savedLocale(widget.repo.kv.getItem(AppearanceKeys.locale)),
        startError: embeddedStartError.value,
        onRetry: () => _restartEmbedded(automatic: false),
        onReset: _resetLocal,
        onConnect: (c) {
          widget.repo.save(c);
          setState(() {
            _embedded = false;
            _use(c);
          });
        },
        // The flow runs before the connect form, not after it. Without this the
        // connect host returned here was the first thing an empty install saw,
        // and the flow above the router was only ever reached once a connection
        // existed - which is also the state the configured-install check reads,
        // so the flow could skip itself by completing its own third step.
        wrap: (child) => ProviderScope(
          overrides: [kvStoreProvider.overrideWithValue(widget.repo.kv)],
          // No host here, so no migration step: the wizard scans through the
          // host transport and would throw on Scan. It runs above the router
          // once this form has connected.
          child: OnboardingGate(migrationAllowed: false, child: child),
        ),
      );
    }
    return ProviderScope(
      key: ValueKey('${_conn!.uri}|${_conn!.token}'),
      overrides: [
        ...env.overrides,
        // Saved workflows: `savedWorkflowsProvider` is built on `savedWorkflowsRepositoryProvider`,
        // which was declared `_unset`, so reading it threw UnimplementedError. The hub's `workflow`
        // channel answers `saved` (reev-hub/src/lib.rs:214, reev-android/src/workflow_host.rs:230).
        savedWorkflowsHubOverride,
        runtimeRestartProvider.overrideWith((ref) =>
            _embedded && widget.embeddedStarter != null
                ? _restartEmbedded
                : null),
        // Plugin pane: real hub IO (ext delta-30/32/35).
        pluginResourceLoaderProvider.overrideWith(
            (ref) => ref.watch(realPluginResourceLoaderProvider)),
        pluginInstallRunnerProvider.overrideWith(
            (ref) => ref.watch(realPluginInstallRunnerProvider)),
        pluginBridgeSinkProvider.overrideWith(
            (ref) => ref.watch(realPluginBridgeSinkProvider)),
        pluginBeginAuthProvider.overrideWith(
            (ref) => ref.watch(realPluginBeginAuthProvider)),
        pluginAuthStatusProvider.overrideWith(
            (ref) => ref.watch(realPluginAuthStatusProvider)),
        pluginCompleteAuthProvider.overrideWith(
            (ref) => ref.watch(realPluginCompleteAuthProvider)),
        if (!kReevDemo) mentionCatalogProvider.overrideWith((ref) => ref.watch(sessionMentionCatalogProvider)),
        // Composer model picker lists the provider registry (custom
        // providers included), not only the session's settings catalog.
        // The last good catalog is held, so a failed or in-flight fetch
        // cannot blank the picker.
        modelCatalogProvider.overrideWith(
            (ref) => ref.watch(lastGoodModelCatalogProvider)),
        // Same rule as the pane, no clock in it: before the server acks the composer claims neither
        // running nor settled; after the ack the snapshot's control.phase decides.
        runSettledProvider.overrideWith((ref) => composerRunSettled),
        tableSaverProvider.overrideWithValue(widget.tableSaver),
        kvStoreProvider.overrideWithValue(widget.repo.kv),
        darkVariantProvider.overrideWith(
            (_) => widget.repo.kv.getItem(AppearanceKeys.dark) ?? 'zai-dark'),
        lightVariantProvider.overrideWith(
            (_) => widget.repo.kv.getItem(AppearanceKeys.light) ?? 'zai-light'),
        themeModeProvider.overrideWith((_) => ReevThemeMode.values.firstWhere(
            (m) => m.name == widget.repo.kv.getItem(AppearanceKeys.mode),
            orElse: () => ReevThemeMode.zaiDark)),
        uiFontSizeProvider.overrideWith(
            (_) => double.tryParse(widget.repo.kv.getItem(AppearanceKeys.fontSize) ?? '') ?? 14),
        localeProvider.overrideWith(
            (_) => Locale(widget.repo.kv.getItem(AppearanceKeys.locale) ?? 'en')),
        followupModeProvider.overrideWith(
            (_) => widget.repo.kv.getItem(followupModeKey) ?? 'queue'),
        // Appearance > Code: seeded from the stored blob so the code viewer and
        // the diff pane honour a saved choice from launch, not only after
        // Settings is opened (SettingsScreen mirrors later changes).
        codeFontSizeProvider.overrideWith(
            (_) => loadCodePreviewPrefs(widget.repo.kv).fontSize),
        codeLightThemeProvider.overrideWith(
            (_) => loadCodePreviewPrefs(widget.repo.kv).lightTheme),
        codeDarkThemeProvider.overrideWith(
            (_) => loadCodePreviewPrefs(widget.repo.kv).darkTheme),
        codeShowLineNumbersProvider.overrideWith(
            (_) => loadCodePreviewPrefs(widget.repo.kv).showLineNumbers),
        codeWrapLongLinesProvider.overrideWith(
            (_) => loadCodePreviewPrefs(widget.repo.kv).wrapLongLines),
        subagentMaxConcurrentProvider.overrideWith((_) =>
            parseSubagentMaxConcurrent(
                widget.repo.kv.getItem(subagentMaxConcurrentKey))),
      ],
      child: _Connected(
        env: env,
        onDisconnect: () {
          widget.repo.clear();
          // Back to local mode without a relaunch: try the embedded hub; if it
          // fails the failed-start panel (with the reason) shows instead.
          if (widget.embeddedStarter != null) {
            setState(() => _use(null));
            _restartEmbedded(automatic: false);
          } else {
            setState(() => _use(null));
          }
        },
      ),
    );
  }
}

/// The saved language when it is one the app ships, else the app default.
Locale _savedLocale(String? code) {
  if (code == null || code.isEmpty) return AppL10n.defaultLocale;
  return AppL10n.supportedLocales.firstWhere((l) => l.languageCode == code,
      orElse: () => AppL10n.defaultLocale);
}

class _ConnectHost extends StatelessWidget {
  const _ConnectHost(
      {required this.clientId,
      required this.onConnect,
      this.startError,
      this.onRetry,
      this.onReset,
      this.locale,
      this.wrap});
  final String clientId;
  final Locale? locale;
  final void Function(HubConnection) onConnect;
  final String? startError;
  final VoidCallback? onRetry;
  final Future<void> Function()? onReset;

  /// Wraps the connect form, inside this host's own MaterialApp so the flow
  /// draws with the same theme, locale and delegates as the form it precedes.
  final Widget Function(Widget child)? wrap;
  @override
  Widget build(BuildContext context) => MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ReevTheme.zaiLight(),
        darkTheme: ReevTheme.zaiDark(),
        themeMode: ThemeMode.dark,
        locale: locale ?? AppL10n.defaultLocale,
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: wrap?.call(Scaffold(
                body: Column(children: [
              if (startError != null && onRetry != null && onReset != null)
                RuntimeStartFailedPanel(
                    reason: startError!,
                    // The kind, not just the text: the panel turns it into a
                    // sentence in the reader's language and keeps the raw string
                    // behind its disclosure.
                    failure: embeddedStartFailure.value,
                    onRetry: onRetry!,
                    onReset: onReset!),
              Expanded(
                  child: ConnectScreen(
                      clientId: clientId, onConnect: onConnect)),
            ]))) ??
            Scaffold(
                body: Column(children: [
              if (startError != null && onRetry != null && onReset != null)
                RuntimeStartFailedPanel(
                    reason: startError!,
                    failure: embeddedStartFailure.value,
                    onRetry: onRetry!,
                    onReset: onReset!),
              Expanded(
                  child: ConnectScreen(
                      clientId: clientId, onConnect: onConnect)),
            ])),
      );
}

enum _Load { loading, ready, failed, empty }

class _Connected extends ConsumerStatefulWidget {
  const _Connected({required this.env, required this.onDisconnect});
  final ConnectedEnv env;
  final VoidCallback onDisconnect;
  @override
  ConsumerState<_Connected> createState() => _ConnectedState();
}

class _ConnectedState extends ConsumerState<_Connected> {
  _Load _load = _Load.loading;
  StreamSubscription<ReevConnectionState>? _linkSub;
  late final _router = buildRouter(initialLocation: _demoInitialLocation);

  /// Demo mode: REEV_DEMO_ROUTE picks the first screen (emulator a11y runs).
  static String get _demoInitialLocation {
    if (!kReevDemo) return Routes.home;
    return switch (kReevDemoRoute) {
      'settings' => Routes.settings,
      // The models section is its own screen for the runner emulator: it is the
      // one screen whose absence on a build told us nothing until a user found
      // it, so CI screenshots it directly.
      'models' => Routes.settingsModels,
      'diff' => Routes.diff('parser.dart'),
      'review' => Routes.review(demoTurnId, sessionId: demoSessionId),
      'session' => Routes.session(demoSessionId),
      'files' || 'git' || 'sidebar' => Routes.home,
      _ => Routes.session(demoSessionId),
    };
  }

  void _applyDemoRoute() {
    if (!kReevDemo) return;
    // Demo slash catalog: bare "/" lists commands, "$" lists skills.
    ref
        .read(workspaceConfigProvider(const WorkspaceKey('/demo')).notifier)
        .setSlashCommands(const [
      {'name': 'clear', 'description': 'Clear the conversation'},
      {'name': 'compact', 'description': 'Compact the context'},
      {'name': 'model', 'description': 'Switch model', 'inputHint': '<name>'},
      {
        'name': 'review',
        'description': 'Review pending changes',
        'kind': 'skill',
        'path': '/demo/skills/review.md'
      },
    ]);
    final n = ref.read(chromeProvider.notifier);
    final tabs = ref.read(paneTabsProvider.notifier);
    switch (kReevDemoRoute) {
      case 'sidebar':
        n.toggleSidebar();
      case 'files':
        n.toggleSidePane();
        tabs.open(const PaneTab('demo-files', PaneTabKind.files, 'Files'));
      case 'git':
        n.toggleSidePane();
        tabs.open(const PaneTab('demo-review', PaneTabKind.review, 'Git'));
    }
  }

  @override
  void initState() {
    super.initState();
    unawaited(_fetch());
    _watchLink();
    // The cache trim runs once, after the first frame: the launch must not wait
    // for a directory walk, and it needs this scope's host RPC.
    WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(_trimCache()));
  }

  /// The supervisor retries a hub that never answered the first handshake
  /// (connection_supervisor.dart), so the screen that failed has to follow: a
  /// link that comes back while the body still says the workspaces failed tells
  /// the user two things about one state, and the Retry button is the only way
  /// out of a screen that has already been fixed underneath it.
  void _watchLink() {
    final t = ref.read(conversationTransportProvider);
    if (t is! ReevWsConversationTransport) return;
    _linkSub = t.client.stateChanges.listen((s) {
      if (s != ReevConnectionState.ready || !mounted) return;
      // Only a failed load re-runs: the first load is already in flight on a
      // healthy boot and must not be started twice.
      if (_load != _Load.failed) return;
      unawaited(_fetch());
    });
  }

  @override
  void dispose() {
    _cacheTrim?.cancel();
    unawaited(_linkSub?.cancel());
    super.dispose();
  }

  /// Trim the app cache to its cap, once per launch.
  ///
  /// Silent by design: it reports through cache_prune's own result notifier,
  /// which the storage page reads. It never fails the launch - an app with a
  /// large cache still runs, an app that cannot start does not.
  /// The running cache trim, once started. Cancelled with the scope.
  Timer? _cacheTrim;

  Future<void> _trimCache() async {
    if (kReevDemo) return;
    final rpc = ref.read(hostRpcProvider);
    // No transport yet: nothing to ask, so nothing is deleted. The next launch
    // tries again; a prune on a guess is how someone's attachment disappears.
    if (rpc == null) return;
    try {
      final d = await HubNative.dirs(
          getApplicationSupportDirectory, getTemporaryDirectory);
      await pruneCacheOnBoot(
          rpc: rpc, filesDir: d.filesDir, cacheDir: d.cacheDir);
      // The pass above bounds the cache once per launch. A session can outlast
      // that by hours, and a session is when a writer produces gigabytes, so
      // the same pass repeats while the app is up (cache_prune.dart).
      _cacheTrim ??= startCacheTrim(
          rpc: rpc, filesDir: d.filesDir, cacheDir: d.cacheDir);
    } catch (e) {
      debugPrint('REEV cache: trim skipped: $e');
    }
  }

  String? _savedWorkspace() {
    try {
      final v = ref.read(kvStoreProvider).getItem(activeWorkspaceKey);
      return v == null || v.isEmpty ? null : v;
    } catch (_) {
      return null;
    }
  }

  /// Active folder persisted host side (access/getActiveWorkspace); null when
  /// unset or the hub lacks the command (the kv key is the fallback).
  Future<String?> _hostActiveWorkspace() async {
    try {
      final accessRpc = ref.read(hostRpcArgsProvider);
      final r = accessRpc == null ? null : await getActiveWorkspace(accessRpc);
      final v = r is Map ? (r['path'] ?? r['activeWorkspace']) : r;
      final p = v is Map ? v['path'] : v;
      return p is String && p.isNotEmpty ? p : null;
    } catch (_) {
      return null;
    }
  }

  Future<void> _fetch() async {
    setState(() => _load = _Load.loading);
    try {
      final list = await widget.env.listWorkspaces();
      if (!mounted) return;
      if (list.workspaces.isEmpty) {
        setState(() => _load = _Load.empty);
        return;
      }
      ref.read(workspaceEntriesProvider.notifier).state = list.workspaces;
      try {
        // Projects are optional: a hub without the RPC leaves the flat list.
        ref.read(projectEntriesProvider.notifier).state =
            await widget.env.listProjects?.call() ?? const [];
      } catch (_) {
        ref.read(projectEntriesProvider.notifier).state = const [];
      }
      if (!mounted) return;
      final entry = list.workspaces.firstWhere(
          (w) => w.workspaceKey == list.activeWorkspaceKey,
          orElse: () => list.workspaces.first);
      _activeWorkspaceId = entry.workspaceKey;
      ref.read(activeWorkspaceIdProvider.notifier).state = entry.workspaceKey;
      // A folder the user picked last time wins over the hub's default.
      final saved = await _hostActiveWorkspace() ?? _savedWorkspace();
      ref.read(activeComposerBaseProvider.notifier).state =
          (workspace: WorkspaceKey(saved ?? entry.workspacePath, identity: entry.workspaceIdentity ?? '', authority: entry.host), scope: ComposerScope('mobile', entry.host, null));
      _applyDemoRoute();
      // The engine does not persist the subagent cap: push the app's value.
      if (!kReevDemo) unawaited(pushSubagentLimits(ref));
      if (!kReevDemo) {
        ref.read(allFilesAccessWatcherProvider);
        unawaited(maybePromptAllFiles(ref));
      }
      setState(() => _load = _Load.ready);
    } catch (_) {
      if (mounted) setState(() => _load = _Load.failed);
    }
  }

  @override
  Widget build(BuildContext context) => ReevApp(
        router: _router,
        // The first-run migration dialog lives above the router: it is a modal over a working
        // app, it belongs to no route, and it has to be inside the theme scope to draw. It is
        // supplied here rather than inside ReevApp so a test that pumps a screen through a
        // router keeps testing that screen.
        aboveRouter: (c, child) => OnboardingGate(child: child),
        slots: ReevSlots(
          // One-shot credential key-loss notice: the hub leaves a marker at boot when the store no
          // longer decrypts (shell/credential_key_loss.dart). Wrapped here because this slot sits
          // below the router's Overlay, which the toast needs.
          home: (c) => CredentialKeyLossNotice(
            child: _HomeHero(
              load: _load,
              onRetry: _fetch,
              onDisconnect: widget.onDisconnect,
            ),
          ),
        ),
      );
}

/// The home composer's access control.
///
/// Its own widget because the home path has to be mountable: the pick belongs
/// to the composer draft (that is what the send freezes), and a control that
/// can only be reached through the whole bootstrap cannot be shown to write it.
class HomeAccessControl extends ConsumerWidget {
  const HomeAccessControl({super.key});

  /// Draft-path access mode (user ruling 7:34): write the choice into the
  /// composer draft - what the send freezes - and send switchCollaborationMode
  /// on the prewarmed draft session once it reports a revision (CAS command).
  /// With no revision the draft write is the pick: there is nothing to commit
  /// against, and a command sent anyway is refused and dropped.
  void _applyDraftMode(BuildContext context, WidgetRef ref, ApprovalMode m) {
    ref.read(draftAccessModeProvider.notifier).state = m;
    // The pick goes into the composer draft first, because the draft is what
    // the send freezes at submit (reev_composer flow.dart: `final submitted =
    // draft;`). Before the prewarmed session reports a revision this write is
    // the whole fix: the command below has nothing to CAS on and is not sent.
    final base = ref.read(activeComposerBaseProvider);
    if (base != null) writeDraftMode(ref, base.scope, m);
    final sid = ref.read(draftSessionProvider).valueOrNull;
    final t = ref.read(conversationTransportProvider);
    if (sid == null || t is! ReevWsConversationTransport) return;
    final rev = ref.read(conversationProvider(sid)).snapshot?.revision;
    if (rev == null) return; // no snapshot yet: the draft write is the pick
    t.sendCommand(
      type: 'switchCollaborationMode',
      sessionId: sid,
      payload: {'mode': accessModeId(m)},
      baseRevision: rev,
      commandId: newCommandId(),
    ).then((ack) {
      // A hub that has not implemented the command yet rejects it: toast,
      // keep the local (optimistic) choice, never an unhandled error.
      if (!ack.isAdmitted && ack.status != 'noop' && context.mounted) {
        ReevToaster.show(context,
            message: commandErrorCodeText(
                context, ack.reasonCode ?? ack.status,
                raw: ack.reasonCode ?? ack.status),
            kind: ReevToastKind.warning);
      }
    }).ignore();
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // The draft's pick, else the in-memory local choice. The draft is what the
    // send reads, so a trigger showing anything else would show a mode the next
    // send will not carry - the same lie this control exists to avoid, one
    // level up.
    final base = ref.watch(activeComposerBaseProvider);
    final local = ref.watch(draftAccessModeProvider);
    final current = base == null
        ? local
        : draftModeOr(ref.watch(composerDraftProvider(base.scope)), local);
    return AccessModeDropdown(
        key: const Key('access-mode'),
        current: current,
        twopAvailable: ref.watch(twopAvailableProvider),
        onSelected: (m) => _applyDraftMode(context, ref, m),
        tooltip: PaneStrings.of(context).t('mode'),
        child: AccessModeTrigger(
            semanticLabel: PaneStrings.of(context).t('mode')),
      );
  }
}

/// kv key of the folder the user picked (survives relaunch).
const activeWorkspaceKey = 'reev.activeWorkspacePath';

class _HomeHero extends ConsumerWidget {
  const _HomeHero({required this.load, required this.onRetry, required this.onDisconnect});
  final _Load load;
  final VoidCallback onRetry;
  final VoidCallback onDisconnect;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final base = ref.watch(activeComposerBaseProvider);
    if (base != null) {
      final draftSid = ref.watch(draftSessionProvider).valueOrNull;
      return Stack(children: [
        Positioned.fill(child: _homeScreen(context, ref, base, draftSid)),
        PositionedDirectional(
          start: 0,
          end: 0,
          top: MediaQuery.paddingOf(context).top + 64,
          child: const NoModelBanner(),
        ),
      ]);
    }
    return HomeStatus(
        loading: load == _Load.loading,
        empty: load == _Load.empty,
        onRetry: onRetry,
        onDisconnect: onDisconnect);
  }

  Widget _homeScreen(BuildContext context, WidgetRef ref,
      ({WorkspaceKey workspace, ComposerScope scope}) base, String? draftSid) {
    {
      return HomeScreen(
        // Header "new task" on home bumps the reset counter: recreate the
        // composer from the cleared draft.
        key: ValueKey('home.reset.${ref.watch(homeDraftResetProvider)}'),
        composerKey: ComposerKey(base.workspace, base.scope, draftSid),
        // Original mobile flow: first send from home opens the new task.
        onSent: (sid) {
          if (sid != null) context.push(Routes.session(sid));
        },
        // Idle-task suggestion chip opens automations (reference
        // onOpenAutomations('idle')).
        onOpenAutomations: () => context.push(Routes.automations),
        workspaceLabel: base.workspace.path
            .split('/')
            .where((x) => x.isNotEmpty)
            .lastOrNull,
        onBrowseFolder: () => browseWorkspaceFolder(
          context: context,
          ref: ref,
          onPicked: (path) {
            ref.read(kvStoreProvider).setItem(activeWorkspaceKey, path);
            final accessRpc = ref.read(hostRpcArgsProvider);
            if (accessRpc != null) {
              unawaited(Future.sync(() => setActiveWorkspace(accessRpc, path))
                  .catchError((_) => null));
            }
            ref.read(activeComposerBaseProvider.notifier).state = (
              workspace: WorkspaceKey(path,
                  identity: base.workspace.identity,
                  authority: base.workspace.authority),
              scope: base.scope,
            );
          },
        ),
        accessControl: const HomeAccessControl(),
      );
    }
  }
}
