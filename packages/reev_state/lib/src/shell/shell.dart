import 'dart:async';
import 'dart:convert';

import 'package:riverpod/riverpod.dart';

import '../conversation/conversation_providers.dart' show clockProvider;
import '../prefs/prefs_keys.dart';
import '../prefs/prefs_repository.dart';

// =================== DialogQueue (merges Confirm + Alert stores) ===================

enum DialogChoice { confirm, cancel, dismiss }

class DialogRequest {
  const DialogRequest({
    required this.title,
    this.description,
    this.intent,
    this.confirmLabel,
    this.cancelLabel,
    this.destructive = false,
    this.requiredAcknowledgement = false,
    this.isAlert = false,
  });
  final String title;
  final String? description, intent, confirmLabel, cancelLabel;
  final bool destructive;

  /// Hides cancel and ignores outside-tap / back dismissal.
  final bool requiredAcknowledgement;
  final bool isAlert;
}

class _Pending {
  _Pending(this.request, this.completer);
  final DialogRequest request;
  final Completer<DialogChoice> completer;
}

class DialogQueueState {
  const DialogQueueState([this.current, this.waiting = 0]);
  final DialogRequest? current;
  final int waiting;
}

/// One dialog at a time. Web rejected a second concurrent confirm with
/// "dismiss"; here a second request queues (a phone must not lose an
/// alert), except an identical-intent request which is coalesced as dismiss.
final dialogQueueProvider =
    NotifierProvider<DialogQueueNotifier, DialogQueueState>(DialogQueueNotifier.new);

class DialogQueueNotifier extends Notifier<DialogQueueState> {
  final List<_Pending> _queue = [];
  _Pending? _cur;

  @override
  DialogQueueState build() => const DialogQueueState();

  Future<DialogChoice> requestChoice(DialogRequest r) {
    final dup = r.intent != null &&
        ((_cur?.request.intent == r.intent) || _queue.any((p) => p.request.intent == r.intent));
    if (dup) return Future.value(DialogChoice.dismiss);
    final p = _Pending(r, Completer<DialogChoice>());
    _queue.add(p);
    _pump();
    state = DialogQueueState(_cur?.request, _queue.length);
    return p.completer.future;
  }

  Future<bool> requestConfirmation(DialogRequest r) async =>
      (await requestChoice(r)) == DialogChoice.confirm;

  Future<void> alert(DialogRequest r) async {
    await requestChoice(DialogRequest(
        title: r.title,
        description: r.description,
        intent: r.intent,
        confirmLabel: r.confirmLabel,
        requiredAcknowledgement: true,
        isAlert: true));
  }

  void settle(DialogChoice c) {
    final p = _cur;
    if (p == null) return;
    // outside-tap / back cannot dismiss a required acknowledgement
    if (p.request.requiredAcknowledgement && c != DialogChoice.confirm) return;
    _cur = null;
    state = DialogQueueState(null, _queue.length);
    p.completer.complete(c);
    _pump();
  }

  void _pump() {
    if (_cur != null || _queue.isEmpty) return;
    _cur = _queue.removeAt(0);
    state = DialogQueueState(_cur!.request, _queue.length);
  }
}

// =================== Global notices ===================

class GlobalNotice {
  const GlobalNotice({
    required this.noticeId,
    required this.dedupeKey,
    required this.type,
    this.priority = 'normal',
    this.createdAt = 0,
    this.expiresAt,
    this.payload = const {},
    this.cooldownMs, // null = dismissPolicy none
    this.latestOnly = true,
    this.source = '',
    this.revision = 0,
  });
  final String noticeId, dedupeKey, type, priority, source;
  final int createdAt, revision;
  final int? expiresAt, cooldownMs;
  final Map<String, dynamic> payload;
  final bool latestOnly;

  Map<String, dynamic> toJson() => {
        'noticeId': noticeId,
        'dedupeKey': dedupeKey,
        'type': type,
        'schemaVersion': 1,
        'priority': priority,
        'createdAt': createdAt,
        if (expiresAt != null) 'expiresAt': expiresAt,
        'payload': payload,
        'dismissPolicy': cooldownMs == null ? {'kind': 'none'} : {'kind': 'cooldown', 'cooldownMs': cooldownMs},
        'persistencePolicy': latestOnly ? 'latest-only' : 'memory',
        'source': source,
        'revision': revision,
      };

