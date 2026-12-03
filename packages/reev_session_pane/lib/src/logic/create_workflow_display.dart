/// Parser and model for the `create_workflow` tool display payload carried
/// by CreateWorkflow / AmendWorkflow / FillWorkflowHole results (and by the
/// approval gate's `display`).
///
/// The shape is pinned by two sources that agree field for field:
/// zcode `packages/shared/src/zcode-protocol-v4/create-workflow-display.ts`
/// (zod schema) and the REEV share validator
/// `backend/crates/reev-services/src/conversation_share/tool_display.rs`
/// (`validate_create_workflow`). Parsing here is defensive: the producer is
/// bounded by those schemas, but a missing optional key or an over-long list
/// must degrade the card, never throw in the transcript.
library;

import 'workflow_graph.dart';

/// One payload diagnostic (`diagnostics[]`, capped 100 entries, messages
/// capped 2048 chars producer-side; mirrored here as hard caps).
class WorkflowDisplayDiagnostic {
  const WorkflowDisplayDiagnostic({
    required this.line,
    required this.column,
    this.code,
    required this.message,
  });

  final int line;
  final int column;

  /// Optional producer-side (Rust `WorkflowDiagnostic.code` is `Option`),
  /// required by the share validator; the card tolerates its absence.
  final int? code;
  final String message;
}

/// `display.fill`: which open hole a FillWorkflowHole row completed.
class WorkflowResultFill {
  const WorkflowResultFill({
    required this.siteId,
    required this.name,
    this.draftPath,
    this.line,
  });

  final String siteId;
  final String name;
  final String? draftPath;
  final int? line;
}

/// The parsed `create_workflow` display payload.
class CreateWorkflowDisplay {
  const CreateWorkflowDisplay({
    required this.ok,
    required this.errorCount,
    required this.diagnostics,
    required this.truncated,
    this.fill,
    this.graph,
  });

  final bool ok;

  /// Total findings before the diagnostics list was capped.
  final int errorCount;
  final List<WorkflowDisplayDiagnostic> diagnostics;

  /// `display.truncated`: diagnostics were omitted.
  final bool truncated;
  final WorkflowResultFill? fill;

  /// `display.causalityGraph`; absent in the reference "no site could be
  /// analysed" case (the empty union), which the card renders as an honest
  /// empty state.
  final WorkflowGraph? graph;
}

const int _maxDiagnostics = 100;
const int _maxDiagnosticMessageChars = 2048;
const int _maxSteps = 64;
const int _maxLanes = 32;
const int _maxParticipants = 64;
const int _maxHandoffs = 256;
const int _maxPhases = 32;
const int _maxPhaseEdges = 128;
const int _maxHoles = 32;
const int _maxIdList = 64;

Map<String, Object?>? _asMap(Object? v) =>
    v is Map ? v.map((k, val) => MapEntry('$k', val)) : null;

String? _asString(Object? v) => v is String && v.isNotEmpty ? v : null;

int? _asNonNegInt(Object? v) =>
    v is num && v >= 0 ? v.toInt() : null;

int? _asPositiveInt(Object? v) =>
    v is num && v >= 1 ? v.toInt() : null;

List<Object?> _asList(Object? v, int cap) =>
    v is List ? v.take(cap).toList() : const [];

NamePattern? _parseNamePattern(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final head = _asString(m['head']);
  final tail = _asString(m['tail']);
  if (head == null && tail == null) return null;
  return NamePattern(head: head, tail: tail);
}

List<String> _asIdList(Object? v, int cap) => [
      for (final e in _asList(v, cap))
        if (_asString(e) != null) _asString(e)!,
    ];

WorkflowStep? _parseStep(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  final lane = _asString(m['lane']);
  if (id == null || lane == null) return null;
  final kind = switch (m['kind']) {
    'ask' || 'world-read' || 'hole' => m['kind'] as String,
    _ => 'ask',
  };
  // The producer falls back to the step id for an empty label; mirror it.
  final label = _asString(m['label']) ?? id;
  return WorkflowStep(
    id: id,
    kind: kind,
    lane: lane,
    phase: _asString(m['phase']),
    source: _asString(m['source']),
    repeat: m['repeat'] == 'stack' || m['repeat'] == 'serial'
        ? m['repeat']
        : null,
    fill: _asString(m['fill']),
    label: label,
    labelPattern: _parseNamePattern(m['labelPattern']),
    line: _asPositiveInt(m['line']),
    column: _asPositiveInt(m['column']),
  );
}

