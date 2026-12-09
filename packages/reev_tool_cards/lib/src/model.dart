import 'dart:convert';

/// Six wire statuses of a V4 ToolCallRow.
enum ToolRowStatus {
  inputStreaming,
  pendingApproval,
  running,
  success,
  error,
  cancelled
}

ToolRowStatus _parseStatus(Object? s) {
  switch (s) {
    case 'inputStreaming':
      return ToolRowStatus.inputStreaming;
    case 'pendingApproval':
      return ToolRowStatus.pendingApproval;
    case 'running':
      return ToolRowStatus.running;
    case 'success':
      return ToolRowStatus.success;
    case 'error':
      return ToolRowStatus.error;
    case 'cancelled':
      return ToolRowStatus.cancelled;
  }
  return ToolRowStatus.pendingApproval;
}

/// UI status after the adapter map (pending/in_progress/completed/failed/stopped).
enum CardStatus { pending, running, done, failed, stopped }

CardStatus cardStatusOf(ToolRowStatus s) {
  switch (s) {
    case ToolRowStatus.inputStreaming:
    case ToolRowStatus.pendingApproval:
      return CardStatus.pending;
    case ToolRowStatus.running:
      return CardStatus.running;
    case ToolRowStatus.success:
      return CardStatus.done;
    case ToolRowStatus.error:
      return CardStatus.failed;
    case ToolRowStatus.cancelled:
      return CardStatus.stopped;
  }
}

/// A settled row's arguments, recovered from `inputText`.
///
/// Returns null for text that is not a complete JSON object, so a half-streamed
/// argument string still goes through [effectiveInput]'s partial parser and a
/// garbage string yields an empty map rather than an exception.
Map<String, Object?>? _inputFromText(String? text) {
  final t = (text ?? '').trim();
  if (t.isEmpty || !t.startsWith('{')) return null;
  try {
    final v = jsonDecode(t);
    return v is Map ? v.map((k, v) => MapEntry('$k', v)) : null;
  } catch (_) {
    return null;
  }
}

Map<String, Object?>? _asMap(Object? o) =>
    o is Map ? o.map((k, v) => MapEntry('$k', v)) : null;
String? _str(Object? o) => o is String ? o : null;
int? _int(Object? o) => o is num ? o.toInt() : null;

/// Sealed display union. Decode never throws (mirrors the TS `.catch(undefined)`).
sealed class ToolDisplay {
  const ToolDisplay();

  static ToolDisplay? decode(Object? raw) {
    try {
      final m = _asMap(raw);
      if (m == null) return null;
      switch (m['kind'] ?? m['type']) {
        case 'bash':
        case 'bash_output':
          return BashDisplay(
            stdout: _str(m['stdout']) ?? '',
            stderr: _str(m['stderr']) ?? '',
            exitCode: _int(m['exitCode']),
            timedOut: m['timedOut'] == true,
            cancelled: m['cancelled'] == true,
            truncated: m['truncated'] == true,
            backgroundTaskId: _str(m['backgroundTaskId']),
          );
        case 'file_diff':
          final hunks = <DiffHunk>[];
          final sp = m['structuredPatch'];
          if (sp is List) {
            for (final h in sp) {
              final hm = _asMap(h);
              if (hm == null) continue;
              final lines = hm['lines'];
              hunks.add(DiffHunk(
                oldStart: _int(hm['oldStart']) ?? 1,
                newStart: _int(hm['newStart']) ?? 1,
                lines: lines is List
                    ? lines.whereType<String>().toList()
                    : const [],
              ));
            }
          }
          return FileDiffDisplay(
            filePath: _str(m['filePath']) ?? '',
            additions: _int(m['additions']) ?? 0,
            deletions: _int(m['deletions']) ?? 0,
            hunks: hunks,
          );
        case 'task_output':
          return TaskOutputDisplay(
              retrievalStatus: _str(m['retrievalStatus']) ?? '',
              taskStatus: _str(m['taskStatus']) ?? '',
              output: _str(m['output']) ?? '',
              truncated: m['truncated'] == true);
        case 'task_stop':
          return TaskStopDisplay(
              taskId: _str(m['taskId']) ?? '',
              taskType: _str(m['taskType']) ?? '',
              command: _str(m['command']) ?? '',
              message: _str(m['message']) ?? '',
              truncated: m['truncated'] == true);
        case 'mcp_tool':
          return McpDisplay(
            serverName: _str(m['serverName']) ?? '',
            toolName: _str(m['toolName']) ?? '',
            description: _str(m['description']),
            unavailable: m['unavailable'] == true,
            hasUi: m['ui'] != null,
          );
        case 'local_agent_message':
        case 'respond_to_coordinator':
        case 'cua':
        // The wire spells display kinds in snake_case (tool_display.rs:660-671
        // `validate_tool_call_display`); these two were hyphenated here, so the
        // cases never matched and both families' displays were dropped.
        case 'create_workflow':
        case 'eval_workflow_snippet':
        // Carried, not yet drawn. Each of these has a validator and no card of
        // its own yet; decoding them as OtherDisplay keeps the display on the
        // row instead of throwing it away, and the run-family patch types the
        // five workflow ones when it builds the cards that read them.
        case 'get_workflow_run':
        case 'list_workflow_runs':
        case 'saved_workflow_list':
        case 'list_models':
        case 'resume_workflow_run':
        case 'node_repl_images':
          return OtherDisplay('${m['kind'] ?? m['type']}', m);
      }
      return null;
    } catch (_) {
      return null;
    }
  }
}

