import 'trajectory_model.dart';

/// The `session/trajectory` answer, mapped onto the sheet's records.
///
/// The wire shape is the engine's (`crates/reev-agent-core/src/trajectory.rs`), and its field
/// names were taken from this model in the first place, so this is a copy rather than a
/// translation: requestId, requestMessages, responseMessage, modelId, callSourceKind, startedAt,
/// durationMs, finishReason, usage{inputTokens,outputTokens,totalTokens}. The engine adds turnId
/// and seq, which the sheet does not draw and a reader needs; they are ignored here. `truncated`
/// is the record's own flag (the host cut this call to a cap), not the answer's - the sheet gets
/// the answer's flag separately, and the two say different things.
List<TrajectoryRecord> trajectoryRecordsFromJson(Object? json) {
  final root = json is Map ? json['records'] : json;
  if (root is! List) return const [];
  return [
    for (final r in root)
      if (r is Map) _record(r.cast<String, dynamic>()),
  ];
}

TrajectoryRecord _record(Map<String, dynamic> m) {
  final response = m['responseMessage'];
  return TrajectoryRecord(
    requestId: (m['requestId'] as String?) ?? '',
    requestMessages: _messages(m['requestMessages']),
    responseMessage: response is Map ? _message(response.cast<String, dynamic>()) : null,
    modelId: m['modelId'] as String?,
    callSourceKind: m['callSourceKind'] as String?,
    startedAt: m['startedAt'] as String?,
    durationMs: (m['durationMs'] as num?)?.toInt(),
    finishReason: m['finishReason'] as String?,
    usage: _usage(m['usage']),
    truncated: m['truncated'] == true,
  );
}

List<TrajectoryMessage> _messages(Object? v) => [
      if (v is List)
        for (final m in v)
          if (m is Map) _message(m.cast<String, dynamic>()),
    ];

TrajectoryMessage _message(Map<String, dynamic> m) => TrajectoryMessage(
      role: (m['role'] as String?) ?? '',
      parts: _parts(m['parts']),
    );

List<TrajectoryPart> _parts(Object? v) => [
      if (v is List)
        for (final p in v)
          if (p is Map) _part(p.cast<String, dynamic>()),
    ];

/// An unknown part type is kept as a raw part rather than dropped: a call whose content the sheet
/// does not know how to draw should still show that something was there.
TrajectoryPart _part(Map<String, dynamic> p) {
  switch (p['type']) {
    case 'text':
      return TrajectoryTextPart((p['text'] as String?) ?? '');
    case 'reasoning':
      return TrajectoryReasoningPart((p['text'] as String?) ?? '');
    case 'toolCall':
      return TrajectoryToolCallPart(
        toolCallId: p['toolCallId'] as String?,
        toolName: (p['toolName'] as String?) ?? '',
        input: p['input'],
      );
    case 'toolResult':
      return TrajectoryToolResultPart(
        toolCallId: p['toolCallId'] as String?,
        toolName: p['toolName'] as String?,
        output: p['output'],
      );
    case 'image':
      return TrajectoryImagePart(mediaType: p['mediaType'] as String?);
    default:
      return TrajectoryRawPart(p);
  }
}

TrajectoryUsage? _usage(Object? v) {
  if (v is! Map) return null;
  int? n(Object? x) => x is num ? x.toInt() : null;
  return TrajectoryUsage(
    inputTokens: n(v['inputTokens']),
    outputTokens: n(v['outputTokens']),
    totalTokens: n(v['totalTokens']),
  );
}