  static GlobalNotice? fromJson(Object? j) {
    if (j is! Map) return null;
    final dp = j['dismissPolicy'];
    return GlobalNotice(
      noticeId: j['noticeId'] as String,
      dedupeKey: j['dedupeKey'] as String,
      type: j['type'] as String,
      priority: (j['priority'] as String?) ?? 'normal',
      createdAt: (j['createdAt'] as int?) ?? 0,
      expiresAt: j['expiresAt'] as int?,
      payload: ((j['payload'] as Map?) ?? {}).cast<String, dynamic>(),
      cooldownMs: dp is Map && dp['kind'] == 'cooldown' ? dp['cooldownMs'] as int? : null,
      latestOnly: j['persistencePolicy'] == 'latest-only',
      source: (j['source'] as String?) ?? '',
      revision: (j['revision'] as int?) ?? 0,
    );
  }
}

class NoticesState {
  const NoticesState({
    this.latest,
    this.dismissedUntil = const {},
    this.requiresPublishAfterDismissal = const {},
  });
  final GlobalNotice? latest;
  final Map<String, int> dismissedUntil;
  final Map<String, bool> requiresPublishAfterDismissal;
}

/// Rules ported 1:1 from globalNoticeStore.ts: dedupe key, cooldown dismiss,
/// expiry, "dismissed until a fresh publish" flag, latest-only persistence.
final noticesProvider = NotifierProvider<NoticesNotifier, NoticesState>(NoticesNotifier.new);

class NoticesNotifier extends Notifier<NoticesState> {
  late PrefsRepository _prefs;
  late int Function() _now;

  @override
  NoticesState build() {
    _prefs = ref.watch(prefsRepositoryProvider);
    final clock = ref.watch(clockProvider);
    _now = clock.nowMs;
    final m = _prefs.getJsonMap(PrefsKeys.globalNotice);
    if (m == null || m['version'] != 1) return const NoticesState();
    try {
      var latest = GlobalNotice.fromJson(m['latest']);
      // legacy mock highspeed cards are dropped on read
      if (latest?.type == 'highspeed-share' &&
          (latest!.payload['cardId']?.toString().startsWith('hsc_mock_') ?? false)) {
        latest = null;
      }
      return NoticesState(
        latest: latest,
        dismissedUntil: ((m['dismissedUntilByKey'] as Map?) ?? {}).cast<String, int>(),
        requiresPublishAfterDismissal:
            ((m['requiresPublishAfterDismissalByKey'] as Map?) ?? {}).cast<String, bool>(),
      );
    } catch (_) {
      return const NoticesState();
    }
  }

  void publish(GlobalNotice n) {
    final until = state.dismissedUntil[n.dedupeKey] ?? 0;
    state = NoticesState(
      latest: n.latestOnly ? n : state.latest,
      dismissedUntil: state.dismissedUntil,
      requiresPublishAfterDismissal: {
        ...state.requiresPublishAfterDismissal,
        n.dedupeKey: until > _now(),
      },
    );
    _persist();
  }

  void dismiss(String noticeId) {
    final l = state.latest;
    if (l == null || l.noticeId != noticeId) return;
    state = NoticesState(
      latest: l,
      dismissedUntil: {...state.dismissedUntil, l.dedupeKey: _now() + (l.cooldownMs ?? 0)},
      requiresPublishAfterDismissal: {...state.requiresPublishAfterDismissal, l.dedupeKey: true},
    );
    _persist();
  }

  GlobalNotice? get visible {
    final l = state.latest;
    if (l == null) return null;
    final now = _now();
    if (l.expiresAt != null && l.expiresAt! <= now) return null;
    if ((state.dismissedUntil[l.dedupeKey] ?? 0) > now) return null;
    if (state.requiresPublishAfterDismissal[l.dedupeKey] == true) return null;
    return l;
  }

  void _persist() => _prefs.setJson(PrefsKeys.globalNotice, {
        'version': 1,
        'latest': state.latest?.toJson(),
        'dismissedUntilByKey': state.dismissedUntil,
        'requiresPublishAfterDismissalByKey': state.requiresPublishAfterDismissal,
      });
}

// =================== Connection health ===================

enum ConnectionStatus { ok, degraded, recovering }

/// Android build: 3 failures (45 s at the 15 s pulse) = degraded. A spawn of
/// the CLI measures 8-11 s and can span two pulses, so 2 would flash a false bar.
const connectionDegradedAfterFailures = 3;
const connectionPulseIntervalMs = 15000;
const connectionFullReloadAfterMs = 90000;

class ConnectionHealth {
  const ConnectionHealth({
    this.status = ConnectionStatus.ok,
    this.lastOkAt = 0,
    this.consecutiveFailures = 0,
    this.degradedSince,
  });
  final ConnectionStatus status;
  final int lastOkAt, consecutiveFailures;
  final int? degradedSince;
}

