import 'package:flutter_test/flutter_test.dart';
import 'package:reev_git/reev_git.dart';

void main() {
  test('channel service maps GIT_CONFLICT_API v1 wire shapes', () async {
    final calls = <String>[];
    final s = GitConflictChannelService((m, p) async {
      calls.add(
        '$m:${p['hunkIndex'] ?? ''}${p['choice'] ?? ''}:${p.containsKey('manualText')}',
      );
      switch (m) {
        case 'listConflicts':
          return [
            {'path': 'a.rs', 'hunkCount': 2, 'resolvedCount': 1},
            {'path': 'img.png', 'hunkCount': 0, 'resolvedCount': 0},
          ];
        case 'getConflictHunks':
          return [
            {
              'index': 0,
              'oursText': 'a\n',
              'theirsText': 'b\n',
              'baseText': null,
              'oursLabel': 'HEAD',
              'theirsLabel': 'feature/x',
              'choice': 'both',
              'manualText': null,
            },
          ];
        default:
          return {'ok': true};
      }
    });
    final files = await s.listConflicts('/ws');
    expect(files.map((f) => (f.path, f.hunkCount, f.resolvedCount)), [
      ('a.rs', 2, 1),
      ('img.png', 0, 0),
    ]);
    final h = (await s.getConflictHunks('/ws', 'a.rs')).single;
    expect(
      (h.index, h.oursLabel, h.theirsLabel, h.choice, h.baseText),
      (0, 'HEAD', 'feature/x', GitConflictChoice.both, null),
    );
    await s.resolveHunk('/ws', 'a.rs', 0, GitConflictChoice.ours);
    await s.resolveHunk(
      '/ws',
      'a.rs',
      1,
      GitConflictChoice.manual,
      manualText: '',
    );
    await s.markResolved('/ws', 'a.rs');
    expect(calls, contains('resolveHunk:0ours:false'));
    expect(calls, contains('resolveHunk:1manual:true'));
  });

  test('stale session reloads the file instead of dead-ending', () async {
    var getCalls = 0;
    var first = true;
    final svc = GitConflictChannelService((m, p) async {
      if (m == 'listConflicts')
        return [
          {'path': 'a.rs', 'hunkCount': 1, 'resolvedCount': 0},
        ];
      if (m == 'getConflictHunks') {
        getCalls++;
        return [
          {
            'index': 0,
            'oursText': 'x',
            'theirsText': 'y',
            'oursLabel': 'HEAD',
            'theirsLabel': 't',
          },
        ];
      }
      if (m == 'resolveHunk' && first) {
        first = false;
        throw Exception('file changed on disk since getConflictHunks');
      }
      return {};
    });
    final c = GitConflictController(
      service: svc,
      workspacePath: '/ws',
      strings: GitStrings.en,
      toast: (_) {},
    );
    await c.refresh();
    await c.open('a.rs');
    await c.choose(0, GitConflictChoice.theirs);
    expect(getCalls, 2);
    expect(c.errorMessage, contains('reloaded'));
    expect(c.hunks.single.choice, isNull);
    await c.choose(0, GitConflictChoice.theirs);
    expect(c.hunks.single.choice, GitConflictChoice.theirs);
  });
}
