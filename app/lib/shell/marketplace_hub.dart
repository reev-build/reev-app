import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'package:reev_design/reev_design.dart' show ReevRunStatus, ReevAutomationRun;

import 'host_services.dart';

class InstalledPlugin {
  const InstalledPlugin(this.name, this.marketplace, this.enabled);
  final String name, marketplace;
  final bool enabled;
}

/// Installed plugins from `host/plugins/getOverview` (read-only on the hub:
/// there is no marketplace catalog or installer channel yet). Null = no hub.
final installedPluginsProvider = FutureProvider<List<InstalledPlugin>?>((
  ref,
) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  final r = await rpc('host/plugins/getOverview', {});
  final rows = r is Map && r['plugins'] is List ? r['plugins'] as List : const [];
  return [
    for (final e in rows)
      if (e is Map)
        InstalledPlugin(
          '${e['name'] ?? ''}',
          '${e['marketplace'] ?? ''}',
          e['enabled'] == true,
        ),
  ];
});

/// One plugin in the store (reference: StorePluginItem), joined from the
/// hub overview: availablePlugins (catalog) + installedPlugins.
class StorePlugin {
  const StorePlugin({
    required this.name,
    required this.marketplace,
    required this.displayName,
    this.description = '',
    this.category = '',
    this.author = '',
    this.version = '',
    this.installed = false,
    this.enabled = true,
    this.updatePending = false,
    this.community = false,
    this.paid = false,
    this.official = false,
  });
  final String name, marketplace, displayName, description, category, author, version;
  final bool installed, enabled, updatePending, community, paid, official;
  String get id => '$name@$marketplace';
}

class StoreMarketplace {
  const StoreMarketplace(this.id, this.name,
      {this.source = '', this.official = false, this.lastUpdated, this.refreshFailed = false, this.pluginCount = 0});
  final String id, name, source;
  final bool official, refreshFailed;
  final String? lastUpdated;
  final int pluginCount;
}

class PluginStoreData {
  const PluginStoreData({this.items = const [], this.marketplaces = const []});
  final List<StorePlugin> items;
  final List<StoreMarketplace> marketplaces;
  bool get hasSources => marketplaces.isNotEmpty;
}

/// Reference "public" sources are the official marketplaces; the hub marks
/// them with marketplaces[].isOfficial (fallback: the two known ids).
const officialMarketplaceIds = {'zcode-official', 'claude-plugins-official'};
bool isPublicMarketplace(String id) => officialMarketplaceIds.contains(id);

PluginStoreData parsePluginStore(Object? raw, {String lang = 'en'}) {
  final m = raw is Map ? raw : const {};
  String loc(Map? l, String k, String base) {
    final i18n = l?['${k}I18n'];
    if (i18n is Map) {
      final v = i18n[lang] ?? i18n.entries
          .where((e) => '${e.key}'.split('-').first == lang)
          .map((e) => e.value)
          .firstOrNull;
      if (v is String && v.isNotEmpty) return v;
    }
    return base;
  }

  final installed = <String, Map>{};
  for (final e in (m['installedPlugins'] is List ? m['installedPlugins'] as List : const []).whereType<Map>()) {
    installed['${e['name'] ?? e['id']}@${e['marketplace']}'] = e;
  }
  for (final e in (m['plugins'] is List ? m['plugins'] as List : const []).whereType<Map>()) {
    installed.putIfAbsent('${e['name'] ?? e['id']}@${e['marketplace']}', () => e);
  }
  final officialIds = <String>{
    for (final e in (m['marketplaces'] is List ? m['marketplaces'] as List : const []).whereType<Map>())
      if (e['isOfficial'] == true) '${e['id'] ?? e['name']}',
    ...officialMarketplaceIds,
  };
  final items = <StorePlugin>[];
  final seen = <String>{};
  StorePlugin build(Map e, Map? inst) {
    final l = e['listing'] is Map ? e['listing'] as Map : null;
    final name = '${e['name'] ?? e['id']}';
    final mk = '${e['marketplace'] ?? ''}';
    return StorePlugin(
      name: name,
      marketplace: mk,
      displayName: loc(l, 'displayName', '${l?['displayName'] ?? name}'),
      description: loc(l, 'description', '${e['description'] ?? inst?['description'] ?? ''}'),
      category: '${l?['category'] ?? ''}',
      author: '${l?['author'] ?? e['author'] ?? ''}',
      version: '${inst?['version'] ?? e['version'] ?? ''}',
      installed: inst != null || e['installed'] == true,
      official: officialIds.contains(mk),
      enabled: inst?['enabled'] != false,
      updatePending: const {'update-available', 'version-changed'}.contains('${inst?['updateStatus'] ?? ''}'),
      community: '${l?['publisherType']}' == 'community',
      paid: l?['requiresPaidPlan'] == true,
    );
  }

  for (final e in (m['availablePlugins'] is List ? m['availablePlugins'] as List : const []).whereType<Map>()) {
    final it = build(e, installed['${e['name']}@${e['marketplace']}']);
    if (seen.add(it.id)) items.add(it);
  }
  for (final k in installed.keys) {
    if (seen.contains(k)) continue;
    final it = build(installed[k]!, installed[k]);
    if (seen.add(it.id)) items.add(it);
  }
  return PluginStoreData(
    items: items,
    marketplaces: [
      for (final e in (m['marketplaces'] is List ? m['marketplaces'] as List : const []).whereType<Map>())
        StoreMarketplace('${e['id'] ?? e['name']}', '${e['name'] ?? e['id']}',
            source: e['source'] is String ? e['source'] as String : '',
            official: officialIds.contains('${e['id'] ?? e['name']}'),
            lastUpdated: e['lastUpdated'] == null ? null : '${e['lastUpdated']}',
            refreshFailed: e['refreshFailure'] != null,
            pluginCount: (e['pluginCount'] as num?)?.toInt() ?? 0),
    ],
  );
}

