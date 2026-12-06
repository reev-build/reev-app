import 'package:reev_l10n/reev_l10n.dart';

/// How the hub classified a preflight issue. A blocking issue stops the
/// publish, a warning is content that will be skipped, and a deferred issue is
/// something the hub re-checks when publishing.
enum ShareIssueSeverity { blocking, warning, deferred }

/// The hub caps an issue list at this many entries; the sheet shows the same
/// number so it never claims to list what it dropped.
const shareIssueCap = 5;

/// One preflight issue, as much of the hub's FailureIssue as the sheet reads.
/// Only [code] and [scope] are guaranteed on the wire; every other field is
/// optional, so each read here tolerates a missing or oddly typed value.
class ShareIssue {
  const ShareIssue({
    required this.severity,
    required this.code,
    this.scope,
    this.turnOrdinal,
    this.artifactDisplayName,
    this.artifactType,
    this.actual,
    this.limit,
    this.availability,
  });

  final ShareIssueSeverity severity;
  final String code;
  final String? scope;
  final int? turnOrdinal;
  final String? artifactDisplayName;
  final String? artifactType;
  final num? actual;
  final num? limit;
  final String? availability;

  /// Reads one wire issue. Anything that is not a map with a string code is
  /// dropped rather than shown as an empty row.
  static ShareIssue? fromWire(ShareIssueSeverity severity, Object? wire) {
    if (wire is! Map) return null;
    final code = wire['code'];
    if (code is! String || code.isEmpty) return null;
    return ShareIssue(
      severity: severity,
      code: code,
      scope: _str(wire['scope']),
      turnOrdinal: _int(wire['turnOrdinal']),
      artifactDisplayName: _str(wire['artifactDisplayName']),
      artifactType: _str(wire['artifactType']),
      actual: _num(wire['actual']),
      limit: _num(wire['limit']),
      availability: _str(wire['availability']),
    );
  }

  static String? _str(Object? v) => v is String && v.isNotEmpty ? v : null;
  static int? _int(Object? v) => v is num ? v.toInt() : null;
  static num? _num(Object? v) => v is num ? v : null;
}

/// The issues of one severity that belong together: the conversation-level
/// ones ([turnOrdinal] null), or the ones the hub tied to a single turn.
///
/// Grouping is here rather than in the widget because "which turn has the
/// problem" is the question a blocked share actually raises.
class ShareIssueGroup {
  const ShareIssueGroup({this.turnOrdinal, required this.issues});

  final int? turnOrdinal;
  final List<ShareIssue> issues;
}

/// The issues of one severity from a preflight result, grouped: the
/// conversation-level list first, then each turn's own list in the order the
/// hub sent it, capped at [shareIssueCap] across all groups.
List<ShareIssueGroup> shareIssueGroups(
    Map<String, dynamic>? preflight, ShareIssueSeverity severity) {
  if (preflight == null) return const [];
  final key = switch (severity) {
    ShareIssueSeverity.blocking => 'blockingIssues',
    ShareIssueSeverity.warning => 'skippableWarnings',
    ShareIssueSeverity.deferred => 'deferredIssues',
  };
  var taken = 0;
  List<ShareIssue> read(Object? list) {
    final out = <ShareIssue>[];
    if (list is! List) return out;
    for (final w in list) {
      if (taken >= shareIssueCap) break;
      final issue = ShareIssue.fromWire(severity, w);
      if (issue == null) continue;
      out.add(issue);
      taken++;
    }
    return out;
  }

  final groups = <ShareIssueGroup>[];
  final top = read(preflight[key]);
  if (top.isNotEmpty) groups.add(ShareIssueGroup(issues: top));
  final turns = preflight['turnResults'];
  if (turns is List) {
    for (final t in turns) {
      if (t is! Map) continue;
      final issues = read(t[key]);
      if (issues.isEmpty) continue;
      groups.add(ShareIssueGroup(
        turnOrdinal: issues.first.turnOrdinal,
        issues: issues,
      ));
    }
  }
  return groups;
}

/// The same issues flat, in display order.
List<ShareIssue> shareIssuesOf(
        Map<String, dynamic>? preflight, ShareIssueSeverity severity) =>
    [for (final g in shareIssueGroups(preflight, severity)) ...g.issues];

/// One issue as a line the user can act on: the file it is about, and the
/// budget when the hub sent one. The sentence per issue code is not written
/// yet on purpose: the hub's issue code enum has not been read here, and a
/// guessed code would put a confident wrong sentence in front of the user.
/// When the enum lands, the per-code sentences slot in at the switch marked
/// below and nothing else here changes. An issue that carries neither a name
/// nor a budget renders nothing, so the group carries it alone rather than an
/// empty row.
String shareIssueText(ReevL10n l, ShareIssue issue) {
  // switch (issue.code) { ... per-code sentences, when the enum is known ... }
  final name = issue.artifactDisplayName ?? issue.artifactType;
  final budget = issue.actual != null && issue.limit != null
      ? '${issue.actual}/${issue.limit}'
      : null;
  return [if (name != null) name, if (budget != null) budget].join(' · ');
}

/// The heading over a severity section: what this group of issues means, and
/// the only sentence the sheet can stand behind without the issue codes.
String shareIssueHeading(ReevL10n l, ShareIssueSeverity severity) =>
    switch (severity) {
      ShareIssueSeverity.blocking => l.conversationSharePartialPreflightBlocked,
      ShareIssueSeverity.warning => l.conversationSharePreflightReviewSkipped,
      ShareIssueSeverity.deferred => l.conversationSharePreflightReviewDeferred,
    };