final connectionHealthProvider =
    NotifierProvider<ConnectionHealthNotifier, ConnectionHealth>(ConnectionHealthNotifier.new);

class ConnectionHealthNotifier extends Notifier<ConnectionHealth> {
  late int Function() _now;
  int _lastTransientAt = -1 << 40;

  @override
  ConnectionHealth build() {
    _now = ref.watch(clockProvider).nowMs;
    return const ConnectionHealth();
  }

  void recordSuccess() => state = ConnectionHealth(lastOkAt: _now());

  /// Returns true when the Android supervisor should be asked to ensure the
  /// runtime (host decides rate limiting).
  bool recordFailure() {
    final f = state.consecutiveFailures + 1;
    final degraded = f >= connectionDegradedAfterFailures;
    state = ConnectionHealth(
      status: degraded ? ConnectionStatus.degraded : ConnectionStatus.ok,
      lastOkAt: state.lastOkAt,
      consecutiveFailures: f,
      degradedSince: degraded ? (state.degradedSince ?? _now()) : state.degradedSince,
    );
    return degraded;
  }

  void markRecovering() => state = ConnectionHealth(
      status: ConnectionStatus.recovering,
      lastOkAt: state.lastOkAt,
      consecutiveFailures: state.consecutiveFailures,
      degradedSince: state.degradedSince);

  /// Degraded for longer than the cap: host should restart the transport.
  bool get shouldForceReconnect =>
      state.degradedSince != null && _now() - state.degradedSince! >= connectionFullReloadAfterMs;

  static const _transientPatterns = [
    'fault.websocket.connectionClosed',
    'fault.websocket.waitConnectedTimeout',
    'ChannelClient is disposed',
    'Reev Protocol client is disposed',
    'ZCode Protocol client disposed',
    'handshakeRequired',
  ];
  static const suppressionWindowMs = 12000;

  /// One toast per window for transient transport errors.
  bool shouldSuppressTransientError(String detail) {
    if (!_transientPatterns.any(detail.contains)) return false;
    final now = _now();
    if (now - _lastTransientAt < suppressionWindowMs) return true;
    _lastTransientAt = now;
    return false;
  }
}

// =================== Live clock ===================

/// One shared ticker; widgets `select` the minute they need.
final liveClockProvider = StreamProvider<int>((ref) async* {
  final clock = ref.watch(clockProvider);
  yield clock.nowMs();
  yield* Stream.periodic(const Duration(seconds: 30), (_) => clock.nowMs());
});

// =================== Settings (theme, locale, fonts, modes...) ===================

enum ThemeSetting { system, light, dark }

enum InterfaceMode { standard, simple }

class AppSettings {
  const AppSettings({
    this.theme = ThemeSetting.system,
    this.darkVariant = 'default',
    this.locale, // null = follow system; only 'en' | 'ar'
    this.uiFontSizePx = 14,
    this.interfaceMode = InterfaceMode.standard,
    this.performanceMode = false,
    this.notificationsEnabled = true,
    this.notificationSound = true,
    this.lastRoute,
    this.lastEditorId,
    this.lastAgentProvider,
    this.settingsLastSection,
    this.sidebarWidthPx,
  });
  final ThemeSetting theme;
  final String darkVariant;
  final String? locale;
  final int uiFontSizePx;
  final InterfaceMode interfaceMode;
  final bool performanceMode, notificationsEnabled, notificationSound;
  final String? lastRoute, lastEditorId, lastAgentProvider, settingsLastSection;
  final int? sidebarWidthPx;

  AppSettings copyWith({
    ThemeSetting? theme,
    String? darkVariant,
    Object? locale = _k,
    int? uiFontSizePx,
    InterfaceMode? interfaceMode,
    bool? performanceMode,
    bool? notificationsEnabled,
    bool? notificationSound,
    Object? lastRoute = _k,
    String? lastEditorId,
    String? lastAgentProvider,
    String? settingsLastSection,
    int? sidebarWidthPx,
  }) =>
      AppSettings(
        theme: theme ?? this.theme,
        darkVariant: darkVariant ?? this.darkVariant,
        locale: identical(locale, _k) ? this.locale : locale as String?,
        uiFontSizePx: uiFontSizePx ?? this.uiFontSizePx,
        interfaceMode: interfaceMode ?? this.interfaceMode,
        performanceMode: performanceMode ?? this.performanceMode,
        notificationsEnabled: notificationsEnabled ?? this.notificationsEnabled,
        notificationSound: notificationSound ?? this.notificationSound,
        lastRoute: identical(lastRoute, _k) ? this.lastRoute : lastRoute as String?,
        lastEditorId: lastEditorId ?? this.lastEditorId,
        lastAgentProvider: lastAgentProvider ?? this.lastAgentProvider,
        settingsLastSection: settingsLastSection ?? this.settingsLastSection,
        sidebarWidthPx: sidebarWidthPx ?? this.sidebarWidthPx,
      );
}

