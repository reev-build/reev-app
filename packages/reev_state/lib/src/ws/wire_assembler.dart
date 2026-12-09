import 'dart:convert';
import 'dart:typed_data';

/// Port of reev-protocol `binary.rs` (crc32) and `assembler.rs` (wire v3).
/// The wire format is byte-identical to the Rust encoder: crc32 (IEEE, lowercase
/// 8-hex) over the UTF-8 logical JSON, standard base64 with padding.

const wireVersion = 3;
const maxFrameBytes = 1024 * 1024;
const assemblyMaxBytes = 16 * 1024 * 1024;
const assemblyMaxFragments = 1024;
const assemblyMaxConcurrent = 32;
const assemblyMaxStagedBytes = 32 * 1024 * 1024;
const assemblyTimeoutMs = 30000;

const wireFaultInvalidPayload = 'proto.frameAssemblyInvalidPayload';

/// Schema-rejected content will be rejected again on re-delivery.
bool isDeterministicContentFault(String? reason) => reason == wireFaultInvalidPayload;

final List<int> _crcTable = () {
  final t = List<int>.filled(256, 0);
  for (var i = 0; i < 256; i++) {
    var c = i;
    for (var k = 0; k < 8; k++) {
      c = (c & 1) != 0 ? (c >> 1) ^ 0xEDB88320 : c >> 1;
    }
    t[i] = c;
  }
  return t;
}();

int crc32(List<int> bytes) {
  var c = 0xFFFFFFFF;
  for (final b in bytes) {
    c = _crcTable[(c ^ b) & 0xFF] ^ (c >> 8);
  }
  return (c ^ 0xFFFFFFFF) & 0xFFFFFFFF;
}

String crc32Hex(List<int> bytes) => crc32(bytes).toRadixString(16).padLeft(8, '0');

final RegExp _b64 = RegExp(r'^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$');

/// Strict base64 (standard alphabet, padded). Returns null when invalid.
Uint8List? strictBase64Decode(String s) {
  if (!_b64.hasMatch(s)) return null;
  try {
    return base64Decode(s);
  } on FormatException {
    return null;
  }
}

int utf8JsonLength(Object? v) => utf8.encode(jsonEncode(v)).length;

/// Conservative size of one topic notification as the Rust encoder measures it
/// (`EnvelopeBytes::reev_carrier`: NDJSON-equivalent line).
int measureNotificationBytes(Map<String, dynamic> wire) =>
    utf8JsonLength({'method': 'v4/conversation/frame', 'params': wire}) + 1;

sealed class AssemblyEvent {
  const AssemblyEvent();
}

class AssemblyComplete extends AssemblyEvent {
  const AssemblyComplete(this.frame, this.deliveryKind, this.topic, this.subscriptionId);
  final Map<String, dynamic> frame;
  final String deliveryKind; // initial | online | recovery
  final String topic;
  final String subscriptionId;
}

class AssemblyFault extends AssemblyEvent {
  const AssemblyFault(this.reasonCode, this.topic, this.subscriptionId, this.logicalFrameId,
      this.ordinal, this.deliveryKind);
  final String reasonCode;
  final String topic;
  final String subscriptionId;
  final String logicalFrameId;
  final int ordinal;
  final String? deliveryKind;
  bool get deterministic => isDeterministicContentFault(reasonCode);
  @override
  String toString() => 'AssemblyFault($reasonCode sub=$subscriptionId ord=$ordinal)';
}

const _completeKeys = {
  'wireVersion', 'kind', 'deliveryKind', 'logicalFrameId', 'logicalFrameOrdinal', 'topic',
  'subscriptionId', 'frame',
};
const _fragmentKeys = {
  'wireVersion', 'kind', 'deliveryKind', 'logicalFrameId', 'logicalFrameOrdinal', 'topic',
  'subscriptionId', 'fragmentIndex', 'fragmentCount', 'logicalBytes', 'checksum', 'dataBase64',
};
const _deliveries = {'initial', 'online', 'recovery'};

