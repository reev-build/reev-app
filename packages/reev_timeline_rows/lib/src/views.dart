/// Typed, tolerant views over reev_state `Row` maps (named RowMap here: `Row` collides with the Flutter widget) (wire-faithful JSON).
/// Unknown/missing fields never throw: the protocol keeps evolving and a
/// malformed decoration must not kill the row.
library;

import 'bot_group.dart';

typedef RowMap = Map<String, dynamic>;

String? _n(Object? v) => v is String ? v : null;
String _s(Object? v, [String d = '']) => v is String ? v : d;
int? _i(Object? v) => v is num ? v.toInt() : null;
List<dynamic> _l(Object? v) => v is List ? v : const [];
double? _d(Object? v) => v is num ? v.toDouble() : null;

/// The display name of a row attachment.
///
/// Reference rows carry `fileName`; older payloads carry `filename`, `name` or
/// `displayName`. All four are accepted, canonical first: reading only the
/// lower-case spellings is what made a real attachment render as the literal
/// word "attachment".
String _attachmentName(Object? a) {
  if (a is! Map) return 'attachment';
  for (final k in const ['fileName', 'filename', 'name', 'displayName']) {
    final v = a[k];
    if (v is String && v.isNotEmpty) return v;
  }
  return 'attachment';
}

class RowBase {
  RowBase(RowMap r)
      : rowId = _i(r['rowId']) ?? 0,
        kind = _s(r['kind']),
        raw = r;
  final int rowId;
  final String kind;
  final RowMap raw;
}

class TurnHeaderView extends RowBase {
  TurnHeaderView(super.r)
      : origin = _s(r['origin']),
        state = _s(r['state']),
        activeMs = _d(r['activeMs']);
  final String origin;
  final String state;
  final double? activeMs;
}

class UserInputView extends RowBase {
  UserInputView(super.r)
      : text = _s(r['text']),
        origin = _s(r['origin'], 'realUser'),
        guided = r['guided'] == true,
        // A steer that is still waiting to be consumed. The label travels on
        // the row because the catalog entry is pending Ahmed's approval; the
        // row renders t('chat.message.turnSteer.pending') when it is absent.
        steerPending = r['steerPending'] == true,
        steerPendingLabel = _s(r['steerPendingLabel']),
        source = r['source'] is Map
            ? (r['source'] as Map).cast<String, Object?>()
            : null,
        epilogueStart = _i(r['epilogueStart']),
        attachmentRows = [
          for (final a in _l(r['attachments']))
            if (a is Map) a.cast<String, dynamic>(),
        ],
        attachments = [
          for (final a in _l(r['attachments'])) _attachmentName(a),
        ],
        botGroupSource = botGroupSourceOf(r['source']);
  final String text;
  final String origin;
  final bool guided;

  /// Waiting to be consumed by the running turn (reference:
  /// ConversationPendingGuideList, one row per pending item).
  final bool steerPending;
  final String steerPendingLabel;
  final Map<String, Object?>? source;
  final int? epilogueStart;
  final List<String> attachments;

  /// The attachments as the host sent them, so a chip can read `sourceKind`
  /// and `messageCount` (the topic-history pill) instead of only a file name.
  final List<Map<String, dynamic>> attachmentRows;

  /// Set when this message came from a Feishu/Lark group; null for every
  /// message typed in the app, which renders exactly as it did before.
  final BotGroupSource? botGroupSource;

  /// (visible, epilogue). Epilogue is the engine-appended tail; 0 = whole text.
  (String, String) get split {
    final at = epilogueStart;
    if (at == null || at < 0 || at > text.length) return (text, '');
    return (text.substring(0, at), text.substring(at));
  }
}

class AssistantTextView extends RowBase {
  AssistantTextView(super.r)
      : text = _s(r['text']),
        state = _s(r['state'], 'complete'),
        model = _n(r['model']),
        copyText = _n(r['copyText']),
        createdAtMs = _validMs((r['createdAt'] as num?)?.toInt()),
        feedback = _n(r['feedback']),
        hideActions = r['hideActions'] == true;
  /// Row creation time (epoch ms) when the hub supplies it; drives the
  /// timestamp next to the action icons.
  final int? createdAtMs;
  final String text;
  final String state;
  final String? model;

  /// Turn-tail annotations from the host (reference: actions only on the
  /// turn's tail segment, copying the turn's merged text).
  final String? copyText;
  final bool hideActions;

  /// The rating stored on this reply ('like' / 'dislike'), null when unrated.
  /// The action bar lights the matching thumb from it; a tap sends the new
  /// value and the projection that comes back is the authority.
  final String? feedback;
  bool get streaming => state == 'streaming';
}

class ReasoningView extends RowBase {
  ReasoningView(super.r)
      : text = _s(r['text']),
        state = _s(r['state'], 'complete'),
        durationMs = _d(r['durationMs']);
  final String text;
  final String state;
  final double? durationMs;
  bool get streaming => state == 'streaming';
  int? get durationSeconds => durationMs == null ? null : (durationMs! / 1000).ceil().clamp(1, 1 << 30);
}

