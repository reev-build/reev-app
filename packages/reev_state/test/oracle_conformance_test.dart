import 'dart:io';
import 'package:test/test.dart';

// Runs the PH0.4 projection replay when REEV_ORACLE_DIR points at the captures.
void main() {
  final dir = Platform.environment['REEV_ORACLE_DIR'];
  test('projection oracle replay', () async {
    final r = await Process.run('dart', ['run', 'tool/projection_conformance.dart', '$dir/projection']);
    final out = r.stdout.toString();
    expect(out, contains('crashes=0'));
    // 2 known seed-only artifacts (case-0161/0162, seedConfig has no delta).
    expect(out, contains('instancesMatching=286'));
  }, skip: dir == null ? 'set REEV_ORACLE_DIR' : false);
}