class BashDisplay extends ToolDisplay {
  final String stdout, stderr;
  final int? exitCode;
  final bool timedOut, cancelled, truncated;
  final String? backgroundTaskId;
  const BashDisplay({
    required this.stdout,
    required this.stderr,
    this.exitCode,
    this.timedOut = false,
    this.cancelled = false,
    this.truncated = false,
    this.backgroundTaskId,
  });
}

class DiffHunk {
  final int oldStart, newStart;
  final List<String> lines; // prefixed ' ', '+', '-'
  const DiffHunk(
      {required this.oldStart, required this.newStart, required this.lines});
}

class FileDiffDisplay extends ToolDisplay {
  final String filePath;
  final int additions, deletions;
  final List<DiffHunk> hunks;
  const FileDiffDisplay(
      {required this.filePath,
      required this.additions,
      required this.deletions,
      required this.hunks});
}

class TaskOutputDisplay extends ToolDisplay {
  // The wire sends retrievalStatus, taskStatus, output and truncated
  // (tool_display.rs:230-236 `validate_task_output`). This used to read `status`
  // and `retrieval_status`, which nothing sends, so both fields were always
  // empty and the row's second line never appeared.
  final String retrievalStatus, taskStatus, output;
  final bool truncated;
  const TaskOutputDisplay(
      {required this.retrievalStatus,
      required this.taskStatus,
      required this.output,
      required this.truncated});
}

class TaskStopDisplay extends ToolDisplay {
  // taskId, taskType, command, message, truncated (tool_display.rs:725).
  final String taskId, taskType, command, message;
  final bool truncated;
  const TaskStopDisplay(
      {required this.taskId,
      required this.taskType,
      required this.command,
      required this.message,
      required this.truncated});
}

class McpDisplay extends ToolDisplay {
  final String serverName, toolName;
  final String? description;
  final bool unavailable, hasUi;
  const McpDisplay(
      {required this.serverName,
      required this.toolName,
      this.description,
      this.unavailable = false,
      this.hasUi = false});
}

class OtherDisplay extends ToolDisplay {
  final String kind;
  final Map<String, Object?> raw;
  const OtherDisplay(this.kind, this.raw);
}

/// The Bash card's bounded live output window, as the host sends it
/// (shared/src/execution-output-preview.ts, a `.strict()` schema).
///
/// `text` and `fullText` carry the same tail window at the schema's 4 KiB cap:
/// the redundancy is the schema's, not a mistake. What must never happen is a
/// head window labelled "full" - the host drops the middle and says so through
/// [linesEstimated].
class ExecutionOutputPreview {
  const ExecutionOutputPreview({
    required this.text,
    required this.fullText,
    required this.totalLines,
    required this.totalBytes,
    required this.linesEstimated,
  });

  static const maxCharacters = 4096;

  final String text;
  final String fullText;
  final int totalLines;
  final int totalBytes;

  /// True when lines were dropped from the middle, so [totalLines] is exact
  /// but the window is not contiguous.
  final bool linesEstimated;

  /// Strict, like the schema: exactly these five keys, the right types, the
  /// caps respected. Anything else is not a preview, and the card then falls
  /// back to the result text rather than rendering a half-understood object.
  static ExecutionOutputPreview? parse(Object? raw) {
    if (raw is! Map) return null;
    const keys = {
      'text',
      'fullText',
      'totalLines',
      'totalBytes',
      'linesEstimated',
    };
    if (raw.keys.length != keys.length) return null;
    for (final k in raw.keys) {
      if (!keys.contains(k)) return null;
    }
    final text = raw['text'];
    final fullText = raw['fullText'];
    final totalLines = raw['totalLines'];
    final totalBytes = raw['totalBytes'];
    final estimated = raw['linesEstimated'];
    if (text is! String || text.length > maxCharacters) return null;
    if (fullText is! String || fullText.length > maxCharacters) return null;
    if (totalLines is! int || totalLines < 0) return null;
    if (totalBytes is! int || totalBytes < 0) return null;
    if (estimated is! bool) return null;
    return ExecutionOutputPreview(
      text: text,
      fullText: fullText,
      totalLines: totalLines,
      totalBytes: totalBytes,
      linesEstimated: estimated,
    );
  }
}