class _Assembly {
  _Assembly(this.kind, this.id, this.ordinal, this.topic, this.sub, this.count, this.logicalBytes,
      this.checksum, this.firstSeen)
      : frags = List<Uint8List?>.filled(count, null);
  final String kind, id, topic, sub, checksum;
  final int ordinal, count, logicalBytes, firstSeen;
  final List<Uint8List?> frags;
  int received = 0, decoded = 0;
}

/// Incremental wire assembler: every outcome is a validated logical frame or a
/// typed fault with a stable `proto.*` reason code. Same state machine as Rust.
class WireAssembler {
  WireAssembler(this.validator,
      {this.maxAssemblyBytes = assemblyMaxBytes,
      this.maxFragments = assemblyMaxFragments,
      this.maxConcurrent = assemblyMaxConcurrent,
      this.maxStagedBytes = assemblyMaxStagedBytes,
      this.timeoutMs = assemblyTimeoutMs,
      this.maxPhysicalFrameBytes = maxFrameBytes});

  final bool Function(Map<String, dynamic> frame) validator;
  final int maxAssemblyBytes, maxFragments, maxConcurrent, maxStagedBytes, timeoutMs;
  final int maxPhysicalFrameBytes;
  final Map<String, _Assembly> _assemblies = {};
  final Map<String, (String id, int ordinal)> _settled = {};
  int _staged = 0;

  (int, int) get stats => (_assemblies.length, _staged);

  static String _route(String t, String s) => '$t\u0000$s';

  void clear() {
    _assemblies.clear();
    _settled.clear();
    _staged = 0;
  }

  void discard(String topic, String sub) => _release(_route(topic, sub));

  _Assembly? _release(String key) {
    final a = _assemblies.remove(key);
    if (a != null) _staged -= a.decoded;
    return a;
  }

  void _settle(String key, String id, int ordinal) => _settled[key] = (id, ordinal);

  void _releaseAndSettle(String key, String id, int ordinal) {
    _release(key);
    _settle(key, id, ordinal);
  }

  AssemblyFault _faultA(_Assembly a, String r) =>
      AssemblyFault(r, a.topic, a.sub, a.id, a.ordinal, a.kind);

  List<AssemblyEvent> expire(int now) {
    final out = <AssemblyEvent>[];
    for (final k in _assemblies.keys.toList()) {
      final a = _assemblies[k]!;
      if (now - a.firstSeen >= timeoutMs) {
        _release(k);
        _settle(k, a.id, a.ordinal);
        out.add(_faultA(a, 'proto.frameAssemblyTimeout'));
      }
    }
    return out;
  }

  /// [wireBytes] is the UTF-8 length of the notification text that arrived, when
  /// the caller already has it. The physical-size guard wants the size of the
  /// bytes on the wire, and re-encoding the decoded map to measure it cost a
  /// second full UTF-8 pass over every inbound frame (measured: 3 encodes' worth
  /// of work per notification became 1). When it is null - tests and any caller
  /// without the text - the measurement falls back to encoding.
  List<AssemblyEvent> accept(Object? wireObj, int now, {int? wireBytes}) {
    final events = expire(now);
    if (wireObj is! Map) return events;
    final raw = wireObj.cast<String, dynamic>();
    String? str(String k) {
      final v = raw[k];
      return v is String && v.isNotEmpty ? v : null;
    }

    final topic = str('topic'), sub = str('subscriptionId'), id = str('logicalFrameId');
    if (topic == null || sub == null || id == null) return events;
    final bool isComplete;
    switch (raw['kind']) {
      case 'complete':
        isComplete = true;
      case 'fragment':
        isComplete = false;
      default:
        return events;
    }
    final ordRaw = raw['logicalFrameOrdinal'];
    final ordinalOk = ordRaw is int && ordRaw >= 1 && ordRaw <= 9007199254740991 ? ordRaw : null;
    final dk = raw['deliveryKind'];
    final delivery = dk is String && _deliveries.contains(dk) ? dk : null;
    AssemblyFault faultC(String r) =>
        AssemblyFault(r, topic, sub, id, ordinalOk ?? 0, delivery);
    if (ordinalOk == null) {
      events.add(faultC('proto.frameAssemblyMetadataMismatch'));
      return events;
    }
    final ordinal = ordinalOk;
    final key = _route(topic, sub);

    final settled = _settled[key];
    if (settled != null) {
      if (ordinal < settled.$2) return events;
      if (ordinal == settled.$2) {
        if (id != settled.$1) events.add(faultC('proto.frameAssemblyOrdinalConflict'));
        return events;
      }
    }

    if (delivery == 'recovery') {
      events.removeWhere((e) =>
          e is AssemblyFault && e.topic == topic && e.subscriptionId == sub && e.ordinal < ordinal);
    }

    final cur = _assemblies[key];
    if (cur != null) {
      if (ordinal < cur.ordinal) return events;
      if (ordinal == cur.ordinal) {
        if (id != cur.id) {
          final a = _release(key)!;
          _settle(key, a.id, a.ordinal);
          events.add(faultC('proto.frameAssemblyOrdinalConflict'));
          return events;
        }
      } else {
        final a = _release(key)!;
        _settle(key, a.id, a.ordinal);
        if (delivery != 'recovery') events.add(_faultA(a, 'proto.frameAssemblySuperseded'));
      }
    }

    if (delivery == null) {
      _releaseAndSettle(key, id, ordinal);
      events.add(faultC('proto.frameAssemblyMetadataMismatch'));
      return events;
    }
    if (isComplete) {
      _acceptComplete(raw, topic, sub, id, ordinal, delivery, key, events, faultC, wireBytes);
    } else {
      _acceptFragment(raw, topic, sub, id, ordinal, delivery, key, now, events, faultC, wireBytes);
    }
    return events;
  }

