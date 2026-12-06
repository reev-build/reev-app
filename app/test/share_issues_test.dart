import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/share_issues.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// The preflight issue list is the only place the hub says which content it
/// will refuse and which it will skip, so the sheet has to read it from the
/// real result shape: conversation-level lists plus each turn's own list, the
/// hub's FailureIssue fields, and the hub's cap of five.
void main() {
  Future<ReevL10n> load(String code) => ReevL10n.delegate.load(Locale(code));

  Map<String, dynamic> issue(String code, {String scope = 'conversation'}) =>
      {'code': code, 'scope': scope};

  Map<String, dynamic> preflight({
    List<Map<String, dynamic>> blocking = const [],
    List<Map<String, dynamic>> warnings = const [],
    List<Map<String, dynamic>> deferred = const [],
    List<Map<String, dynamic>> turnBlocking = const [],
    List<Map<String, dynamic>> turnWarnings = const [],
  }) =>
      {
        'revision': 1,
        'logEpoch': 1,
        'capabilitiesFingerprint': 'fp',
        'blockingIssues': blocking,
        'skippableWarnings': warnings,
        'deferredIssues': deferred,
        'supportedArtifactTypes': ['markdown'],
        'turnResults': [
          {
            'productTurnId': 'pt-1',
            'turnFingerprint': 'tf-1',
            'rowBudget': {'count': 3, 'limit': 100},
            'blockingIssues': turnBlocking,
            'skippableWarnings': turnWarnings,
            'deferredIssues': const [],
          },
        ],
      };

  test('each severity reads its own list, conversation first then turns', () {
    final p = preflight(
      blocking: [issue('b1')],
      warnings: [issue('w1', scope: 'artifact')],
      deferred: [issue('d1')],
      turnBlocking: [issue('b2', scope: 'turn')],
      turnWarnings: [issue('w2', scope: 'artifact')],
    );

    expect(shareIssuesOf(p, ShareIssueSeverity.blocking).map((i) => i.code),
        ['b1', 'b2']);
    expect(shareIssuesOf(p, ShareIssueSeverity.warning).map((i) => i.code),
        ['w1', 'w2']);
    expect(shareIssuesOf(p, ShareIssueSeverity.deferred).map((i) => i.code),
        ['d1']);
  });

  test('issues stay grouped by turn, conversation-level group first', () {
    final p = preflight(
      blocking: [issue('b1')],
      turnBlocking: [
        {'code': 'b2', 'scope': 'turn', 'turnOrdinal': 3},
        {'code': 'b3', 'scope': 'turn', 'turnOrdinal': 3},
      ],
    );
    final groups = shareIssueGroups(p, ShareIssueSeverity.blocking);
    expect(groups, hasLength(2));
    expect(groups[0].turnOrdinal, isNull);
    expect(groups[0].issues.map((i) => i.code), ['b1']);
    expect(groups[1].turnOrdinal, 3);
    expect(groups[1].issues.map((i) => i.code), ['b2', 'b3']);
    // The flat list keeps the same order the sheet draws.
    expect(shareIssuesOf(p, ShareIssueSeverity.blocking).map((i) => i.code),
        ['b1', 'b2', 'b3']);
  });

  test('the hub caps at five and so does the sheet, across both scopes', () {
    final p = preflight(
      blocking: List.generate(4, (i) => issue('b$i')),
      turnBlocking: List.generate(4, (i) => issue('t$i')),
    );
    final blocking = shareIssuesOf(p, ShareIssueSeverity.blocking);
    expect(blocking, hasLength(shareIssueCap));
    expect(blocking.map((i) => i.code), ['b0', 'b1', 'b2', 'b3', 't0']);
  });

  test('an issue without a code, or not a map at all, is dropped', () {
    final p = {
      'blockingIssues': [
        {'scope': 'turn'},
        {'code': ''},
        'not a map',
        {'code': 'kept', 'scope': 'turn'},
      ],
    };
    expect(shareIssuesOf(p, ShareIssueSeverity.blocking).map((i) => i.code),
        ['kept']);
  });

  test('a missing or malformed preflight yields no issues', () {
    expect(shareIssuesOf(null, ShareIssueSeverity.blocking), isEmpty);
    expect(shareIssuesOf(const {}, ShareIssueSeverity.warning), isEmpty);
    expect(
        shareIssuesOf(
            const {
              'blockingIssues': 'nope',
              'turnResults': 'nope',
            },
            ShareIssueSeverity.blocking),
        isEmpty);
  });

  test('the optional FailureIssue fields survive the read', () {
    final p = preflight(blocking: [
      {
        'code': 'payload_limit',
        'scope': 'conversation',
        'actual': 700,
        'limit': 500,
        'artifactDisplayName': 'report.pdf',
        'turnOrdinal': 3,
        'availability': 'summary',
      },
    ]);
    final i = shareIssuesOf(p, ShareIssueSeverity.blocking).single;
    expect(i.actual, 700);
    expect(i.limit, 500);
    expect(i.artifactDisplayName, 'report.pdf');
    expect(i.turnOrdinal, 3);
    expect(i.availability, 'summary');
  });

  test('a line names the file and the budget, never the wire code', () async {
    final l = await load('en');
    final p = preflight(blocking: [
      {
        'code': 'payload_limit',
        'scope': 'conversation',
        'artifactDisplayName': 'report.pdf',
        'actual': 700,
        'limit': 500,
      },
      {'code': 'invalid_selection', 'scope': 'conversation'},
    ]);
    final issues = shareIssuesOf(p, ShareIssueSeverity.blocking);
    expect(shareIssueText(l, issues[0]), 'report.pdf · 700/500');
    // Nothing to name and no budget: the section heading carries it, so the
    // row is empty rather than showing a code.
    expect(shareIssueText(l, issues[1]), isEmpty);
    for (final issue in issues) {
      expect(shareIssueText(l, issue), isNot(contains(issue.code)));
    }
  });

  test('each severity has its own heading', () async {
    final l = await load('en');
    final headings = {
      for (final s in ShareIssueSeverity.values) s: shareIssueHeading(l, s),
    };
    expect(headings[ShareIssueSeverity.blocking],
        'Some content cannot be shared. Fix the issues below first.');
    expect(headings[ShareIssueSeverity.warning], 'Files will be skipped · Details');
    expect(headings[ShareIssueSeverity.deferred],
        'Some files need checking · Details');
  });
}