class ToolCallRow {
  final String toolCallId, toolName;
  final ToolRowStatus status;
  final String? inputText;
  final Object? input;
  final String? outputText;
  final bool outputTruncated;
  final ToolDisplay? display;
  final String? errorMessage;
  /// The live output window while a command runs; null once it stops, which
  /// is what keeps a finished row from showing a stale preview.
  final ExecutionOutputPreview? outputPreview;
  final bool backgrounded;
  final int? startedAt, endedAt;

  /// o125 (optional, <=120 chars): the server's one-line summary shown after
  /// the tool name. Null -> the builders' own summary from the input.
  final String? subLabel;

  /// Words the host needs on this row while the card is closed - a prompt that
  /// expired with nobody answering it. It lives on the row rather than on the
  /// spec because a group has to be able to see it: a closed group builds no
  /// children, so a group opens itself when a child carries one of these
  /// (widgets.dart's ToolGroupCard), and it can only know that from the row.
  final String? noteText;

  /// o127 (optional, live only): the tool's own structured result metadata - the
  /// `result.meta` the tool attached, carried by the bridge onto the row
  /// (v4_bridge.rs:447-449). Decoded here and interpreted nowhere: the field exists so a
  /// builder can add a detail on top of a row, never so a card can depend on it.
  ///
  /// Three facts make that the only safe contract. The tool layer stashes meta under a
  /// silent 8 KiB cap (runtime.rs:63, :718-725), so a large answer arrives with none and
  /// nothing says so. The durable copy of a result is `Part::ToolResult { id, name,
  /// output, is_error }` (types.rs:38) and carries no meta at all. The event log keeps
  /// the meta and drops the text (tests/tool_result_event_bound.rs). So the same result
  /// has meta while it is live and has none after a reload, and a card that treats meta
  /// as required is broken in production without being broken in a test.
  final Map<String, Object?>? meta;

  const ToolCallRow({
    required this.toolCallId,
    required this.toolName,
    required this.status,
    this.inputText,
    this.input,
    this.outputText,
    this.outputTruncated = false,
    this.display,
    this.errorMessage,
    this.outputPreview,
    this.backgrounded = false,
    this.startedAt,
    this.endedAt,
    this.subLabel,
    this.noteText,
    this.meta,
  });

  ToolCallRow withNote(String text) => ToolCallRow(
        toolCallId: toolCallId,
        toolName: toolName,
        status: status,
        inputText: inputText,
        input: input,
        outputText: outputText,
        outputTruncated: outputTruncated,
        display: display,
        errorMessage: errorMessage,
        outputPreview: outputPreview,
        backgrounded: backgrounded,
        startedAt: startedAt,
        endedAt: endedAt,
        subLabel: subLabel,
        noteText: text,
        meta: meta,
      );

  Map<String, Object?> get inputMap => _asMap(input) ?? const {};

  /// Tolerant decode: never throws; a bad display is dropped, the row survives.
  factory ToolCallRow.fromJson(Map<String, Object?> j) {
    final out = _asMap(j['output']);
    final err = _asMap(j['error']);
    Object? display;
    try {
      display = out?['display'] ?? j['display'];
    } catch (_) {}
    return ToolCallRow(
      toolCallId: _str(j['toolCallId']) ?? '',
      toolName: _str(j['toolName']) ?? '',
      status: _parseStatus(j['status']),
      inputText: _str(j['inputText']),
      // The host sends a tool's arguments as `inputText` (a JSON string) and
      // never as an `input` map (reev-protocol v4_bridge.rs:304-306 builds the
      // row with "inputText": d["input"].to_string() and no "input" key), so
      // reading only `input` handed every settled row an empty map: Read,
      // Write and Edit drew their kind label with no path, no file chip and no
      // diff. The reference has this fallback in
      // v4/toolCallRowAdapter.ts:36-56 @82a618d4 (resolveToolInputPreview: when row.input
      // is undefined, recover it from row.inputText), and the port kept only
      // the streaming half of it. Recover the settled half here.
      input: j['input'] ?? _inputFromText(_str(j['inputText'])),
      outputText: _str(out?['text']),
      outputTruncated: out?['truncated'] == true,
      display: ToolDisplay.decode(display),
      // An empty message is no message: the host writes "" when a failed
      // call's content was empty, and `??` would stop there with nothing to
      // show while the output text sat behind it.
      errorMessage: switch (_str(err?['message'])) {
        final m? when m.isNotEmpty => m,
        _ => null,
      },
      outputPreview: ExecutionOutputPreview.parse(j['outputPreview']),
      backgrounded: j['backgrounded'] == true,
      startedAt: _int(j['startedAt']),
      endedAt: _int(j['endedAt']),
      subLabel: _str(j['subLabel']),
      // A non-map, a null or a missing key all leave this null and the row intact;
      // nothing is promoted out of it here, or a meta field would become
      // indistinguishable from the text-derived one every card already reads.
      meta: _asMap(j['meta']),
    );
  }

  factory ToolCallRow.fromJsonString(String s) =>
      ToolCallRow.fromJson((jsonDecode(s) as Map).cast<String, Object?>());
}