const Object _k = Object();
const supportedLocales = ['en', 'ar']; // English + Arabic only
const minUiFontPx = 12, maxUiFontPx = 20;

/// Normalizes any stored locale to a supported one or null. Chinese (and
/// anything else) from old web data falls back to system.
String? normalizeLocale(String? raw) {
  if (raw == null) return null;
  final l = raw.toLowerCase().split(RegExp('[-_]')).first;
  return supportedLocales.contains(l) ? l : null;
}

final settingsProvider = NotifierProvider<SettingsNotifier, AppSettings>(SettingsNotifier.new);

class SettingsNotifier extends Notifier<AppSettings> {
  late PrefsRepository _p;

  @override
  AppSettings build() {
    _p = ref.watch(prefsRepositoryProvider);
    final theme = ThemeSetting.values.where((t) => t.name == _p.getString(PrefsKeys.theme)).firstOrNull ??
        ThemeSetting.system;
    final mode = InterfaceMode.values
            .where((m) => m.name == _p.getString(PrefsKeys.interfaceMode))
            .firstOrNull ??
        InterfaceMode.standard;
    final fs = _p.getInt(PrefsKeys.uiFontSizePx);
    return AppSettings(
      theme: theme,
      darkVariant: _p.getString(PrefsKeys.darkVariant) ?? 'default',
      locale: normalizeLocale(_p.getString(PrefsKeys.localePreference)),
      uiFontSizePx: (fs ?? 14).clamp(minUiFontPx, maxUiFontPx),
      interfaceMode: mode,
      performanceMode: _p.getBool(PrefsKeys.performanceMode, or: false),
      notificationsEnabled: _p.getBool(PrefsKeys.notificationEnabled, or: true),
      notificationSound: _p.getBool(PrefsKeys.notificationSoundEnabled, or: true),
      lastRoute: _p.getString(PrefsKeys.lastRoute),
      lastEditorId: _p.getString(PrefsKeys.lastEditorId),
      lastAgentProvider: _p.getString(PrefsKeys.lastAgentProvider),
      settingsLastSection: _p.getString(PrefsKeys.settingsLastSection),
      sidebarWidthPx: _p.getInt(PrefsKeys.sidebarWidthPx),
    );
  }

  void setTheme(ThemeSetting t) {
    state = state.copyWith(theme: t);
    _p.setString(PrefsKeys.theme, t.name);
  }

  void setDarkVariant(String v) {
    state = state.copyWith(darkVariant: v);
    _p.setString(PrefsKeys.darkVariant, v);
  }

  /// null = follow system. Unsupported locales are rejected (no Chinese).
  void setLocale(String? l) {
    final n = normalizeLocale(l);
    state = state.copyWith(locale: n);
    if (n == null) {
      _p.remove(PrefsKeys.localePreference);
    } else {
      _p.setString(PrefsKeys.localePreference, n);
    }
  }

  void setUiFontSizePx(int px) {
    final v = px.clamp(minUiFontPx, maxUiFontPx);
    state = state.copyWith(uiFontSizePx: v);
    _p.setInt(PrefsKeys.uiFontSizePx, v);
  }

  void setInterfaceMode(InterfaceMode m) {
    state = state.copyWith(interfaceMode: m);
    _p.setString(PrefsKeys.interfaceMode, m.name);
  }

  void setPerformanceMode(bool v) {
    state = state.copyWith(performanceMode: v);
    _p.setBool(PrefsKeys.performanceMode, v);
  }

  void setNotifications({bool? enabled, bool? sound}) {
    state = state.copyWith(notificationsEnabled: enabled, notificationSound: sound);
    if (enabled != null) _p.setBool(PrefsKeys.notificationEnabled, enabled);
    if (sound != null) _p.setBool(PrefsKeys.notificationSoundEnabled, sound);
  }

  void setLastRoute(String? r) {
    state = state.copyWith(lastRoute: r);
    if (r == null) {
      _p.remove(PrefsKeys.lastRoute);
    } else {
      _p.setString(PrefsKeys.lastRoute, r);
    }
  }

