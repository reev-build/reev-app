import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_l10n/reev_l10n.dart' show ReevL10n, formatDate, formatTime12;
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

/// A run's time as the user reads it: the app's own date and digit policy
/// (reev_l10n digits.dart), which is what keeps an Arabic row Arabic. The previous
/// label was `DateTime.toString().substring(0, 16)`, a left-to-right ISO stamp in the
/// middle of a right-to-left row.
String runTimeLabel(DateTime at, {String locale = 'en'}) {
  final t = at.toLocal();
  final clock = formatTime12(t, locale: locale);
  try {
    return '${formatDate(t, locale: locale)} $clock';
  } catch (_) {
    // intl throws for a locale whose date symbols were never loaded. main() awaits
    // initDateSymbols() before the first frame, so the app never lands here; a unit
    // test or a fixture can, and a run list must not go down with it. The fallback
    // is a plain stamp, visibly unlocalized rather than an exception.
    String two(int n) => n.toString().padLeft(2, '0');
    return '${t.year}-${two(t.month)}-${two(t.day)} $clock';
  }
}

/// A run's duration as the user reads it, in the reference's shape
/// (packages/ui/src/settings/automationFormat.ts:469): "-" while the run has no end
/// yet, "3s" under a minute, "1m 20s" above it, and no hours branch. The unit words
/// are the app's own `workflows.hub.time.duration` ids, so an Arabic row reads
/// "3 ث" / "1 د 20 ث" instead of carrying Latin letters into a right-to-left line.
String runDurationLabel(int? ms, {ReevL10n? l10n}) {
  if (ms == null || ms < 0) return '-';
  final total = (ms / 1000).round();
  final minutes = total ~/ 60;
  final seconds = total % 60;
  if (l10n == null) {
    return minutes > 0 ? '${minutes}m ${seconds}s' : '${seconds}s';
  }
  return minutes > 0
      ? l10n.workflowsHubTimeDurationMinutes(minutes, seconds)
      : l10n.workflowsHubTimeDurationSeconds(seconds);
}

/// Automations over the hub `scheduler` channel (one JSON object per call).
class HubAutomationsSource implements AutomationsSource {
  HubAutomationsSource(this._rpc, this._workspace,
      {int Function()? nowMs,
      String Function(DateTime)? formatRunTime,
      String Function(int? ms)? formatRunDuration})
      : _now = nowMs ?? (() => DateTime.now().millisecondsSinceEpoch),
        _fmt = formatRunTime ?? runTimeLabel,
        _dur = formatRunDuration ?? runDurationLabel;
  final HostRpc? Function() _rpc;
  final String? Function() _workspace;
  final int Function() _now;

  /// How a run's time is written. The app passes one built from the screen's own
  /// locale; the default is the English shape, so a caller with no locale (a test, a
  /// fixture) still gets a date a person can read rather than an ISO substring.
  final String Function(DateTime) _fmt;

  /// How a run's length is written; the app passes one built from the same l10n the
  /// time label comes from, so both halves of the line read in one language.
  final String Function(int? ms) _dur;

  /// Raw schedule + permission profile per id, kept so an edit that does not
  /// touch them (cron, runAt, interval, other profiles) is sent back as is.
  final _rawSchedule = <String, Map<String, dynamic>>{};
  final _rawProfile = <String, String>{};
  final _rawWorkspace = <String, String>{};