  bool _onlyKeys(Map m, Set<String> allowed) => m.keys.every(allowed.contains);

  bool _frameMatches(Object? f, String topic, String sub) =>
      f is Map && f['topic'] == topic && f['subscriptionId'] == sub;

  void _acceptComplete(Map<String, dynamic> raw, String topic, String sub, String id, int ordinal,
      String delivery, String key, List<AssemblyEvent> ev, AssemblyFault Function(String) faultC,
      int? wireBytes) {
    final frame = raw['frame'];
    if (!_onlyKeys(raw, _completeKeys) || frame == null) {
      _releaseAndSettle(key, id, ordinal);
      ev.add(faultC('proto.frameAssemblyMetadataMismatch'));
      return;
    }
    final envelopeBytes = wireBytes ?? measureNotificationBytes(raw);
    if (envelopeBytes > maxPhysicalFrameBytes) {
      _releaseAndSettle(key, id, ordinal);
      ev.add(faultC('proto.frameEnvelopeTooLarge'));
      return;
    }
    final a = _release(key);
    if (a != null) {
      _settle(key, a.id, a.ordinal);
      ev.add(_faultA(a, 'proto.frameAssemblyMetadataMismatch'));
      return;
    }
    // The frame is a sub-document of the envelope, so the envelope length is an
    // upper bound for it: no need to encode the frame again to bound it.
    if ((wireBytes ?? utf8JsonLength(frame)) > maxAssemblyBytes) {
      _settle(key, id, ordinal);
      ev.add(faultC('proto.frameAssemblyTooLarge'));
      return;
    }
    if (!_frameMatches(frame, topic, sub)) {
      _settle(key, id, ordinal);
      ev.add(faultC('proto.frameAssemblyMetadataMismatch'));
      return;
    }
    final fm = frame.cast<String, dynamic>();
    if (!validator(fm)) {
      _settle(key, id, ordinal);
      ev.add(faultC(wireFaultInvalidPayload));
      return;
    }
    _settle(key, id, ordinal);
    ev.add(AssemblyComplete(fm, delivery, topic, sub));
  }