  void setSidebarWidth(int px) {
    state = state.copyWith(sidebarWidthPx: px);
    _p.setInt(PrefsKeys.sidebarWidthPx, px);
  }

  void setLastAgentProvider(String v) {
    state = state.copyWith(lastAgentProvider: v);
    _p.setString(PrefsKeys.lastAgentProvider, v);
  }

  void setSettingsSection(String v) {
    state = state.copyWith(settingsLastSection: v);
    _p.setString(PrefsKeys.settingsLastSection, v);
  }
}

// =================== Banners / quota reminders / feature flags ===================

class BannersState {
  const BannersState({this.dismissed = const {}, this.reminderExpiry = const {}});
  final Set<String> dismissed; // session-scoped banner ids
  final Map<String, int> reminderExpiry; // key -> epoch ms
}

final bannersProvider = NotifierProvider<BannersNotifier, BannersState>(BannersNotifier.new);

class BannersNotifier extends Notifier<BannersState> {
  late PrefsRepository _p;
  late int Function() _now;
  @override
  BannersState build() {
    _p = ref.watch(prefsRepositoryProvider);
    _now = ref.watch(clockProvider).nowMs;
    final r = _p.getJsonMap('${PrefsKeys.startPlanReminderPrefix}expiry');
    return BannersState(reminderExpiry: (r ?? {}).map((k, v) => MapEntry(k, v as int)));
  }

  void dismiss(String id) => state = BannersState(dismissed: {...state.dismissed, id}, reminderExpiry: state.reminderExpiry);
  bool isDismissed(String id) => state.dismissed.contains(id);

  void snoozeReminder(String key, Duration d) {
    final m = {...state.reminderExpiry, key: _now() + d.inMilliseconds};
    state = BannersState(dismissed: state.dismissed, reminderExpiry: m);
    _p.setJson('${PrefsKeys.startPlanReminderPrefix}expiry', m);
  }

  bool reminderActive(String key) => (state.reminderExpiry[key] ?? 0) <= _now();
}

class FeatureFlags {
  const FeatureFlags({this.dynamicWorkflowAvailable = false, this.codingPlanSubscribed = false});
  final bool dynamicWorkflowAvailable, codingPlanSubscribed;
}

final featureFlagsProvider =
    NotifierProvider<FeatureFlagsNotifier, FeatureFlags>(FeatureFlagsNotifier.new);

class FeatureFlagsNotifier extends Notifier<FeatureFlags> {
  @override
  FeatureFlags build() => const FeatureFlags();
  void set({bool? dynamicWorkflow, bool? codingPlan}) => state = FeatureFlags(
      dynamicWorkflowAvailable: dynamicWorkflow ?? state.dynamicWorkflowAvailable,
      codingPlanSubscribed: codingPlan ?? state.codingPlanSubscribed);
}

// =================== Pending commands (crash recovery of optimistic commands) ===================

/// `zcode-v4-pending-commands:v1`: ids of commands sent but not yet confirmed.
/// On restart they drive the recovery banner; nothing is ever replayed.
class PendingCommandsLedger {
  PendingCommandsLedger(this.prefs);
  final PrefsRepository prefs;
  static const maxEntries = 200;

  List<Map<String, dynamic>> read() {
    final m = prefs.getJsonMap(PrefsKeys.v4PendingCommands);
    if (m == null || m['version'] != 1) return [];
    return ((m['entries'] as List?) ?? []).whereType<Map<String, dynamic>>().toList();
  }

  void add(String commandId, String sessionId, String type, int at) {
    final l = read().where((e) => e['commandId'] != commandId).toList()
      ..add({'commandId': commandId, 'sessionId': sessionId, 'type': type, 'at': at});
    final b = l.length > maxEntries ? l.sublist(l.length - maxEntries) : l;
    prefs.setString(PrefsKeys.v4PendingCommands, jsonEncode({'version': 1, 'entries': b}));
  }

  void settle(String commandId) {
    final l = read();
    final n = l.where((e) => e['commandId'] != commandId).toList();
    if (n.length != l.length) {
      prefs.setString(PrefsKeys.v4PendingCommands, jsonEncode({'version': 1, 'entries': n}));
    }
  }

  List<Map<String, dynamic>> forSession(String sessionId) =>
      read().where((e) => e['sessionId'] == sessionId).toList();
}

final pendingCommandsLedgerProvider =
    Provider<PendingCommandsLedger>((ref) => PendingCommandsLedger(ref.watch(prefsRepositoryProvider)));