WorkflowLane? _parseLane(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  if (id == null) return null;
  return WorkflowLane(
    id: id,
    name: _asString(m['name']),
    namePattern: _parseNamePattern(m['namePattern']),
    line: _asPositiveInt(m['line']),
    column: _asPositiveInt(m['column']),
  );
}

WorkflowParticipant? _parseParticipant(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  final phase = _asString(m['phase']);
  final lane = _asString(m['lane']);
  final steps = _asIdList(m['steps'], _maxSteps);
  if (id == null || phase == null || lane == null || steps.isEmpty) {
    return null;
  }
  ParticipantMember? member;
  final mm = _asMap(m['member']);
  if (mm != null) {
    final index = _asNonNegInt(mm['index']);
    final of = _asPositiveInt(mm['of']);
    if (index != null && of != null) {
      member = ParticipantMember(index: index, of: of);
    }
  }
  return WorkflowParticipant(
    id: id,
    phase: phase,
    lane: lane,
    steps: steps,
    many: m['many'] == true ? true : null,
    member: member,
  );
}

WorkflowHandoff? _parseHandoff(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final from = _asString(m['from']);
  final to = _asString(m['to']);
  if (from == null || to == null) return null;
  return WorkflowHandoff(from: from, to: to);
}

WorkflowPhase? _parsePhase(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  if (id == null) return null;
  final alongside = _asIdList(m['alongside'], _maxPhases);
  return WorkflowPhase(
    id: id,
    name: _asString(m['name']),
    alongside: alongside.isEmpty ? null : alongside,
    fill: _asString(m['fill']),
    line: _asPositiveInt(m['line']),
    column: _asPositiveInt(m['column']),
  );
}

WorkflowPhaseEdge? _parsePhaseEdge(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final from = _asString(m['from']);
  final to = _asString(m['to']);
  if (from == null || to == null) return null;
  return WorkflowPhaseEdge(from: from, to: to, back: m['back'] == true);
}

WorkflowPhaseStream? _parsePhaseStream(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final from = _asString(m['from']);
  final to = _asString(m['to']);
  if (from == null || to == null) return null;
  return WorkflowPhaseStream(from: from, to: to);
}

WorkflowDisplayHole? _parseHole(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final siteId = _asString(m['siteId']);
  if (siteId == null) return null;
  return WorkflowDisplayHole(
    siteId: siteId,
    name: _asString(m['name']),
    type: _asString(m['type']),
    phase: _asString(m['phase']),
    tail: m['tail'] == true,
  );
}

/// Parses `display.causalityGraph`; null when the value is absent or not a
/// record (the reference "no site could be analysed" case).
WorkflowGraph? parseCausalityGraph(Object? raw) {
  final m = _asMap(raw);
  if (m == null) return null;
  final phases = [
    for (final e in _asList(m['phases'], _maxPhases))
      if (_parsePhase(e) != null) _parsePhase(e)!,
  ];
  final holes = [
    for (final e in _asList(m['holes'], _maxHoles))
      if (_parseHole(e) != null) _parseHole(e)!,
  ];
  final exits = _asIdList(m['exits'], _maxPhases);
  final sink = _asIdList(m['sink'], _maxIdList);
  return WorkflowGraph(
    steps: [
      for (final e in _asList(m['steps'], _maxSteps))
        if (_parseStep(e) != null) _parseStep(e)!,
    ],
    lanes: [
      for (final e in _asList(m['lanes'], _maxLanes))
        if (_parseLane(e) != null) _parseLane(e)!,
    ],
    participants: [
      for (final e in _asList(m['participants'], _maxParticipants))
        if (_parseParticipant(e) != null) _parseParticipant(e)!,
    ],
    handoffs: [
      for (final e in _asList(m['handoffs'], _maxHandoffs))
        if (_parseHandoff(e) != null) _parseHandoff(e)!,
    ],
    // The phase vocabulary is all-or-nothing: no phases table means no
    // phase edges, streams or exits either.
    phases: m['phases'] is List ? phases : null,
    phaseEdges: m['phaseEdges'] is List
        ? [
            for (final e in _asList(m['phaseEdges'], _maxPhaseEdges))
              if (_parsePhaseEdge(e) != null) _parsePhaseEdge(e)!,
          ]
        : null,
    phaseStreams: m['phaseStreams'] is List
        ? [
            for (final e in _asList(m['phaseStreams'], _maxPhaseEdges))
              if (_parsePhaseStream(e) != null) _parsePhaseStream(e)!,
          ]
        : null,
    holes: m['holes'] is List ? holes : null,
    exits: m['exits'] is List ? exits : null,
    sink: m['sink'] is List ? sink : null,
    truncated: m['truncated'] == true,
  );
}

