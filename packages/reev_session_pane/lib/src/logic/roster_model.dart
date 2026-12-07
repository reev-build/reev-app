// Port of workflow-timeline/roster-model.ts: the station roster. Once a
// station's participants pass the threshold, the pill column becomes "a few
// pinned pills + the rest". Only the pure partition lives here: who is pinned,
// who is the rest, how many per status. Card, round summary, confirm dialog
// and side pane all use one rule (invariant 1).
//
// Subagents the table cannot list (`station.unlisted`) have no pill, but the
// threshold, totals, counts and "n more" count them: a station's numbers do not
// shrink when its subagents leave the table, only the rows do.
import 'timeline_model.dart';
import 'workflow_graph.dart';

/// A station with at most this many participants keeps the pill column.
const int rosterThreshold = 6;

/// Pinned pills on the card: five plus the "n more" row = six pills of height.
const int rosterPinsCard = 5;

/// Pinned pills in the side pane.
const int rosterPinsPane = 5;

/// Faces stacked on the "n more" row.
const int rosterDeck = 3;

/// Counts per status. Keys are always all four statuses.
typedef RosterCounts = Map<StepRunStatus, int>;

RosterCounts _zeroCounts() => {for (final s in StepRunStatus.values) s: 0};

/// Out-of-table subagents (`station.unlisted`): counted, never drawn.
/// `settled` are known finished, `failed <= settled`; `actors - settled` still run.
class RosterUnlisted {
  const RosterUnlisted({this.actors = 0, this.settled = 0, this.failed = 0});
  final int actors;
  final int settled;
  final int failed;
}

class StationRoster {
  const StationRoster({
    required this.pinned,
    required this.rest,
    required this.counts,
    required this.unlisted,
    required this.total,
  });

  /// Pinned pills: asking -> running -> failed -> participant order; slots never empty.
  final List<TimelinePill> pinned;

  /// Participants not pinned, in participant order. Unlisted are not here.
  final List<TimelinePill> rest;

  /// All participants (pinned and unlisted) by status; static pills count pending.
  final RosterCounts counts;
  final RosterUnlisted unlisted;
  final int total;
}

/// Static (no run) and pending look identical, and count the same.
StepRunStatus pillStatusOf(TimelinePill pill) =>
    pill.status ?? StepRunStatus.pending;

/// Instance key `siteId@ordinal`; pending questions attach to the asker by it.
String? pillInstanceKey(TimelinePill pill) => pill.instance == null
    ? null
    : '${pill.instance!.siteId}@${pill.instance!.ordinal}';

RosterCounts rosterCounts(List<TimelinePill> pills) {
  final counts = _zeroCounts();
  for (final pill in pills) {
    counts[pillStatusOf(pill)] = counts[pillStatusOf(pill)]! + 1;
  }
  return counts;
}

/// Adds the unlisted to a count: only `settled` have an outcome (failed ones go
/// to failed, the rest done); the rest are still pending. Born-rejected or
/// queue-evicted subagents are also in `actors`.
RosterCounts _addUnlisted(RosterCounts counts, RosterUnlisted u) {
  counts[StepRunStatus.done] =
      counts[StepRunStatus.done]! + (u.settled - u.failed);
  counts[StepRunStatus.failed] = counts[StepRunStatus.failed]! + u.failed;
  final pending = u.actors - u.settled;
  counts[StepRunStatus.pending] =
      counts[StepRunStatus.pending]! + (pending > 0 ? pending : 0);
  return counts;
}

/// Attention order: the "n more" deck shows the most urgent first.
const List<StepRunStatus> attentionOrder = [
  StepRunStatus.failed,
  StepRunStatus.running,
  StepRunStatus.pending,
  StepRunStatus.done,
];

int _attentionRank(StepRunStatus s) => attentionOrder.indexOf(s);

