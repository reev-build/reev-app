/// Bot-group input source: what a message from a Feishu/Lark group carries.
///
/// The host writes the whole source on the userInput row under `source`,
/// tagged `kind: "botGroup"`. That tag is the only shape accepted here: a
/// genUi or pluginUi envelope shares the key and must keep its own path, so
/// anything without the tag is not a bot group source.
///
/// A batch (several group messages admitted as one turn) expands to one row
/// per message, so a reader can point at a single message. Editing is refused
/// on a batch: the host replaces the whole batch, not one message in it.
library;

/// One message inside a batch.
class BotGroupMessage {
  const BotGroupMessage({
    required this.text,
    this.messageId,
    this.senderId,
    this.senderName,
    this.attachmentIndexes = const [],
    this.conversationQuotes,
  });

  final String text;
  final String? messageId;
  final String? senderId;
  final String? senderName;

  /// Indexes into the row's own `attachments` list.
  final List<int> attachmentIndexes;
  final List<Object?>? conversationQuotes;
}

/// The group a message came from, plus who sent it.
class BotGroupSource {
  const BotGroupSource({
    required this.provider,
    required this.senderId,
    this.senderName = '',
    this.botId = '',
    this.chatId = '',
    this.threadId = '',
    this.messageId,
    this.messages = const [],
  });

  /// `lark` or `feishu`; anything else keeps its raw value as the label.
  final String provider;
  final String senderId;
  final String senderName;
  final String botId;
  final String chatId;
  final String threadId;
  final String? messageId;
  final List<BotGroupMessage> messages;

  /// A batch is one turn carrying several group messages.
  bool get isBatch => messages.length > 1;
}

String _s(Object? v) => v is String ? v : '';

List<int> _indexes(Object? v) => [
      if (v is List)
        for (final i in v)
          if (i is int) i else if (i is num) i.toInt(),
    ];

/// Parse the source off a row, or null when the row carries none.
BotGroupSource? botGroupSourceOf(Object? source) {
  if (source is! Map) return null;
  if (_s(source['kind']) != 'botGroup') return null;
  final messages = <BotGroupMessage>[
    if (source['messages'] is List)
      for (final m in source['messages'] as List)
        if (m is Map)
          BotGroupMessage(
            text: _s(m['text']),
            messageId: m['messageId'] is String ? m['messageId'] as String : null,
            senderId: m['senderId'] is String ? m['senderId'] as String : null,
            senderName: m['senderName'] is String ? m['senderName'] as String : null,
            attachmentIndexes: _indexes(m['attachmentIndexes']),
            conversationQuotes:
                m['conversationQuotes'] is List ? m['conversationQuotes'] as List : null,
          ),
  ];
  return BotGroupSource(
    provider: _s(source['provider']),
    senderId: _s(source['senderId']),
    senderName: _s(source['senderName']),
    botId: _s(source['botId']),
    chatId: _s(source['chatId']),
    threadId: _s(source['threadId']),
    messageId: source['messageId'] is String ? source['messageId'] as String : null,
    messages: messages,
  );
}

/// "Lark · Sara": the platform, then the sender.
///
/// The saved display name is used when it says something the id does not; the
/// last six characters of the id stand in otherwise, which is what the
/// reference does when no member-name map is available.
String botGroupSenderLabel(BotGroupSource s) {
  final provider = switch (s.provider) {
    'lark' => 'Lark',
    'feishu' => 'Feishu',
    '' => '',
    final other => other,
  };
  final saved = s.senderName.trim();
  final name = saved.isNotEmpty && saved != s.senderId
      ? saved
      : (s.senderId.length > 6
          ? s.senderId.substring(s.senderId.length - 6)
          : s.senderId);
  return provider.isEmpty ? name : '$provider · $name';
}

/// Per-message source for an expanded row: the batch list and the topic
/// context are dropped so a single row never re-renders the whole batch.
Map<String, dynamic> _messageSource(
  Map<dynamic, dynamic> source,
  BotGroupMessage m,
) {
  final out = <String, dynamic>{};
  for (final e in source.entries) {
    out['${e.key}'] = e.value;
  }
  out.remove('messages');
  out.remove('topicContext');
  out.remove('topicHistory');
  out['messageId'] = m.messageId ?? out['messageId'];
  if (m.senderId != null) out['senderId'] = m.senderId;
  if (m.senderName != null) out['senderName'] = m.senderName;
  return out;
}

/// One row per group message, or the row unchanged when it is not a batch.
///
/// Attachments are split by index: each message keeps the ones it names, and
/// an attachment no message claims rides on the first expanded row, so nothing
/// is dropped and nothing is duplicated.
List<Map<String, dynamic>> expandBotGroupRow(Map<String, dynamic> row) {
  final source = row['source'];
  final parsed = botGroupSourceOf(source);
  if (parsed == null || parsed.messages.isEmpty) return [row];
  final all = row['attachments'] is List ? row['attachments'] as List : const [];
  final claimed = <int>{for (final m in parsed.messages) ...m.attachmentIndexes};
  final shared = [
    for (var i = 0; i < all.length; i++)
      if (!claimed.contains(i)) all[i],
  ];
  final batch = parsed.isBatch;
  return [
    for (var i = 0; i < parsed.messages.length; i++)
      {
        ...row,
        'text': parsed.messages[i].text,
        'conversationQuotes': parsed.messages[i].conversationQuotes ?? const [],
        'attachments': [
          for (var k = 0; k < all.length; k++)
            if (parsed.messages[i].attachmentIndexes.contains(k)) all[k],
          if (i == 0) ...shared,
        ],
        'source': _messageSource(source as Map, parsed.messages[i]),
        // The gate reads these: a row that came out of a batch is never
        // editable, and [originRowId] is the row the host actually has.
        if (batch) 'botGroupBatch': true,
        'botGroupOriginRowId': row['rowId'],
        if (batch) 'botGroupMessageIndex': i,
      },
  ];
}

/// Expand every batch row in a conversation, leaving other rows untouched.
///
/// Every message after the first gets a dotted suffix on its row id, so the
/// rendered rows stay unique while the first keeps the id the host knows.
List<Map<String, dynamic>> expandBotGroupRows(List<Map<String, dynamic>> rows) {
  final out = <Map<String, dynamic>>[];
  for (final r in rows) {
    final parts = expandBotGroupRow(r);
    for (var i = 0; i < parts.length; i++) {
      if (i > 0) parts[i]['rowId'] = '${r['rowId']}.$i';
      out.add(parts[i]);
    }
  }
  return out;
}

/// True when this row came out of a batch, so the edit gate must refuse it.
bool isBotGroupBatchRow(Map<String, dynamic> row) => row['botGroupBatch'] == true;