WorkflowDisplayDiagnostic? _parseDiagnostic(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final message = _asString(m['message']);
  if (message == null) return null;
  // Dart String.length is UTF-16 code units, the same count the JS-side
  // 2048-char cap applies.
  return WorkflowDisplayDiagnostic(
    line: _asNonNegInt(m['line']) ?? 0,
    column: _asNonNegInt(m['column']) ?? 0,
    code: _asNonNegInt(m['code']),
    message: message.length > _maxDiagnosticMessageChars
        ? message.substring(0, _maxDiagnosticMessageChars)
        : message,
  );
}

/// Parses a raw display payload. Returns null unless it is a record keyed
/// `kind: "create_workflow"`; unknown or malformed optional fields degrade
/// rather than fail, so an older or newer backend never blanks the card.
CreateWorkflowDisplay? parseCreateWorkflowDisplay(Object? raw) {
  final m = _asMap(raw);
  if (m == null || m['kind'] != 'create_workflow') return null;
  final diagnostics = [
    for (final e in _asList(m['diagnostics'], _maxDiagnostics))
      if (_parseDiagnostic(e) != null) _parseDiagnostic(e)!,
  ];
  WorkflowResultFill? fill;
  final fm = _asMap(m['fill']);
  if (fm != null) {
    final siteId = _asString(fm['siteId']);
    final name = _asString(fm['name']);
    if (siteId != null && name != null) {
      fill = WorkflowResultFill(
        siteId: siteId,
        name: name,
        draftPath: _asString(fm['draftPath']),
        line: _asPositiveInt(fm['line']),
      );
    }
  }
  return CreateWorkflowDisplay(
    ok: m['ok'] == true,
    // Fallback when the payload omits errorCount: count only real errors.
    // Code 9099 entries are notices, not errors; counting them would turn a
    // notice-only payload into a red error card (the Rust side always sends
    // errorCount, so this keeps the two paths in agreement).
    errorCount: _asNonNegInt(m['errorCount']) ??
        diagnostics.where((d) => d.code != 9099).length,
    diagnostics: diagnostics,
    truncated: m['truncated'] == true,
    fill: fill,
    graph: parseCausalityGraph(m['causalityGraph']),
  );
}
/// Parser and model for the `create_workflow` tool display payload carried
/// by CreateWorkflow / AmendWorkflow / FillWorkflowHole results (and by the
/// approval gate's `display`).
///
/// The shape is pinned by two sources that agree field for field:
/// zcode `packages/shared/src/zcode-protocol-v4/create-workflow-display.ts`
/// (zod schema) and the REEV share validator
/// `backend/crates/reev-services/src/conversation_share/tool_display.rs`
/// (`validate_create_workflow`). Parsing here is defensive: the producer is
/// bounded by those schemas, but a missing optional key or an over-long list
/// must degrade the card, never throw in the transcript.
library;

import 'workflow_graph.dart';

/// One payload diagnostic (`diagnostics[]`, capped 100 entries, messages
/// capped 2048 chars producer-side; mirrored here as hard caps).
class WorkflowDisplayDiagnostic {
  const WorkflowDisplayDiagnostic({
    required this.line,
    required this.column,
    this.code,
    required this.message,
  });

  final int line;
  final int column;

  /// Optional producer-side (Rust `WorkflowDiagnostic.code` is `Option`),
  /// required by the share validator; the card tolerates its absence.
  final int? code;
  final String message;
}

/// `display.fill`: which open hole a FillWorkflowHole row completed.
class WorkflowResultFill {
  const WorkflowResultFill({
    required this.siteId,
    required this.name,
    this.draftPath,
    this.line,
  });

  final String siteId;
  final String name;
  final String? draftPath;
  final int? line;
}

/// The parsed `create_workflow` display payload.
class CreateWorkflowDisplay {
  const CreateWorkflowDisplay({
    required this.ok,
    required this.errorCount,
    required this.diagnostics,
    required this.truncated,
    this.fill,
    this.graph,
  });

  final bool ok;

  /// Total findings before the diagnostics list was capped.
  final int errorCount;
  final List<WorkflowDisplayDiagnostic> diagnostics;

  /// `display.truncated`: diagnostics were omitted.
  final bool truncated;
  final WorkflowResultFill? fill;

