/// Reduced port of the original ModelTrajectory data layer.
///
/// The record shape is INFERRED from usage: `ZCodeModelTrajectoryRecord`
/// lives in @zcode/services, which was not part of the reference export.
/// Fields below are exactly the ones the provided references touch:
/// requestId, model.modelId, response?.modelId, response?.usage,
/// request.messages, callSource?.kind, plus the timestamp and duration the
/// format helpers in ModelTrajectoryFormat.ts consume.
library;

import 'dart:convert';

/// Visual role of a trajectory message (ModelTrajectoryRoleStyles.ts).
enum TrajectoryVisualRole {
  system,
  user,
  assistant,
  reasoning,
  toolCall,
  toolResult
}

/// One content part of a trajectory message (ZCodeModelTrajectoryContentPart).
sealed class TrajectoryPart {
  const TrajectoryPart();
}

class TrajectoryTextPart extends TrajectoryPart {
  const TrajectoryTextPart(this.text);
  final String text;
}

class TrajectoryReasoningPart extends TrajectoryPart {
  const TrajectoryReasoningPart(this.text);
  final String text;
}

class TrajectoryToolCallPart extends TrajectoryPart {
  const TrajectoryToolCallPart(
      {this.toolCallId, required this.toolName, this.input});
  final String? toolCallId;
  final String toolName;
  final Object? input;
}

class TrajectoryToolResultPart extends TrajectoryPart {
  const TrajectoryToolResultPart({this.toolCallId, this.toolName, this.output});
  final String? toolCallId;
  final String? toolName;
  final Object? output;
}

class TrajectoryImagePart extends TrajectoryPart {
  const TrajectoryImagePart({this.mediaType});
  final String? mediaType;
}

class TrajectoryRawPart extends TrajectoryPart {
  const TrajectoryRawPart(this.raw);
  final Object? raw;
}

/// One message in a call's request or its response.
class TrajectoryMessage {
  const TrajectoryMessage({required this.role, required this.parts});

  /// 'system' | 'user' | 'assistant' | 'tool'.
  final String role;
  final List<TrajectoryPart> parts;
}

/// Token usage of one call (ZCodeModelTrajectoryUsage).
class TrajectoryUsage {
  const TrajectoryUsage(
      {this.inputTokens, this.outputTokens, this.totalTokens});
  final int? inputTokens;
  final int? outputTokens;
  final int? totalTokens;
}

/// One recorded model call (ZCodeModelTrajectoryRecord, flattened).
class TrajectoryRecord {
  const TrajectoryRecord({
    required this.requestId,
    required this.requestMessages,
    this.responseMessage,
    this.modelId,
    this.callSourceKind,
    this.startedAt,
    this.durationMs,
    this.finishReason,
    this.usage,
    this.truncated = false,
  });

  final String requestId;
  final List<TrajectoryMessage> requestMessages;
  final TrajectoryMessage? responseMessage;

  /// model.modelId ?? response?.modelId, resolved by the caller.
  final String? modelId;

  /// callSource?.kind: 'main', 'subagent', 'compact', 'sidecar',
  /// 'promptEnhance', 'sessionTitle', 'targetCompletion', anything else maps
  /// to the unknown-source label.
  final String? callSourceKind;

  /// ISO timestamp of the call (feeds formatTrajectoryClockTime).
  final String? startedAt;
  final int? durationMs;

  /// 'stop' | 'length' | 'toolCalls' | 'contentFilter'.
  final String? finishReason;
  final TrajectoryUsage? usage;

  /// Set by the host when a part, a message or this whole record was cut to stay
  /// under the engine's caps (crates/reev-agent-core/src/trajectory.rs: 4k chars of
  /// text, 2k of tool output, 4k of tool input, 64 KB per record). The call is then
  /// shorter than what the model actually saw, and a card that drew it as complete
  /// would be the same kind of lie as a zero standing in for something nobody
  /// measured.
  final bool truncated;
}

/// One row of the timeline: the record plus its resolved input messages.
class TrajectoryTimelineItem {
  const TrajectoryTimelineItem({
    required this.key,
    required this.record,
    required this.inputMessages,
  });
  final String key;
  final TrajectoryRecord record;
  final List<TrajectoryMessage> inputMessages;
}

/// Port of resolveTrajectoryTimelineItems: first main-conversation call shows
/// the full starting context; later main/subagent calls show only the new
/// non-assistant messages (assistant output of the previous call covers the
/// rest). Sidecar/compact and other auxiliary requests have an independent
/// prompt and must not use the main conversation's message-count delta.
List<TrajectoryTimelineItem> resolveTrajectoryTimelineItems(
    List<TrajectoryRecord> records) {
  var previousConversationMessageCount = 0;
  return [
    for (var index = 0; index < records.length; index++)
      () {
        final record = records[index];
        final resolved = _resolveInputMessages(
            record, index, previousConversationMessageCount);
        previousConversationMessageCount = resolved.nextCount;
        return TrajectoryTimelineItem(
          key: '${record.requestId}:$index',
          record: record,
          inputMessages: resolved.messages,
        );
      }(),
  ];
}

