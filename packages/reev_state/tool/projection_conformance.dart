// Replays PH0.4 projection oracles (recorded outputs of the real TS reducer)
// through the Dart delta reducer. Usage: dart run tool/projection_conformance.dart <projection-dir>
import 'dart:convert';
import 'dart:io';

import 'package:reev_state/reev_state.dart';

Object? plain(Object? v) => jsonDecode(jsonEncode(v));

void main(List<String> args) {
  final dir = Directory(args.first);
  final files = dir.listSync().whereType<File>().where((f) => RegExp(r'case-\d+\.json$').hasMatch(f.path)).toList()
    ..sort((a, b) => a.path.compareTo(b.path));
  var cases = 0, instances = 0, instOk = 0, deltas = 0, keyChecks = 0, keyFail = 0, crashes = 0;
  final failures = <String>[];
  final opCounts = <String, int>{};
  for (final f in files) {
    final c = jsonDecode(f.readAsStringSync()) as Map<String, dynamic>;
    cases++;
    var caseOk = true;
    var idx = 0;
    for (final inst in (c['instances'] as List).cast<Map<String, dynamic>>()) {
      instances++;
      idx++;
      var s = ConversationSnapshot(seq: 0);
      final touched = <String>{};
      final seeded = (inst['ops'] as List).any((o) => (o as Map)['op'] != 'applyEvent');
      try {
        for (final o in (inst['ops'] as List).cast<Map<String, dynamic>>()) {
          for (final d in ((o['deltas'] as List?) ?? const []).cast<Map<String, dynamic>>()) {
            deltas++;
            opCounts[d['op'] as String] = (opCounts[d['op'] as String] ?? 0) + 1;
            if (d['op'] == 'state.updated') touched.addAll(((d['patch'] as Map).keys).cast<String>());
            s = applyDelta(s, d);
          }
        }
      } catch (e, st) {
        crashes++;
        caseOk = false;
        failures.add('${c['id']}#$idx CRASH $e\n$st');
        continue;
      }
      final fin = inst['finalSnapshot'] as Map<String, dynamic>;
      final bad = <String>[];
      void check(String key, Object? got, Object? want) {
        keyChecks++;
        if (!jsonDeepEqual(plain(got), plain(want))) {
          keyFail++;
          bad.add(key);
        }
      }
      final rows = fin['rows'] as Map<String, dynamic>;
      check('rows.window', s.rows.window, rows['window']);
      check('rows.totalCount', s.rows.totalCount, rows['totalCount']);
      check('rows.firstRowId', s.rows.firstRowId, rows['firstRowId']);
      // workflowRuns only when the reducer produced any workflow delta or final has it
      if (fin.containsKey('workflowRuns') || s.workflowRuns != null) {
        check('workflowRuns', s.workflowRuns, fin['workflowRuns']);
      }
      for (final k in touched) {
        if (k == 'workflowRuns' || k == 'rows') continue;
        check('state.$k', s.rest[k], fin[k]);
      }
      if (bad.isNotEmpty) {
        caseOk = false;
        failures.add('${c['id']}#$idx${seeded ? ' (seeded)' : ''} mismatch: ${bad.join(', ')}');
      } else {
        instOk++;
      }
    }
    if (!caseOk) {
      // already recorded
    }
  }
  print('cases=$cases instances=$instances instancesMatching=$instOk crashes=$crashes');
  print('deltas replayed=$deltas keyChecks=$keyChecks keyMismatches=$keyFail');
  print('delta ops: ${opCounts.entries.map((e) => '${e.key}=${e.value}').join(' ')}');
  print('failing instances: ${failures.length}');
  for (final x in failures.take(40)) {
    print('  $x');
  }
  exitCode = failures.isEmpty ? 0 : 1;
}