  /// `display.causalityGraph`; absent in the reference "no site could be
  /// analysed" case (the empty union), which the card renders as an honest
  /// empty state.
  final WorkflowGraph? graph;
}

const int _maxDiagnostics = 100;
const int _maxDiagnosticMessageChars = 2048;
const int _maxSteps = 64;
const int _maxLanes = 32;
const int _maxParticipants = 64;
const int _maxHandoffs = 256;
const int _maxPhases = 32;
const int _maxPhaseEdges = 128;
const int _maxHoles = 32;
const int _maxIdList = 64;

Map<String, Object?>? _asMap(Object? v) =>
    v is Map ? v.map((k, val) => MapEntry('$k', val)) : null;

String? _asString(Object? v) => v is String && v.isNotEmpty ? v : null;

int? _asNonNegInt(Object? v) =>
    v is num && v >= 0 ? v.toInt() : null;

int? _asPositiveInt(Object? v) =>
    v is num && v >= 1 ? v.toInt() : null;

List<Object?> _asList(Object? v, int cap) =>
    v is List ? v.take(cap).toList() : const [];

NamePattern? _parseNamePattern(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final head = _asString(m['head']);
  final tail = _asString(m['tail']);
  if (head == null && tail == null) return null;
  return NamePattern(head: head, tail: tail);
}

List<String> _asIdList(Object? v, int cap) => [
      for (final e in _asList(v, cap))
        if (_asString(e) != null) _asString(e)!,
    ];

WorkflowStep? _parseStep(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  final lane = _asString(m['lane']);
  if (id == null || lane == null) return null;
  final kind = switch (m['kind']) {
    'ask' || 'world-read' || 'hole' => m['kind'] as String,
    _ => 'ask',
  };
  // The producer falls back to the step id for an empty label; mirror it.
  final label = _asString(m['label']) ?? id;
  return WorkflowStep(
    id: id,
    kind: kind,
    lane: lane,
    phase: _asString(m['phase']),
    source: _asString(m['source']),
    repeat: m['repeat'] == 'stack' || m['repeat'] == 'serial'
        ? m['repeat']
        : null,
    fill: _asString(m['fill']),
    label: label,
    labelPattern: _parseNamePattern(m['labelPattern']),
    line: _asPositiveInt(m['line']),
    column: _asPositiveInt(m['column']),
  );
}

WorkflowLane? _parseLane(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  if (id == null) return null;
  return WorkflowLane(
    id: id,
    name: _asString(m['name']),
    namePattern: _parseNamePattern(m['namePattern']),
    line: _asPositiveInt(m['line']),
    column: _asPositiveInt(m['column']),
  );
}

WorkflowParticipant? _parseParticipant(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  final phase = _asString(m['phase']);
  final lane = _asString(m['lane']);
  final steps = _asIdList(m['steps'], _maxSteps);
  if (id == null || phase == null || lane == null || steps.isEmpty) {
    return null;
  }
  ParticipantMember? member;
  final mm = _asMap(m['member']);
  if (mm != null) {
    final index = _asNonNegInt(mm['index']);
    final of = _asPositiveInt(mm['of']);
    if (index != null && of != null) {
      member = ParticipantMember(index: index, of: of);
    }
  }
  return WorkflowParticipant(
    id: id,
    phase: phase,
    lane: lane,
    steps: steps,
    many: m['many'] == true ? true : null,
    member: member,
  );
}

WorkflowHandoff? _parseHandoff(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final from = _asString(m['from']);
  final to = _asString(m['to']);
  if (from == null || to == null) return null;
  return WorkflowHandoff(from: from, to: to);
}

WorkflowPhase? _parsePhase(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final id = _asString(m['id']);
  if (id == null) return null;
  final alongside = _asIdList(m['alongside'], _maxPhases);
  return WorkflowPhase(
    id: id,
    name: _asString(m['name']),
    alongside: alongside.isEmpty ? null : alongside,
    fill: _asString(m['fill']),
    line: _asPositiveInt(m['line']),
    column: _asPositiveInt(m['column']),
  );
}

WorkflowPhaseEdge? _parsePhaseEdge(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final from = _asString(m['from']);
  final to = _asString(m['to']);
  if (from == null || to == null) return null;
  return WorkflowPhaseEdge(from: from, to: to, back: m['back'] == true);
}

WorkflowPhaseStream? _parsePhaseStream(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final from = _asString(m['from']);
  final to = _asString(m['to']);
  if (from == null || to == null) return null;
  return WorkflowPhaseStream(from: from, to: to);
}

