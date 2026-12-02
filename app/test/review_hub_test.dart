import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/review_hub.dart';

void main() {
  test('turnSummary maps files per the pinned shape', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/review/turnSummary') {
        return {
          'files': [
            {
              'path': 'lib/a.dart',
              'hash': 'abc',
              'kind': 'text',
              'source': 'bash',
              'noGit': false,
              'countsKnown': true,
              'added': 10,
              'removed': 4,
            },
            {'path': 'bin.png', 'hash': 'z', 'kind': 'binary', 'noGit': true},
          ]
        };
      }
      if (m == 'host/review/hasGithubToken') return {'available': true};
      if (m == 'host/review/ciStatus') {
        return {'state': 'passing', 'checkName': 'tests', 'etag': 'e1'};
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    c.read(reviewProvider(('t1', 's1')));
    for (var i = 0; i < 4; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final s = c.read(reviewProvider(('t1', 's1')));
    expect(s.loading, isFalse);
    expect(s.files, hasLength(2));
    final f = s.files.first;
    expect(f.contentHash, 'abc');
    expect(f.fromShellCommand, isTrue);
    expect(f.hasGitRepo, isTrue);
    expect(f.changedLines, 14);
    expect(s.files[1].binary, isTrue);
    expect(s.files[1].hasGitRepo, isFalse);
    expect(s.githubTokenAvailable, isTrue);
    expect(s.ci.state, ReviewCiState.passing);
  });

  test('turnSummary noGit + notes surface the git-unavailable reason', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/review/turnSummary') {
        return {
          'files': [
            {'path': 'lib/a.dart', 'hash': 'abc', 'kind': 'text'},
          ],
          'noGit': true,
          'notes': ['Git is not available on this device: no git binary was found.'],
        };
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    c.read(reviewProvider(('t1', 's1')));
    for (var i = 0; i < 4; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final s = c.read(reviewProvider(('t1', 's1')));
    expect(s.loading, isFalse);
    expect(s.gitAvailable, isFalse);
    expect(s.notes, hasLength(1));
    expect(s.notes.single, contains('no git binary'));
  });

  test('turnNotFound marks the review not found', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/review/turnSummary') {
        throw Exception('fault.review.turnNotFound');
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    c.read(reviewProvider(('gone', null)));
    for (var i = 0; i < 4; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    expect(c.read(reviewProvider(('gone', null))).notFound, isTrue);
  });

  test('commit stays disabled until a clean secrets scan', () async {
    var secrets = <Map<String, Object?>>[
      {'path': 'a.dart', 'line': 3, 'kind': 'apiKey'}
    ];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/review/turnSummary') return {'files': const []};
      if (m == 'host/review/scanSecrets') return secrets;
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    final prov = reviewProvider(('t1', null));
    c.read(prov);
    await Future<void>.delayed(Duration.zero);
    expect(c.read(prov).canCommit, isFalse);
    await c.read(prov.notifier).scanSecrets();
    expect(c.read(prov).canCommit, isFalse); // hits found
    secrets = [];
    await c.read(prov.notifier).scanSecrets();
    expect(c.read(prov).canCommit, isTrue); // clean scan
  });

  test('ciStatus 304 keeps the previous state', () async {
    var polls = 0;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/review/turnSummary') return {'files': const []};
      if (m == 'host/review/ciStatus') {
        polls++;
        if (polls == 1) return {'state': 'failing', 'etag': 'e9'};
        return {'notModified': true};
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    final prov = reviewProvider(('t1', null));
    c.read(prov);
    for (var i = 0; i < 4; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    expect(c.read(prov).ci.state, ReviewCiState.failing);
    await c.read(prov.notifier).refreshCi();
    expect(c.read(prov).ci.state, ReviewCiState.failing); // 304 kept it
  });
}