/// Stable attention sort: participant order is kept within a rank.
List<TimelinePill> _byAttention(List<TimelinePill> pills) {
  final decorated = [for (var i = 0; i < pills.length; i++) (i, pills[i])];
  decorated.sort((l, r) {
    final c =
        _attentionRank(pillStatusOf(l.$2)) - _attentionRank(pillStatusOf(r.$2));
    return c != 0 ? c : l.$1 - r.$1;
  });
  return [for (final d in decorated) d.$2];
}

/// Pin order asking -> running -> failed -> participant order. Running has no
/// cap. Within a bucket participant order is kept, so a running pin yields only
/// when it stops: pins change one at a time, never the whole column.
/// Returns null at or under the threshold (counting out-of-table subagents).
StationRoster? stationRoster(
  List<TimelinePill> pills, {
  required int pins,
  RosterUnlisted unlisted = const RosterUnlisted(),
}) {
  final total = pills.length + unlisted.actors;
  if (total <= rosterThreshold) return null;
  final counts = _addUnlisted(rosterCounts(pills), unlisted);

  final pinned = <TimelinePill>[];
  void pin(TimelinePill pill) {
    if (pinned.length < pins && !pinned.contains(pill)) pinned.add(pill);
  }

  for (final p in pills) {
    if (p.asking) pin(p);
  }
  for (final p in pills) {
    if (pillStatusOf(p) == StepRunStatus.running) pin(p);
  }
  for (final p in pills) {
    if (pillStatusOf(p) == StepRunStatus.failed) pin(p);
  }
  for (final p in pills) {
    pin(p);
  }
  final rest = [
    for (final p in pills)
      if (!pinned.contains(p)) p,
  ];
  return StationRoster(
      pinned: pinned,
      rest: rest,
      counts: counts,
      total: total,
      unlisted: unlisted);
}

/// A station's roster: the unlisted slot comes from the station, so card and
/// side pane read the same value. `nodesSettled` counts nodes, not people, so it
/// only feeds fraction, not this.
StationRoster? stationRosterOf(TimelineStation station, int pins) =>
    stationRoster(
      station.pills,
      pins: pins,
      unlisted: station.unlisted == null
          ? const RosterUnlisted()
          : RosterUnlisted(
              actors: station.unlisted!.actors,
              failed: station.unlisted!.failed,
              settled: station.unlisted!.settled),
    );

/// Counts line while the door is shut: everything behind it, the rest in the
/// table plus the unlisted.
RosterCounts rosterRestCounts(StationRoster roster) =>
    _addUnlisted(rosterCounts(roster.rest), roster.unlisted);

/// Content of the card's "n more" row.
class RosterMore {
  const RosterMore(
      {required this.count, required this.deck, required this.failed});

  /// Participants not pinned (unlisted included).
  final int count;

  /// Stacked faces: first of the rest by attention order. Unlisted have no face.
  final List<TimelinePill> deck;

  /// Failed hidden behind this row (pinned excluded, unlisted failures included).
  final int failed;
}

RosterMore rosterMore(StationRoster roster, [int deck = rosterDeck]) {
  final pinnedFailed = roster.pinned
      .where((p) => pillStatusOf(p) == StepRunStatus.failed)
      .length;
  final ordered = _byAttention(roster.rest);
  return RosterMore(
    count: roster.rest.length + roster.unlisted.actors,
    deck: ordered.length > deck ? ordered.sublist(0, deck) : ordered,
    failed: roster.counts[StepRunStatus.failed]! - pinnedFailed,
  );
}

/// One group in the side pane roll: the rest at one status, participant order.
class RollGroup {
  const RollGroup(this.status, this.pills);
  final StepRunStatus status;
  final List<TimelinePill> pills;
}

/// The roll behind the door: the rest grouped by status in attention order,
/// empty groups absent.
List<RollGroup> rosterRoll(StationRoster roster) => [
      for (final status in attentionOrder)
        if (roster.rest.any((p) => pillStatusOf(p) == status))
          RollGroup(status, [
            for (final p in roster.rest)
              if (pillStatusOf(p) == status) p,
          ]),
    ];