  void _acceptFragment(Map<String, dynamic> raw, String topic, String sub, String id, int ordinal,
      String delivery, String key, int now, List<AssemblyEvent> ev,
      AssemblyFault Function(String) faultC, int? wireBytes) {
    void bail(String r) {
      _releaseAndSettle(key, id, ordinal);
      ev.add(faultC(r));
    }

    final cks = raw['checksum'];
    final shapeOk = _onlyKeys(raw, _fragmentKeys) &&
        raw['fragmentIndex'] is num &&
        raw['fragmentCount'] is num &&
        raw['logicalBytes'] is num &&
        raw['dataBase64'] is String &&
        cks is Map &&
        _onlyKeys(cks, {'algorithm', 'value'}) &&
        cks['algorithm'] is String &&
        cks['value'] is String;
    if (!shapeOk) return bail('proto.frameAssemblyMetadataMismatch');
    if ((wireBytes ?? measureNotificationBytes(raw)) > maxPhysicalFrameBytes) {
      return bail('proto.frameEnvelopeTooLarge');
    }
    int? asU(String k) {
      final v = raw[k];
      return v is int && v >= 0 ? v : null;
    }

    final idx = asU('fragmentIndex'), count = asU('fragmentCount'), lbytes = asU('logicalBytes');
    if (count != null && count > maxFragments) return bail('proto.frameFragmentCountExceeded');
    if (lbytes != null && lbytes > maxAssemblyBytes) return bail('proto.frameAssemblyTooLarge');
    final cksAlg = cks['algorithm'] as String;
    final cksVal = cks['value'] as String;
    if (idx == null || count == null || lbytes == null) {
      return bail('proto.frameAssemblyMetadataMismatch');
    }
    final hexOk = RegExp(r'^[0-9a-f]{8}$').hasMatch(cksVal);
    if (count < 1 || idx >= count || lbytes < 1 || count > lbytes || cksAlg != 'crc32' || !hexOk) {
      return bail('proto.frameAssemblyMetadataMismatch');
    }
    final decoded = strictBase64Decode(raw['dataBase64'] as String);
    if (decoded == null) return bail('proto.frameAssemblyInvalidBase64');

    final existing = _assemblies[key];
    if (existing != null) {
      if (existing.count != count ||
          existing.kind != delivery ||
          existing.logicalBytes != lbytes ||
          existing.checksum != cksVal) {
        final a = _release(key)!;
        _settle(key, a.id, a.ordinal);
        ev.add(faultC('proto.frameAssemblyMetadataMismatch'));
        return;
      }
    } else {
      if (_assemblies.length >= maxConcurrent) {
        _settle(key, id, ordinal);
        ev.add(faultC('proto.frameAssemblyConcurrentLimit'));
        return;
      }
      if (_staged + decoded.length > maxStagedBytes) {
        _settle(key, id, ordinal);
        ev.add(faultC('proto.frameAssemblyBudgetExceeded'));
        return;
      }
      _assemblies[key] = _Assembly(delivery, id, ordinal, topic, sub, count, lbytes, cksVal, now);
    }
    var a = _assemblies[key]!;
    final prev = a.frags[idx];
    if (prev != null) {
      if (!_listEq(prev, decoded)) {
        final r = _release(key)!;
        _settle(key, r.id, r.ordinal);
        ev.add(faultC('proto.frameAssemblyFragmentConflict'));
      }
      return;
    }
    if (_staged + decoded.length > maxStagedBytes) {
      final r = _release(key)!;
      _settle(key, r.id, r.ordinal);
      ev.add(faultC('proto.frameAssemblyBudgetExceeded'));
      return;
    }
    if (a.decoded + decoded.length > a.logicalBytes) {
      final r = _release(key)!;
      _settle(key, r.id, r.ordinal);
      ev.add(faultC('proto.frameAssemblyLengthMismatch'));
      return;
    }
    a.frags[idx] = decoded;
    a.received++;
    a.decoded += decoded.length;
    _staged += decoded.length;
    if (a.received != a.count) return;

    a = _release(key)!;
    _settle(key, a.id, a.ordinal);
    if (a.decoded != a.logicalBytes) {
      ev.add(_faultA(a, 'proto.frameAssemblyLengthMismatch'));
      return;
    }
    // Concatenate as bytes, not as a boxed List<int>: spreading the fragments
    // into a growable list allocated one boxed int per byte of the frame
    // (measured: 36,321 us for 1 MB in 8 fragments, against 5,150 us here).
    final bb = BytesBuilder(copy: false);
    for (final f in a.frags) {
      bb.add(f!);
    }
    final logical = bb.takeBytes();
    if (crc32Hex(logical) != a.checksum) {
      ev.add(_faultA(a, 'proto.frameAssemblyChecksumMismatch'));
      return;
    }
    final String text;
    try {
      text = utf8.decode(logical);
    } on FormatException {
      ev.add(_faultA(a, 'proto.frameAssemblyInvalidUtf8'));
      return;
    }
    final Object? value;
    try {
      value = jsonDecode(text);
    } on FormatException {
      ev.add(_faultA(a, 'proto.frameAssemblyInvalidJson'));
      return;
    }
    if (!_frameMatches(value, a.topic, a.sub)) {
      ev.add(_faultA(a, 'proto.frameAssemblyMetadataMismatch'));
      return;
    }
    final fm = (value as Map).cast<String, dynamic>();
    if (!validator(fm)) {
      ev.add(_faultA(a, wireFaultInvalidPayload));
      return;
    }
    ev.add(AssemblyComplete(fm, a.kind, a.topic, a.sub));
  }

