import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  const en = ToolContext(l10n: ToolStrings('en'));
  final reg = ToolRendererRegistry();

  // Rows are built from the wire's own JSON, so every assertion below runs
  // through ToolDisplay.decode. Hand-built ToolDisplay objects described a row
  // no parser had ever produced: the display kinds here are snake_case on the
  // wire, and the parser spelled two of them with hyphens, so a row built by
  // hand stayed green while a real one arrived with no display at all.
  String wireStatus(ToolRowStatus st) => switch (st) {
        ToolRowStatus.inputStreaming => 'inputStreaming',
        ToolRowStatus.pendingApproval => 'pendingApproval',
        ToolRowStatus.running => 'running',
        ToolRowStatus.success => 'success',
        ToolRowStatus.error => 'error',
        ToolRowStatus.cancelled => 'cancelled',
      };

  ToolCallRow row(ToolRowStatus st,
          {Map<String, Object?>? display, String? output}) =>
      ToolCallRow.fromJson({
        'toolCallId': 't1',
        'toolName': 'ListWorkflowRuns',
        'status': wireStatus(st),
        'input': {'limit': 20},
        if (display != null || output != null)
          'output': {
            if (output != null) 'text': output,
            if (display != null) 'display': display,
          },
      });

  Map<String, Object?> list(List<Map<String, Object?>> runs,
          {bool truncated = false}) =>
      {'kind': 'list_workflow_runs', 'runs': runs, 'truncated': truncated};

  Map<String, Object?> run(String id, String label, String status,
          {String? stop,
          bool mine = false,
          bool interrupted = false,
          int tokens = 1234}) =>
      {
        'runId': id,
        'label': label,
        'labelSource': 'name',
        'status': status,
        'stopReason': stop,
        'ownedByThisSession': mine,
        'possiblyInterrupted': interrupted,
        'createdAt': 1764880000000,
        'updatedAt': 1764883600000,
        'spentTokens': tokens,
      };

  test('empty list: the state a fresh install meets', () {
    final s = reg.build(
        row(ToolRowStatus.success, display: list([])), en);
    expect(s.primaryText, 'No workflow runs yet');
    expect(s.bodyKind, BodyKind.none);
    expect(s.canToggle, false);
  });

  test('count, run line and the this-session chip', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            display: list([run('run_7f3', 'nightly audit', 'completed', mine: true)])),
        en);
    expect(s.kindLabel, 'Workflow runs');
    expect(s.primaryText, '1 run');
    expect(s.bodyData.length, 1);
    final line = s.bodyData.first as List<String>;
    expect(line[0], 'success');
    expect(line[1], 'Completed');
    expect(line[3], 'nightly audit');
    expect(line[4], 'run_7f3');
    expect(line[5], 'this session');
    expect(line[7], endsWith('1,234'));
  });

  test('running label while in flight', () {
    final s = reg.build(row(ToolRowStatus.running, display: list([])), en);
    expect(s.kindLabel, 'Listing workflow runs');
  });

  test('stop reason and interrupted flag', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            display: list([
              run('run_1', 'a', 'stopped', stop: 'user', interrupted: true)
            ])),
        en);
    final line = s.bodyData.first as List<String>;
    expect(line[1], 'Stopped');
    expect(line[2], 'by you');
    expect(line[6], 'possibly interrupted');
  });

  test('truncated adds the note row last', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            display: list([run('run_1', 'a', 'completed')], truncated: true)),
        en);
    final note = s.bodyData.last as List<String>;
    expect(note, ['note', 'Showing the most recent runs only']);
  });

  test('no display payload falls back to the raw output block', () {
    final s = reg.build(
        row(ToolRowStatus.success, output: '{"runs":[]}'), en);
    expect(s.bodyKind, BodyKind.code);
    expect(s.bodyText, '{"runs":[]}');
  });

  test('arabic', () {
    final s = reg.build(row(ToolRowStatus.success, display: list([])),
        const ToolContext(l10n: ToolStrings('ar')));
    expect(s.primaryText, 'لا توجد تشغيلات بعد');
  });

  test('timestamp: HH:MM today, the date when the run is older', () {
    final now = DateTime(2026, 12, 6, 2, 0);
    final today = DateTime(2026, 12, 6, 23, 26).millisecondsSinceEpoch;
    final older = DateTime(2025, 12, 4, 23, 26).millisecondsSinceEpoch;
    expect(formatRunTime(today, now: now), '23:26');
    expect(formatRunTime(older, now: now), '2025-12-04 23:26');
  });

  test('a same-day run takes the localized clock, an older one keeps ISO', () {
    final now = DateTime(2025, 12, 5, 12);
    final today = DateTime(2025, 12, 5, 23, 26).millisecondsSinceEpoch;
    final older = DateTime(2025, 12, 4, 23, 26).millisecondsSinceEpoch;
    String twelve(DateTime d) => '12h ${d.hour}';
    // The bare time is what the user reads, so it localizes...
    expect(formatRunTime(today, now: now, formatTime: twelve), '12h 23');
    // ...and the date-bearing form does not: there the date is the point and
    // the shape stays ISO, so the formatter is not consulted at all.
    expect(formatRunTime(older, now: now, formatTime: twelve), '2025-12-04 23:26');
  });

  test('family is not unknown', () {
    expect(familyOf('ListWorkflowRuns'), ToolFamily.workflowRuns);
  });

  test('every run-family display kind survives the wire', () {
    // The five kinds the run family sends, each in the shape its validator
    // accepts. A hand-built display cannot show this: the question is not what
    // the card does with a display, it is whether the row ever gets one.
    const shapes = <String, Map<String, Object?>>{
      'list_workflow_runs': {
        'kind': 'list_workflow_runs',
        'runs': [],
        'truncated': false,
      },
      'get_workflow_run': {
        'kind': 'get_workflow_run',
        'runId': 'run_1',
        'status': 'completed',
        'usage': {},
        'actors': [],
        'logTail': [],
      },
      'saved_workflow_list': {
        'kind': 'saved_workflow_list',
        'workflows': [],
        'invalid': [],
        'truncated': false,
      },
      'list_models': {
        'kind': 'list_models',
        'current': 'gpt-x',
        'models': [],
        'truncated': false,
      },
      'resume_workflow_run': {
        'kind': 'resume_workflow_run',
        'runId': 'run_1',
      },
    };
    shapes.forEach((kind, display) {
      final decoded = ToolCallRow.fromJson({
        'toolCallId': 't2',
        'toolName': 'SomeWorkflowTool',
        'status': 'success',
        'input': const <String, Object?>{},
        'output': {'text': '', 'display': display},
      }).display;
      expect(decoded, isNotNull,
          reason: 'the engine validates $kind and the row arrived without a '
              'display, so the card falls back to the tool\'s prose');
      expect((decoded as OtherDisplay).raw['kind'], kind,
          reason: '$kind decoded but lost its payload');
    });
  });
}