class ToolCallView extends RowBase {
  ToolCallView(super.r)
      : toolName = _s(r['toolName']),
        status = _s(r['status'], 'running'),
        inputText = _s(r['inputText']),
        errorMessage = (r['error'] is Map) ? _s((r['error'] as Map)['message']) : null,
        outputText = _outText(r['output']),
        outputPath = _payloadString(r, 'outputPath'),
        truncated = _payloadFlag(r, 'truncated'),
        workId = _nullableString(r['workId']),
        toolCallId = _nullableString(r['toolCallId']);
  final String toolName;
  final String status;
  final String inputText;
  final String? errorMessage;
  final String? outputText;

  /// Path to the full output file, when the tool payload carries one.
  ///
  /// A long command's text above can be a tail; this is where the rest lives.
  /// Null when the payload has no path, and then nothing may offer to open it.
  final String? outputPath;

  /// True when the payload says [outputText] is only part of the output.
  ///
  /// Without this a reader believes a truncated output is the whole thing,
  /// which is worse than being told it is cut.
  final bool truncated;

  /// The background work this call belongs to.
  ///
  /// A tool call row carries BOTH ids and they are different id spaces: the
  /// tool call id names the call, the work id names the background work that
  /// `cancelBackgroundWork` takes and that the snapshot lists under
  /// `backgroundWorks`. Anything keying on one must not accept the other.
  final String? workId;
  final String? toolCallId;

  /// Absent is null, here as everywhere else in this class.
  ///
  /// The older shared `_s` helper answers '' for a missing value, which would
  /// make `workId == null` false for a tool call that has no background work -
  /// a nullable field that is never null, and a wrong answer for the first
  /// reader that checks it the obvious way.
  static String? _nullableString(Object? v) =>
      (v is String && v.isNotEmpty) ? v : null;

  static String? _payloadString(RowMap r, String key) {
    final o = r['output'];
    if (o is Map) {
      final v = o[key];
      if (v is String && v.isNotEmpty) return v;
    }
    final v = r[key];
    return (v is String && v.isNotEmpty) ? v : null;
  }

  static bool _payloadFlag(RowMap r, String key) {
    final o = r['output'];
    final v = (o is Map ? o[key] : null) ?? r[key];
    return v == true;
  }
  static String? _outText(Object? o) {
    if (o is String) return o;
    if (o is Map) {
      final t = o['text'] ?? o['content'] ?? o['summary'];
      if (t is String) return t;
    }
    return null;
  }
}

class ArtifactView extends RowBase {
  ArtifactView(super.r)
      : displayName = _s(r['displayName']),
        artifactType = _s(r['artifactType']),
        sizeBytes = _i(r['sizeBytes']) ?? 0;
  final String displayName;
  final String artifactType;
  final int sizeBytes;
}

class SubagentView extends RowBase {
  SubagentView(super.r)
      : subagentType = _s(r['subagentType']),
        status = _s(r['status'], 'running'),
        summaryText = _s(r['summaryText']);
  final String subagentType;
  final String status;
  final String summaryText;
}

class HookExecutionView {
  HookExecutionView(Map e)
      : hookRunId = _s(e['hookRunId']),
        hookIndex = _i(e['hookIndex']) ?? 0,
        didExecute = e['didExecute'] == true,
        displayName = _s(e['displayName']),
        state = _s(e['state']),
        outcome = _n(e['outcome']),
        sourceKind = _s(e['sourceKind']),
        durationMs = _d(e['durationMs']),
        blockReason = _n(e['blockReason']);
  final String hookRunId;

  /// Order within the invocation: the details list sorts by it.
  final int hookIndex;

  /// False for a hook the engine admitted and never started. The reference
  /// lists only the ones that ran.
  final bool didExecute;
  final String displayName;
  final String state;
  final String? outcome;
  final String sourceKind;
  final double? durationMs;
  final String? blockReason;
}

class HookInvocationView extends RowBase {
  HookInvocationView(super.r)
      : eventName = _s(r['hookEventName']),
        hookCount = _i(r['hookCount']) ?? 0,
        state = _s(r['state'], 'running'),
        durationMs = _d(r['durationMs']),
        executions = [
          for (final e in _l(r['executions']))
            if (e is Map) HookExecutionView(e),
        ];
  final String eventName;
  final int hookCount;
  final String state;
  final double? durationMs;
  final List<HookExecutionView> executions;
}

enum MarkerType {
  compact,
  forkNotice,
  forkCreated,
  worktreeCreated,
  modelChange,
  goalSet,
  goalVerify,
  retryNotice,
  checkpointRestored,
  unknown,
}

class TimelineMarkerView extends RowBase {
  TimelineMarkerView(super.r)
      : marker = (r['marker'] is Map) ? (r['marker'] as Map).cast<String, dynamic>() : const {},
        lane = _n(r['lane']);
  final Map<String, dynamic> marker;
  final String? lane;
  MarkerType get type => MarkerType.values.firstWhere(
        (t) => t.name == marker['type'],
        orElse: () => MarkerType.unknown,
      );
  String? str(String k) => marker[k] is String ? marker[k] as String : null;
  int? integer(String k) => _i(marker[k]);
}

/// Hub stamps createdAt 0 when the engine event had no time: malformed, draw none.
int? _validMs(int? v) => (v == null || v <= 0) ? null : v;
