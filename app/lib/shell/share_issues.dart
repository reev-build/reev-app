import 'package:reev_l10n/reev_l10n.dart';

import 'cache_prune.dart' show formatCacheBytes;

/// How the hub classified a preflight issue. A blocking issue stops the
/// publish, a warning is content that will be skipped, and a deferred issue is
/// something the hub re-checks when publishing.
enum ShareIssueSeverity { blocking, warning, deferred }

/// The hub caps an issue list at this many entries; the sheet shows the same
/// number so it never claims to list what it dropped.
const shareIssueCap = 5;

/// Codes that never appear in an issue list: on the service they become a
/// ShareError and reach the sheet as a publish failure, so there is no row for
/// them to be. If one ever shows up in a list it is dropped rather than
/// rendered in the wrong place.
const _notListRows = {'payload_size_limit', 'upload_incomplete'};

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
    this.allowedFormats,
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

  /// FailureIssue.allowedFormats, joined for the sentences that name them.
  final String? allowedFormats;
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
      allowedFormats: _formats(wire['allowedFormats']),
      availability: _str(wire['availability']),
    );
  }

  static String? _str(Object? v) => v is String && v.isNotEmpty ? v : null;
  static int? _int(Object? v) => v is num ? v.toInt() : null;
  static num? _num(Object? v) => v is num ? v : null;

  static String? _formats(Object? v) {
    if (v is! List) return _str(v);
    final items = [for (final e in v) if (e is String && e.isNotEmpty) e];
    return items.isEmpty ? null : items.join(', ');
  }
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
      if (issue == null || _notListRows.contains(issue.code)) continue;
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

/// The sentence for an issue code, or null when the app has no message for
/// that code or the hub left out a field the sentence needs.
///
/// The code set is the service's, pinned by the backend lane: blocking
/// (invalid_selection, no_shareable_content, rows_limit, input_attachment,
/// artifact_size_limit, artifact_protocol_not_ready, artifact_count_limit,
/// artifact_manifest, artifact_total_size_limit), skippable
/// (artifact_type_not_allowed, artifact_changed, input_attachment_unavailable,
/// content_unavailable) and deferred (artifact_read_failed, and an issue whose
/// availability is "unknown"). payload_size_limit and upload_incomplete are
/// errors on the service and never list rows; unknown is test-only.
String? shareIssueSentence(ReevL10n l, ShareIssue i) {
  final turn = i.turnOrdinal?.toString();
  final name = i.artifactDisplayName;
  switch (i.code) {
    // blocking
    case 'invalid_selection':
      return l.conversationShareIssueInvalidSelection;
    case 'no_shareable_content':
      return l.conversationShareIssueNoShareableContent;
    case 'rows_limit':
      if (i.actual == null || i.limit == null) return null;
      return l.conversationShareIssueRowsLimit(_countText(i.actual!), i.limit!);
    case 'input_attachment':
      return turn == null ? null : l.conversationShareIssueInputAttachment(turn);
    case 'artifact_size_limit':
      if (i.actual == null || name == null || i.limit == null) return null;
      return l.conversationShareIssueArtifactSizeLimit(
          _bytesText(i.actual!), name, _bytesText(i.limit!));
    case 'artifact_protocol_not_ready':
      // The hub raises this two ways: a row that references an artifact through
      // a scheme this share pipeline cannot resolve, and an attachment the
      // bridge refused to open. Neither carries a file name, so the turn is all
      // the sentence may rely on.
      if (turn == null) return null;
      return l.conversationShareIssueArtifactProtocolNotReady(turn);
    case 'artifact_count_limit':
      if (i.actual == null || i.limit == null) return null;
      return l.conversationShareIssueArtifactCountLimit(
          _countText(i.actual!), i.limit!);
    case 'artifact_manifest':
      return l.conversationShareIssueArtifactManifest;
    case 'artifact_total_size_limit':
      if (i.actual == null || i.limit == null) return null;
      return l.conversationShareIssueArtifactTotalSizeLimit(
          _bytesText(i.actual!), _bytesText(i.limit!));
    // skippable
    case 'artifact_type_not_allowed':
      if (turn == null || name == null || i.artifactType == null) return null;
      final formats = i.allowedFormats;
      if (formats == null) return null;
      return l.conversationShareWarningArtifactTypeSkipped(
          formats, name, i.artifactType!, turn);
    case 'artifact_changed':
      if (turn == null || name == null) return null;
      return l.conversationShareWarningArtifactChangedSkipped(name, turn);
    case 'input_attachment_unavailable':
      if (turn == null || name == null) return null;
      return l.conversationShareWarningInputAttachmentUnavailable(name, turn);
    case 'content_unavailable':
      return l.conversationShareIssueContentUnavailable;
    // deferred
    case 'artifact_read_failed':
      if (turn == null || name == null) return null;
      return l.conversationShareIssueArtifactReadFailed(name, turn);
  }
  // No message for this code (an issue deferred only because its availability
  // is "unknown" is the one known hole), or a field the sentence needs was
  // missing: the caller keeps the code as a diagnostic.
  return null;
}

/// A byte count as a sentence reads it: a unit, not a raw integer. The wire
/// sends bytes (FailureIssue.actual is f64), and "83886080" in a sentence about
/// an 80 MB file is a number no human reads.
String _bytesText(num v) => formatCacheBytes(v.round());

/// A row or artifact count: whole numbers read as whole numbers, so a count
/// that arrives as 12.0 on the wire does not reach the sentence as "12.0".
String _countText(num v) =>
    v == v.roundToDouble() ? v.round().toString() : v.toString();

/// One issue as a line the user can act on. A code with a sentence reads as
/// that sentence; a code without one degrades to the facts the hub did send
/// plus the code in brackets, never to silence and never to invented English.
/// The section's generic line is the message above it either way.
String shareIssueText(ReevL10n l, ShareIssue issue) {
  final sentence = shareIssueSentence(l, issue);
  if (sentence != null) return sentence;
  final facts = [
    if (issue.artifactDisplayName != null) issue.artifactDisplayName!,
    if (issue.artifactType != null) issue.artifactType!,
    if (issue.actual != null && issue.limit != null)
      '${issue.actual}/${issue.limit}',
  ];
  return [...facts, '[${issue.code}]'].join(' · ');
}

/// The heading over a severity section: what this group of issues means, and
/// the message that stands behind an issue whose own code has no sentence.
String shareIssueHeading(ReevL10n l, ShareIssueSeverity severity) =>
    switch (severity) {
      ShareIssueSeverity.blocking => l.conversationSharePartialPreflightBlocked,
      ShareIssueSeverity.warning => l.conversationSharePreflightReviewSkipped,
      ShareIssueSeverity.deferred => l.conversationSharePreflightReviewDeferred,
    };