/// Store overview (host/plugins/getOverview). Null = no hub.
final pluginStoreProvider = FutureProvider.autoDispose<PluginStoreData?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  return parsePluginStore(await rpc('host/plugins/getOverview', {}));
});

/// Store actions; each returns an error text or null. Method names follow
/// the reference plugin-management service (install/uninstall/update/
/// updateMarketplace); a hub without them answers unknownCommand and the
/// UI shows the failure.
Future<String?> pluginAction(HostRpc? rpc, String cmd, Map<String, dynamic> p) async {
  if (rpc == null) return 'offline';
  try {
    await rpc('host/plugins/$cmd', p);
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Automations over the hub `scheduler` channel (one JSON object per call).
class HubAutomationsSource implements AutomationsSource {
  HubAutomationsSource(this._rpc, this._workspace, {int Function()? nowMs})
      : _now = nowMs ?? (() => DateTime.now().millisecondsSinceEpoch);
  final HostRpc? Function() _rpc;
  final String? Function() _workspace;
  final int Function() _now;

  /// Raw schedule + permission profile per id, kept so an edit that does not
  /// touch them (cron, runAt, interval, other profiles) is sent back as is.
  final _rawSchedule = <String, Map<String, dynamic>>{};
  final _rawProfile = <String, String>{};
  final _rawWorkspace = <String, String>{};

  Future<Map<String, dynamic>> _call(String cmd, Map<String, dynamic> p) async {
    final rpc = _rpc();
    if (rpc == null) throw StateError('scheduler unavailable');
    final r = await rpc('host/scheduler/$cmd', p);
    return r is Map ? r.cast<String, dynamic>() : const {};
  }

  static DateTime? _ms(Object? v) =>
      v is num ? DateTime.fromMillisecondsSinceEpoch(v.toInt()) : null;

  static ReevRunStatus? _status(Object? s) => switch ('$s') {
        'ok' => ReevRunStatus.success,
        'failed' => ReevRunStatus.failed,
        'running' => ReevRunStatus.running,
        'missed' || 'cancelled' => ReevRunStatus.skipped,
        _ => null,
      };

  /// A stored schedule is `{"cron","tzOffsetMin"}`, `{"rule",...}`,
  /// `{"runAt"}` or `{"intervalMin"}` (reev-extensions/src/scheduler.rs,
  /// `normalize`). `scheduler/list` hands the stored object through, so a
  /// monthly or custom automation arrives as its 5-field expression: read the
  /// cron first. The rule branch below is the same reduction the host does in
  /// `sched::schedule_rule_definition` (used by reev-hub/src/ports_glue.rs:77
  /// to fill `cronExpr`) and has to be kept in step with it - two
  /// implementations of one mapping in two languages drift, and the drift looks
  /// like a rendering bug.
  static AutomationSchedule scheduleFrom(Map? sch) {
    final cron = sch?['cron'];
    if (cron is String && cron.trim().isNotEmpty) {
      return AutomationSchedule.fromCron(cron);
    }
    // Shapes the six frequencies cannot express keep their own words. A
    // one-shot and a raw interval are shown as what they are and saved back
    // unchanged; showing them as Daily is how a one-shot becomes a daily cron
    // the first time someone edits its time.
    final at = sch?['runAt'];
    if (at is num) {
      return AutomationSchedule(null, other: {'runAt': at.toInt()});
    }
    final every = sch?['intervalMin'];
    if (every is num) {
      return AutomationSchedule(null, other: {'intervalMin': every.toInt()});
    }
    final rule = sch?['rule'];
    if (rule is Map) {
      final h = (rule['hour'] as num?)?.toInt() ?? 0;
      final m = (rule['minute'] as num?)?.toInt() ?? 0;
      switch ('${rule['unit']}') {
        case 'hourly':
          return AutomationSchedule(ScheduleFrequency.hourly, hour: h, minute: m);
        case 'daily':
          return AutomationSchedule(ScheduleFrequency.daily, hour: h, minute: m);
        case 'weekly':
          final d = [
            for (final x in (rule['weekdays'] as List? ?? const []))
              if (x is num) x.toInt(),
          ]..sort();
          if (d.join(',') == '1,2,3,4,5') {
            return AutomationSchedule(ScheduleFrequency.weekdays, hour: h, minute: m);
          }
          final w = d.isEmpty ? 1 : d.first;
          return AutomationSchedule(ScheduleFrequency.weekly,
              hour: h, minute: m, weekday: w == 0 ? DateTime.sunday : w);
      }
    }
    // No schedule object at all is not a shape the picker cannot express, it is
    // a record with nothing to show: the old default stays, and `_rawSchedule`
    // having no entry for it can never collide with the keep-raw path below.
    if (sch == null) return const AutomationSchedule(ScheduleFrequency.daily);
    return AutomationSchedule(null, other: Map<String, dynamic>.from(sch));
  }

  /// One shape on the way out: the cron expression the store keeps, whatever
  /// the frequency. `scheduler::normalize` validates it with
  /// `sched::is_valid_cron_expr` and refuses anything else, so a schedule this
  /// sends is either accepted or visibly rejected - never quietly rewritten.
  Map<String, dynamic> scheduleTo(AutomationSchedule s) => {
        'cron': s.cron,
        'tzOffsetMin': DateTime.now().timeZoneOffset.inMinutes,
      };

  static bool _same(AutomationSchedule a, AutomationSchedule b) =>
      a.cron == b.cron;

  @override
  Future<AutomationsData> load() async {
    final now = _now();
    final l = await _call('list', {'nowMs': now});
    final rows = l['automations'] is List ? l['automations'] as List : const [];
    final byId = <String, Automation>{};
    final list = <Automation>[];
    for (final e in rows.whereType<Map>()) {
      final id = '${e['id']}';
      final sch = e['schedule'] is Map ? (e['schedule'] as Map).cast<String, dynamic>() : null;
      if (sch != null) _rawSchedule[id] = sch;
      _rawProfile[id] = '${e['permissionProfile'] ?? 'readonly'}';
      _rawWorkspace[id] = '${e['workspace'] ?? ''}';
      final b = e['budget'] is Map ? e['budget'] as Map : const {};
      final last = e['lastRun'] is Map ? e['lastRun'] as Map : const {};
      final a = Automation(
        id: id,
        name: '${e['name'] ?? ''}',
        prompt: '${e['prompt'] ?? ''}',
        schedule: scheduleFrom(sch),
        enabled: e['enabled'] != false,
        budgetUsd: (b['maxUsd'] as num?)?.toDouble() ?? 1,
        profile: _rawProfile[id] == 'readonly' ? 'default' : _rawProfile[id]!,
        lastRunAt: _ms(e['lastRunMs']),
        lastStatus: _status(last['status']),
        nextRunAt: _ms(e['nextRunMs']),
      );
      byId[id] = a;
      list.add(a);
    }
    final rr = await _call('runs', {'limit': 50});
    final runs = rr['runs'] is List ? rr['runs'] as List : const [];
    final missed = <String, int>{};
    final hist = <(Automation, ReevAutomationRun)>[];
    final inbox = <InboxItem>[];
    for (final r in runs.whereType<Map>()) {
      final a = byId['${r['automationId']}'];
      if (a == null) continue;
      final st = '${r['status']}';
      if (st == 'missed') missed['${a.id}'] = (missed['${a.id}'] ?? 0) + 1;
      final at = _ms(r['finishedMs']) ?? _ms(r['startedMs']) ?? _ms(r['scheduledMs']) ?? DateTime.fromMillisecondsSinceEpoch(now);
      final rs = _status(st);
      if (rs != null) {
        final dur = (r['durationMs'] as num?)?.toInt();
        hist.add((
          a,
          ReevAutomationRun(
            status: rs,
            timeLabel: at.toLocal().toString().substring(0, 16),
            durationLabel: dur == null ? '' : '${(dur / 1000).round()}s',
            summary: '${r['summary'] ?? ''}',
          ),
        ));
      }
      // needs_approval stays out of the inbox: the approve/deny command is
      // not wired yet, so showing it would offer a dead button.
      if (st == 'ok' || st == 'failed') {
        inbox.add(InboxItem(
          id: '${r['runId']}',
          automationName: a.name,
          kind: st == 'ok' ? InboxKind.result : InboxKind.failure,
          at: at,
          body: '${r['summary'] ?? ''}',
          read: r['read'] == true,
        ));
      }
    }
    return AutomationsData(
      automations: [
        for (final a in list)
          Automation(
            id: a.id,
            name: a.name,
            prompt: a.prompt,
            schedule: a.schedule,
            enabled: a.enabled,
            budgetUsd: a.budgetUsd,
            profile: a.profile,
            lastRunAt: a.lastRunAt,
            lastStatus: a.lastStatus,
            nextRunAt: a.nextRunAt,
            missedRuns: missed[a.id] ?? 0,
          ),
      ],
      inbox: inbox,
      runs: hist,
    );
  }

  @override
  Future<void> save(Automation a) async {
    final raw = _rawSchedule[a.id];
    // A schedule the picker cannot express is never reduced: it goes back as it
    // came, so a one-shot cannot become a daily by accident. Only picking a
    // frequency replaces it, and that is a deliberate act.
    final unsupported = a.schedule.frequency == null;
    if (unsupported && raw == null) {
      throw StateError('stored schedule unavailable; refusing to rewrite it');
    }
    final keepRaw =
        raw != null && (unsupported || _same(scheduleFrom(raw), a.schedule));
    final ws = _rawWorkspace[a.id]?.isNotEmpty == true
        ? _rawWorkspace[a.id]
        : _workspace();
    if (ws == null || ws.isEmpty) throw StateError('no workspace');
    final isNew = a.id.startsWith('new-');
    final profile = a.profile == 'default' ? null : a.profile;
    await _call('save', {
      'automation': {
        if (!isNew) 'id': a.id,
        'name': a.name,
        'prompt': a.prompt,
        'workspace': ws,
        'schedule': keepRaw ? raw : scheduleTo(a.schedule),
        // The editor only exposes the USD cap; turns/tokens use fixed caps.
        'budget': {'maxTurns': 50, 'maxTokens': 2000000, 'maxUsd': a.budgetUsd},
        if (profile != null && profile != 'bypassPermissions')
          'permissionProfile': profile,
        'enabled': a.enabled,
      },
      'source': 'user',
    });
  }

  AutomationSettings _settings = const AutomationSettings();

  /// The scheduler has no read command for settings, so this returns what
  /// this session last saved (defaults before that).
  @override
  Future<AutomationSettings> loadSettings() async => _settings;

  @override
  Future<void> saveSettings(AutomationSettings s) async {
    await _call('settings', s.toWire().cast<String, dynamic>());
    _settings = s;
  }

  @override
  @override
  Future<void> delete(String id) async {
    await _call('delete', {'id': id});
    _rawSchedule.remove(id);
    _rawProfile.remove(id);
    _rawWorkspace.remove(id);
  }

  @override
  Future<void> setEnabled(String id, bool enabled) async {
    await _call('setEnabled', {'id': id, 'enabled': enabled});
  }

  @override
  Future<void> markRead(String inboxId) async {
    try {
      await _call('markRead', {'runIds': [inboxId]});
    } catch (_) {}
  }

  @override
  Future<void> decide(String inboxId, {required bool approve}) async =>
      throw StateError('approval unavailable');
}