  /// The host refuses `permissionProfile: bypassPermissions` unless the save also
  /// carries `allowBypass` (scheduler.rs:75-76). That consent is the user's, given
  /// once when the automation was stored, so it is read back from the same list
  /// reply and sent again only while the profile is unchanged.
  final _rawAllowBypass = <String, bool>{};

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
      _rawAllowBypass[id] = e['allowBypass'] == true;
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
        // The stored profile, not a relabelled one: `readonly` is the host's own
        // default (scheduler.rs:73) and the picker offers it under that name.
        profile: _rawProfile[id]!,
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
            timeLabel: _fmt(at),
            durationLabel: _dur(dur),
            summary: '${r['summary'] ?? ''}',
          ),
        ));
      }
      // The badge counts what this list holds, not the host's `unread` from the same
      // reply: the host counts every unread run, including rows outside the last 50
      // and the `needs_approval` ones drawn below, so its number would badge rows the
      // tab does not show. Read as a property of the list, it cannot disagree with it.
      //
      // A run waiting on approval is shown as blocked, with the host's own words,
      // and opens nothing: the scheduler has no approve/deny command (rpc.rs:1253-1290
      // only pushes `needsApproval`), so a sheet with two buttons that cannot act
      // would be worse than the silence this replaces.
      if (st == 'needs_approval') {
        inbox.add(InboxItem(
          id: '${r['runId']}',
          automationName: a.name,
          kind: InboxKind.blocked,
          at: at,
          body: '${r['what'] ?? r['summary'] ?? ''}',
          read: r['read'] == true,
        ));
      }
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
    final tpl = await _templates();
    return AutomationsData(
      // The host's profiles, never a name it does not know: `default` was not in
      // PROFILES (scheduler.rs:14), so a pick of it could only become `readonly`
      // on the way out. readonly first, because it is what a new automation gets.
      profiles: _profilesFor(list, tpl),
      templates: tpl,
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
    // Sent as it is: dropping it made the host fall back to `readonly`, so an
    // automation stored as `acceptEdits` came back read-only after any edit.
    // `default` is the name the editor's single chip used to carry and is not one of
    // the host's PROFILES (scheduler.rs:14); it means what the host calls
    // `readonly`, so it is translated here rather than sent and refused.
    final picked = a.profile.trim();
    final profile = picked.isEmpty || picked == 'default' ? 'readonly' : picked;
    final allowBypass = profile == _rawProfile[a.id] && (_rawAllowBypass[a.id] ?? false);
    await _call('save', {
      'automation': {
        if (!isNew) 'id': a.id,
        'name': a.name,
        'prompt': a.prompt,
        'workspace': ws,
        'schedule': keepRaw ? raw : scheduleTo(a.schedule),
        // The editor only exposes the USD cap; turns/tokens use fixed caps.
        'budget': {'maxTurns': 50, 'maxTokens': 2000000, 'maxUsd': a.budgetUsd},
        'permissionProfile': profile,
        if (allowBypass) 'allowBypass': true,
        'enabled': a.enabled,
      },
      'source': 'user',
    });
  }

  /// The create sheet's starting points, read from the host (`scheduler`
  /// `templates`, rpc.rs:1285) for the workspace being edited. A template that
  /// cannot be read leaves the row absent rather than failing the page: the list
  /// and the runs are what the page is for.
  Future<List<AutomationTemplate>> _templates() async {
    final ws = _workspace();
    if (ws == null || ws.isEmpty) return const [];
    try {
      final r = await _call('templates', {'workspace': ws});
      final rows = r['templates'] is List ? r['templates'] as List : const [];
      final out = <AutomationTemplate>[];
      for (final e in rows.whereType<Map>()) {
        final name = '${e['name'] ?? ''}';
        if (name.isEmpty) continue;
        final b = e['budget'] is Map ? e['budget'] as Map : const {};
        out.add(AutomationTemplate(
          id: '${out.length}',
          name: name,
          // The host's templates carry no description (scheduler.rs:385-395).
          description: '',
          prompt: '${e['prompt'] ?? ''}',
          schedule: scheduleFrom(
              e['schedule'] is Map ? (e['schedule'] as Map).cast<String, dynamic>() : null),
          profile: '${e['permissionProfile'] ?? 'readonly'}',
          budgetUsd: (b['maxUsd'] as num?)?.toDouble(),
        ));
      }
      return out;
    } catch (_) {
      return const [];
    }
  }

  /// readonly, then every profile the store or a template actually uses, in the
  /// order they were seen. No profile the host would refuse.
  static List<String> _profilesFor(
      List<Automation> stored, List<AutomationTemplate> tpl) {
    final out = <String>['readonly'];
    for (final p in <String?>[
      for (final a in stored) a.profile,
      for (final t in tpl) t.profile,
    ]) {
      if (p != null && p.isNotEmpty && !out.contains(p)) out.add(p);
    }
    return out;
  }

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