WorkflowDisplayHole? _parseHole(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final siteId = _asString(m['siteId']);
  if (siteId == null) return null;
  return WorkflowDisplayHole(
    siteId: siteId,
    name: _asString(m['name']),
    type: _asString(m['type']),
    phase: _asString(m['phase']),
    tail: m['tail'] == true,
  );
}

/// Parses `display.causalityGraph`; null when the value is absent or not a
/// record (the reference "no site could be analysed" case).
WorkflowGraph? parseCausalityGraph(Object? raw) {
  final m = _asMap(raw);
  if (m == null) return null;
  final phases = [
    for (final e in _asList(m['phases'], _maxPhases))
      if (_parsePhase(e) != null) _parsePhase(e)!,
  ];
  final holes = [
    for (final e in _asList(m['holes'], _maxHoles))
      if (_parseHole(e) != null) _parseHole(e)!,
  ];
  final exits = _asIdList(m['exits'], _maxPhases);
  final sink = _asIdList(m['sink'], _maxIdList);
  return WorkflowGraph(
    steps: [
      for (final e in _asList(m['steps'], _maxSteps))
        if (_parseStep(e) != null) _parseStep(e)!,
    ],
    lanes: [
      for (final e in _asList(m['lanes'], _maxLanes))
        if (_parseLane(e) != null) _parseLane(e)!,
    ],
    participants: [
      for (final e in _asList(m['participants'], _maxParticipants))
        if (_parseParticipant(e) != null) _parseParticipant(e)!,
    ],
    handoffs: [
      for (final e in _asList(m['handoffs'], _maxHandoffs))
        if (_parseHandoff(e) != null) _parseHandoff(e)!,
    ],
    // The phase vocabulary is all-or-nothing: no phases table means no
    // phase edges, streams or exits either.
    phases: m['phases'] is List ? phases : null,
    phaseEdges: m['phaseEdges'] is List
        ? [
            for (final e in _asList(m['phaseEdges'], _maxPhaseEdges))
              if (_parsePhaseEdge(e) != null) _parsePhaseEdge(e)!,
          ]
        : null,
    phaseStreams: m['phaseStreams'] is List
        ? [
            for (final e in _asList(m['phaseStreams'], _maxPhaseEdges))
              if (_parsePhaseStream(e) != null) _parsePhaseStream(e)!,
          ]
        : null,
    holes: m['holes'] is List ? holes : null,
    exits: m['exits'] is List ? exits : null,
    sink: m['sink'] is List ? sink : null,
    truncated: m['truncated'] == true,
  );
}

WorkflowDisplayDiagnostic? _parseDiagnostic(Object? v) {
  final m = _asMap(v);
  if (m == null) return null;
  final message = _asString(m['message']);
  if (message == null) return null;
  // Dart String.length is UTF-16 code units, the same count the JS-side
  // 2048-char cap applies.
  return WorkflowDisplayDiagnostic(
    line: _asNonNegInt(m['line']) ?? 0,
    column: _asNonNegInt(m['column']) ?? 0,
    code: _asNonNegInt(m['code']),
    message: message.length > _maxDiagnosticMessageChars
        ? message.substring(0, _maxDiagnosticMessageChars)
        : message,
  );
}

/// Parses a raw display payload. Returns null unless it is a record keyed
/// `kind: "create_workflow"`; unknown or malformed optional fields degrade
/// rather than fail, so an older or newer backend never blanks the card.
CreateWorkflowDisplay? parseCreateWorkflowDisplay(Object? raw) {
  final m = _asMap(raw);
  if (m == null || m['kind'] != 'create_workflow') return null;
  final diagnostics = [
    for (final e in _asList(m['diagnostics'], _maxDiagnostics))
      if (_parseDiagnostic(e) != null) _parseDiagnostic(e)!,
  ];
  WorkflowResultFill? fill;
  final fm = _asMap(m['fill']);
  if (fm != null) {
    final siteId = _asString(fm['siteId']);
    final name = _asString(fm['name']);
    if (siteId != null && name != null) {
      fill = WorkflowResultFill(
        siteId: siteId,
        name: name,
        draftPath: _asString(fm['draftPath']),
        line: _asPositiveInt(fm['line']),
      );
    }
  }
  return CreateWorkflowDisplay(
    ok: m['ok'] == true,
    errorCount: _asNonNegInt(m['errorCount']) ?? diagnostics.length,
    diagnostics: diagnostics,
    truncated: m['truncated'] == true,
    fill: fill,
    graph: parseCausalityGraph(m['causalityGraph']),
  );
}
