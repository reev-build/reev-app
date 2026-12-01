// Reassembles wire frames (base64 fragments, crc32) and replays delta payloads through applyDelta.
import 'dart:convert';
import 'dart:io';
import 'package:reev_state/reev_state.dart';

int crc32(List<int> b) {
  var c = 0xFFFFFFFF;
  for (final x in b) {
    c ^= x;
    for (var k = 0; k < 8; k++) c = (c & 1) != 0 ? (c >> 1) ^ 0xEDB88320 : c >> 1;
  }
  return (c ^ 0xFFFFFFFF) & 0xFFFFFFFF;
}

void main(List<String> a) {
  final dir = Directory('${a.first}/frames');
  var ok = 0, bad = 0;
  for (final f in dir.listSync().whereType<File>().where((f) => f.path.endsWith('.json')).toList()..sort((x, y) => x.path.compareTo(y.path))) {
    final d = jsonDecode(f.readAsStringSync());
    if (d is! Map || d['wires'] == null || d['logicalFrame'] == null) { print('skip ${f.uri.pathSegments.last}'); continue; }
    final wires = (d['wires'] as List).cast<Map>();
    final parts = <int, List<int>>{};
    Object? logical;
    String? crc;
    for (final w in wires) {
      if (w['kind'] == 'complete') { logical = w['frame']; }
      else { parts[w['fragmentIndex'] as int] = base64Decode(w['dataBase64'] as String); crc = w['checksum']['value'] as String; }
    }
    var note = '';
    if (parts.isNotEmpty) {
      final bytes = [for (var i = 0; i < parts.length; i++) ...parts[i]!];
      final got = crc32(bytes).toRadixString(16).padLeft(8, '0');
      if (got != crc) note += ' crc mismatch $got!=$crc';
      if (bytes.length != d['logicalFrameBytes']) note += ' len ${bytes.length}!=${d['logicalFrameBytes']}';
      logical = jsonDecode(utf8.decode(bytes));
    }
    final elided = (d['logicalFrame'] as Map)['payload'] is String;
    if (!elided && !jsonDeepEqual(logical, d['logicalFrame'])) note += ' logical mismatch';
    if (elided) note += '';
    var s = ConversationSnapshot(seq: 0);
    final p = (logical as Map)['payload'] as Map;
    if (p['kind'] == 'deltas') {
      try { for (final x in (p['deltas'] as List).cast<Map<String, dynamic>>()) { s = applyDelta(s, x); } }
      catch (e) { note += ' apply threw $e'; }
    }
    print('${f.uri.pathSegments.last}: ${note.isEmpty ? "OK" : note} (wires=${wires.length}, bytes=${d['logicalFrameBytes']})');
    note.isEmpty ? ok++ : bad++;
  }
  print('ok=$ok bad=$bad');
}