({List<TrajectoryMessage> messages, int nextCount}) _resolveInputMessages(
    TrajectoryRecord record, int index, int previousConversationMessageCount) {
  final messages = record.requestMessages;
  final usesDelta = _shouldUseConversationDelta(record);
  if (!usesDelta) {
    return (messages: messages, nextCount: previousConversationMessageCount);
  }
  final delta =
      _computeDeltaMessages(messages, previousConversationMessageCount, index);
  return (
    messages: index == 0
        ? delta
        : [
            for (final m in delta)
              if (m.role != 'assistant') m
          ],
    nextCount: messages.length,
  );
}

bool _shouldUseConversationDelta(TrajectoryRecord record) {
  final kind = record.callSourceKind;
  return kind == null || kind == 'main' || kind == 'subagent';
}

List<TrajectoryMessage> _computeDeltaMessages(
    List<TrajectoryMessage> messages, int previousMessageCount, int index) {
  if (index == 0) return messages;
  if (messages.length > previousMessageCount) {
    return messages.sublist(previousMessageCount);
  }
  if (messages.length < previousMessageCount) return messages;
  return const [];
}

/// Port of summarizeRecords: total tokens across calls + distinct models.
({int totalTokens, List<String> models}) summarizeTrajectoryRecords(
    List<TrajectoryRecord> records) {
  var totalTokens = 0;
  final models = <String>{};
  for (final record in records) {
    final total = record.usage?.totalTokens;
    if (total != null) totalTokens += total;
    final model = record.modelId;
    if (model != null) models.add(model);
  }
  return (totalTokens: totalTokens, models: models.toList());
}

/// Port of formatTrajectoryClockTime: locale clock time of an ISO timestamp.
/// INFERRED rendering: 24h HH:mm:ss (the original defers to the runtime
/// locale via toLocaleTimeString; the pane has no locale time formatter).
String formatTrajectoryClockTime(String value) {
  final time = DateTime.tryParse(value);
  if (time == null) return value;
  final local = time.toLocal();
  String two(int n) => n.toString().padLeft(2, '0');
  return '${two(local.hour)}:${two(local.minute)}:${two(local.second)}';
}

/// Port of formatTrajectoryDateTime.
String formatTrajectoryDateTime(String value) {
  final time = DateTime.tryParse(value);
  if (time == null) return value;
  final local = time.toLocal();
  String two(int n) => n.toString().padLeft(2, '0');
  return '${local.year}-${two(local.month)}-${two(local.day)} '
      '${two(local.hour)}:${two(local.minute)}:${two(local.second)}';
}

/// Port of formatTrajectoryDuration.
String formatTrajectoryDuration(int durationMs) {
  if (durationMs < 1000) return '${durationMs}ms';
  final seconds = durationMs / 1000;
  return '${durationMs < 10000 ? seconds.toStringAsFixed(2) : seconds.toStringAsFixed(1)}s';
}

/// Port of the formatValue helper: strings pass through, everything else is
/// pretty-printed JSON; null/empty renders as nothing (the view shows an em
/// dash placeholder).
String formatTrajectoryValue(Object? value) {
  if (value == null) return '';
  if (value is String) return value;
  try {
    return const JsonEncoder.withIndent('  ').convert(value);
  } catch (_) {
    return value.toString();
  }
}

/// All user-visible text of a record, for the sheet's plain text filter.
String trajectorySearchText(TrajectoryRecord record) {
  final buffer = StringBuffer()
    ..write(record.requestId)
    ..write(' ')
    ..write(record.modelId ?? '');
  void writeMessage(TrajectoryMessage message) {
    buffer
      ..write(' ')
      ..write(message.role);
    for (final part in message.parts) {
      buffer.write(' ');
      switch (part) {
        case TrajectoryTextPart(:final text):
          buffer.write(text);
        case TrajectoryReasoningPart(:final text):
          buffer.write(text);
        case TrajectoryToolCallPart(
            :final toolName,
            :final toolCallId,
            :final input
          ):
          buffer
            ..write(toolName)
            ..write(' ')
            ..write(toolCallId ?? '')
            ..write(' ')
            ..write(formatTrajectoryValue(input));
        case TrajectoryToolResultPart(
            :final toolName,
            :final toolCallId,
            :final output
          ):
          buffer
            ..write(toolName ?? '')
            ..write(' ')
            ..write(toolCallId ?? '')
            ..write(' ')
            ..write(formatTrajectoryValue(output));
        case TrajectoryImagePart(:final mediaType):
          buffer.write(mediaType ?? 'image');
        case TrajectoryRawPart(:final raw):
          buffer.write(formatTrajectoryValue(raw));
      }
    }
  }

  for (final message in record.requestMessages) {
    writeMessage(message);
  }
  final response = record.responseMessage;
  if (response != null) writeMessage(response);
  return buffer.toString();
}
