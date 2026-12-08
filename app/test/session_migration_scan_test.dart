import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/session_migration.dart';
import 'package:reev_settings/reev_settings.dart';

/// The scan, against a fake host: a home directory with two Claude project folders, one of them
/// forty days cold. The point of these tests is the three answers the section draws - supported,
/// noSource, noRoute - and the filters the reference offers, without a device.
const _now = 1767225600000; // 2026-01-01T00:00:00Z
const _day = 86400000;

const _root = '/home/me/.claude/projects';

final _tree = <String, List<Map<String, Object?>>>{
  '/home/me': [
    {'name': '.claude', 'path': '/home/me/.claude', 'type': 'directory'},
  ],
  '/home/me/.claude': [
    {'name': 'projects', 'path': _root, 'type': 'directory'},
  ],
  _root: [
    {'name': '-home-me-api', 'path': '$_root/-home-me-api', 'type': 'directory'},
    {'name': '-home-me-web', 'path': '$_root/-home-me-web', 'type': 'directory'},
    {'name': 'README.txt', 'path': '$_root/README.txt', 'type': 'file'},
  ],
  '$_root/-home-me-api': [
    {'name': 'a.jsonl', 'path': '$_root/-home-me-api/a.jsonl', 'type': 'file'},
    {'name': 'b.jsonl', 'path': '$_root/-home-me-api/b.jsonl', 'type': 'file'},
    {'name': 'notes.md', 'path': '$_root/-home-me-api/notes.md', 'type': 'file'},
  ],
  '$_root/-home-me-web': [
    {'name': 'c.jsonl', 'path': '$_root/-home-me-web/c.jsonl', 'type': 'file'},
  ],
};

final _mtimes = <String, int>{
  '$_root/-home-me-api/a.jsonl': _now - _day,
  '$_root/-home-me-api/b.jsonl': _now - 2 * _day,
  '$_root/-home-me-web/c.jsonl': _now - 40 * _day,
};

/// A host that answers the three calls the scan makes, or throws where [fail] says.
Future<Object?> _rpc(
  String method,
  Map<String, dynamic> params, {
  String? fail,
}) async {
  if (fail == method) throw StateError('$method is down');
  switch (method) {
    case 'host/system/info':
      return {'homedir': '/home/me', 'platform': 'android'};
    case 'host/file/readdir':
      final path = params['path'] as String;
      final entries = _tree[path];
      if (entries == null) throw StateError('no such directory: $path');
      return entries;
    case 'host/file/stat':
      final path = params['path'] as String;
      if (_tree.containsKey(path)) {
        return {'path': path, 'type': 'directory'};
      }
      final ms = _mtimes[path];
      if (ms == null) throw StateError('no such file: $path');
      return {'path': path, 'type': 'file', 'size': 10, 'mtimeMs': ms};
    default:
      throw StateError('unexpected call $method');
  }
}

ClaudeSessionScan _scan({String? fail}) => ClaudeSessionScan(
  rpc: (m, p) => _rpc(m, p, fail: fail),
  clock: () => DateTime.fromMillisecondsSinceEpoch(_now),
);

void main() {
  test('a host with a projects directory is supported and names it', () async {
    final support = await _scan().probe();
    expect(support.state, MigrationSupportState.supported);
    expect(support.sourceDirectory, _root);
  });

  test('a host with no projects directory is noSource, not an empty scan', () async {
    final support = await _scan(fail: 'host/file/stat').probe();
    expect(support.state, MigrationSupportState.noSource);
    expect(support.sourceDirectory, isNull);
  });

  test('a host that does not answer at all is noRoute', () async {
    final support = await _scan(fail: 'host/system/info').probe();
    expect(support.state, MigrationSupportState.noRoute);
  });

  test('the window keeps the workspace active in it and drops the cold one', () async {
    final scan = await _scan().scan(range: MigrationRange.last7Days);
    expect(scan.candidates.map((c) => c.label), ['api']);
    expect(scan.candidates.single.sessionCount, 2);
    expect(scan.candidates.single.workspacePath, '/home/me/api');
    expect(scan.candidates.single.lastActiveMs, _now - _day);
    expect(scan.statBudgetSpent, isFalse);
  });

  test('All keeps both, newest activity first', () async {
    final scan = await _scan().scan(range: MigrationRange.all);
    expect(scan.candidates.map((c) => c.label), ['api', 'web']);
    expect(scan.sessionTotal, 3);
  });

  test('the current-workspace filter matches by the name Claude Code wrote', () async {
    // /home/me/web is -home-me-web on disk: the filter encodes the active path and compares
    // names, because decoding a name cannot tell /home/me/web from /home/me-w/eb.
    final web = await _scan().scan(
      range: MigrationRange.all,
      workspacePath: '/home/me/web',
    );
    expect(web.candidates.map((c) => c.label), ['web']);
    expect(web.candidates.single.sessionCount, 1);

    // A workspace with no directory of its own is absent, not an error.
    final none = await _scan().scan(
      range: MigrationRange.all,
      workspacePath: '/home/me/other',
    );
    expect(none.candidates, isEmpty);
  });
}
