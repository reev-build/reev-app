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
        'code': 'artifact_size_limit',
        'scope': 'artifact',
        'actual': 700,
        'limit': 500,
        'artifactDisplayName': 'report.pdf',
        'artifactType': 'pdf',
        'allowedFormats': ['md', 'txt'],
        'turnOrdinal': 3,
        'availability': 'summary',
      },
    ]);
    final i = shareIssuesOf(p, ShareIssueSeverity.blocking).single;
    expect(i.actual, 700);
    expect(i.limit, 500);
    expect(i.artifactDisplayName, 'report.pdf');
    expect(i.turnOrdinal, 3);
    expect(i.allowedFormats, 'md, txt');
    expect(i.availability, 'summary');
  });

  test('every code the service can list gets its own sentence', () async {
    final l = await load('en');
    // The blocking set, the skippable set and the deferred one, with the
    // fields each sentence needs.
    final cases = <String, Map<String, dynamic>>{
      'invalid_selection': {'code': 'invalid_selection', 'scope': 'conversation'},
      'no_shareable_content': {
        'code': 'no_shareable_content',
        'scope': 'conversation'
      },
      'rows_limit': {'code': 'rows_limit', 'scope': 'conversation', 'actual': 900, 'limit': 500},
      'input_attachment': {'code': 'input_attachment', 'scope': 'turn', 'turnOrdinal': 2},
      // The wire sends byte counts (FailureIssue.actual/limit are f64), so the
      // fixture sends bytes; a formatted string here would drop the field and
      // leave the sentence unbuildable.
      'artifact_protocol_not_ready': {
        'code': 'artifact_protocol_not_ready',
        'scope': 'artifact',
        'turnOrdinal': 7,
      },
      'artifact_size_limit': {
        'code': 'artifact_size_limit',
        'scope': 'artifact',
        'actual': 83886080,
        'limit': 67108864,
        'artifactDisplayName': 'report.pdf',
      },
      'artifact_count_limit': {
        'code': 'artifact_count_limit',
        'scope': 'conversation',
        'actual': 12,
        'limit': 10
      },
      'artifact_manifest': {'code': 'artifact_manifest', 'scope': 'conversation'},
      'artifact_total_size_limit': {
        'code': 'artifact_total_size_limit',
        'scope': 'conversation',
        'actual': 209715200,
        'limit': 134217728
      },
      'artifact_type_not_allowed': {
        'code': 'artifact_type_not_allowed',
        'scope': 'artifact',
        'turnOrdinal': 4,
        'artifactDisplayName': 'sheet.xlsx',
        'artifactType': 'xlsx',
        'allowedFormats': ['md', 'pdf'],
      },
      'artifact_changed': {
        'code': 'artifact_changed',
        'scope': 'artifact',
        'turnOrdinal': 4,
        'artifactDisplayName': 'sheet.xlsx',
      },
      'input_attachment_unavailable': {
        'code': 'input_attachment_unavailable',
        'scope': 'turn',
        'turnOrdinal': 5,
        'artifactDisplayName': 'notes.txt',
      },
      'content_unavailable': {'code': 'content_unavailable', 'scope': 'turn'},
      'artifact_read_failed': {
        'code': 'artifact_read_failed',
        'scope': 'artifact',
        'turnOrdinal': 6,
        'artifactDisplayName': 'chart.png',
      },
    };
    for (final entry in cases.entries) {
      final issue = ShareIssue.fromWire(ShareIssueSeverity.blocking, entry.value)!;
      final sentence = shareIssueSentence(l, issue);
      expect(sentence, isNotNull, reason: entry.key);
      expect(sentence!.trim(), isNotEmpty, reason: entry.key);
      // The sentence is the app's, so the wire code never reaches the user.
      expect(sentence, isNot(contains(entry.key)), reason: entry.key);
      expect(shareIssueText(l, issue), sentence, reason: entry.key);
    }
  });

  test('a sentence names the turn and the file it is about', () async {
    final l = await load('en');
    final issue = ShareIssue.fromWire(ShareIssueSeverity.blocking, {
      'code': 'artifact_read_failed',
      'scope': 'artifact',
      'turnOrdinal': 6,
      'artifactDisplayName': 'chart.png',
    })!;
    expect(shareIssueText(l, issue), contains('Turn 6'));
    expect(shareIssueText(l, issue), contains('chart.png'));
  });

  test('a protocol-not-ready row reads as a sentence from the turn alone',
      () async {
    final l = await load('en');
    // Both wire shapes of this code send the turn and no file name, so the
    // sentence must not depend on one.
    final issue = ShareIssue.fromWire(ShareIssueSeverity.blocking, {
      'code': 'artifact_protocol_not_ready',
      'scope': 'artifact',
      'turnOrdinal': 7,
    })!;
    final text = shareIssueText(l, issue);
    expect(text, contains('Turn 7'));
    expect(text, isNot(contains('artifact_protocol_not_ready')));

    // Without a turn there is nothing to anchor it to, so it degrades to the
    // facts and the bracketed code rather than reading as a half-built line.
    final noTurn = ShareIssue.fromWire(ShareIssueSeverity.blocking, {
      'code': 'artifact_protocol_not_ready',
      'scope': 'artifact',
      'artifactDisplayName': 'report.pdf',
    })!;
    expect(shareIssueSentence(l, noTurn), isNull);
    final facts = shareIssueText(l, noTurn);
    expect(facts, contains('report.pdf'));
    expect(facts, contains('[artifact_protocol_not_ready]'));
  });

  test('a size limit reads in units, and a count reads as a whole number',
      () async {
    final l = await load('en');
    // The wire sends bytes, so the sentence must not print the byte count.
    final size = ShareIssue.fromWire(ShareIssueSeverity.blocking, {
      'code': 'artifact_size_limit',
      'scope': 'artifact',
      'actual': 83886080,
      'limit': 67108864,
      'artifactDisplayName': 'report.pdf',
    })!;
    final sizeText = shareIssueText(l, size);
    // Both halves carry a unit: the size and the limit it is over.
    expect(sizeText, contains('80 MB'));
    expect(sizeText, contains('64 MB'));
    expect(sizeText, isNot(contains('83886080')));
    expect(sizeText, isNot(contains('67108864')));

    // A count that arrives as 12.0 must not read as "12.0 rows".
    final rows = ShareIssue.fromWire(ShareIssueSeverity.blocking, {
      'code': 'rows_limit',
      'scope': 'conversation',
      'actual': 12.0,
      'limit': 10,
    })!;
    final rowsText = shareIssueText(l, rows);
    expect(rowsText, contains('12 rows'));
    expect(rowsText, isNot(contains('12.0')));
  });

  test('a code with no sentence degrades to facts and a bracketed code',
      () async {
    final l = await load('en');
    // A code the app has no message for yet (the hub can add one before the app
    // knows it) must still say something the user can act on.
    final unknown = ShareIssue.fromWire(ShareIssueSeverity.blocking, {
      'code': 'some_future_code',
      'scope': 'artifact',
      'artifactDisplayName': 'report.pdf',
      'actual': 700,
      'limit': 500,
    })!;
    expect(shareIssueSentence(l, unknown), isNull);
    final text = shareIssueText(l, unknown);
    expect(text, contains('report.pdf'));
    expect(text, contains('700/500'));
    expect(text, contains('[some_future_code]'));

    // An issue deferred only because its availability is unknown has no
    // sentence either.
    final deferred = ShareIssue.fromWire(ShareIssueSeverity.deferred, {
      'code': 'content_unavailable',
      'scope': 'turn',
      'availability': 'unknown',
    })!;
    expect(shareIssueText(l, deferred), isNotEmpty);
  });

  test('a sentence missing a field it needs falls back to the facts', () async {
    final l = await load('en');
    // artifact_read_failed needs the turn and the file name; with neither, the
    // line must not read as a half-built sentence.
    final issue = ShareIssue.fromWire(ShareIssueSeverity.deferred, {
      'code': 'artifact_read_failed',
      'scope': 'artifact',
    })!;
    expect(shareIssueSentence(l, issue), isNull);
    expect(shareIssueText(l, issue), '[artifact_read_failed]');
  });

  test('the two error codes are never rendered as list rows', () {
    final p = preflight(blocking: [
      {'code': 'payload_size_limit', 'scope': 'conversation'},
      {'code': 'upload_incomplete', 'scope': 'artifact'},
      {'code': 'artifact_manifest', 'scope': 'conversation'},
    ]);
    expect(shareIssuesOf(p, ShareIssueSeverity.blocking).map((i) => i.code),
        ['artifact_manifest']);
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