  static bool _listEq(List<int> a, List<int> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }
}

const _streamPaths = {'text', 'inputText', 'output.text', 'summaryText'};
const _stateKeys = {
  'runtimeInitialization', 'revision', 'control', 'sharedContextImport', 'availability',
  'inputRouting', 'meta', 'config', 'modelTransition', 'usage', 'queue', 'pendingInteractions',
  'pendingCommands', 'backgroundWorks', 'subagents', 'workflowRuns', 'goal', 'plan',
  'workspaceHookAdmission', 'resolvedInteraction',
};

/// Client-side logical frame validator (mirrors the Rust `is_valid_conversation_frame` checks
/// that matter for fail-closed delivery: topic, ids, seqs, payload kind, snapshot required keys,
/// delta op shapes, state patch keys). Deep typing of nested state stays server-side.
bool isValidConversationFrame(Map<String, dynamic> f) {
  final topic = f['topic'];
  if (topic is! String || !topic.startsWith('conversation/') || topic.length <= 13) return false;
  if (f['subscriptionId'] is! String) return false;
  if (f['fromSeq'] is! int || f['toSeq'] is! int || f['sentAt'] is! num) return false;
  final p = f['payload'];
  if (p is! Map) return false;
  if (p['kind'] == 'snapshot') {
    final s = p['snapshot'];
    if (s is! Map || s['protocolVersion'] != 1 || s['sessionId'] is! String) return false;
    if (s['logEpoch'] is! String || s['seq'] is! int || s['revision'] is! int) return false;
    final rows = s['rows'];
    if (rows is! Map || rows['window'] is! List || rows['totalCount'] is! int) return false;
    for (final k in ['control', 'availability', 'inputRouting', 'meta', 'config', 'usage', 'queue']) {
      if (s[k] is! Map) return false;
    }
    for (final k in ['pendingInteractions', 'pendingCommands', 'backgroundWorks']) {
      if (s[k] is! List) return false;
    }
    final meta = s['meta'] as Map;
    return meta['title'] is String && const {'default', 'generated', 'custom'}.contains(meta['titleSource']);
  }
  if (p['kind'] == 'deltas') {
    final ds = p['deltas'];
    if (ds is! List) return false;
    for (final d in ds) {
      if (d is! Map) return false;
      switch (d['op']) {
        case 'row.appended' || 'row.upserted':
          final r = d['row'];
          if (r is! Map || r['rowId'] is! int || r['kind'] is! String) return false;
        case 'row.removed':
          if (d['fromRowId'] is! int) return false;
        case 'row.delta':
          if (d['rowId'] is! int || !_streamPaths.contains(d['path']) || d['append'] is! String) {
            return false;
          }
        case 'state.updated':
          final patch = d['patch'];
          if (patch is! Map || !patch.keys.every(_stateKeys.contains)) return false;
          if (patch.containsKey('revision') && patch['revision'] is! int) return false;
        case 'workflowRun.updated' || 'workflowRun.removed':
          if (d['runId'] is! String || d['revision'] is! num) return false;
        case String o when o.startsWith('pluginUi.'):
          break;
        default:
          return false;
      }
    }
    return true;
  }
  return false;
}
