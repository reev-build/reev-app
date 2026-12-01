import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart' as fx;
import 'package:reev_git/reev_git.dart';

/// Records calls and answers from a per-method table.
class FakeRpc {
  final calls = <(String, Map<String, dynamic>)>[];
  final Map<String, Object?> responses;
  final Map<String, Object> errors;
  FakeRpc(this.responses, {this.errors = const {}});

  HostRpc get fn => (method, params) async {
        calls.add((method, params));
        final e = errors[method];
        if (e != null) throw e;
        return responses[method];
      };
}

Map<String, Object?> summaryJson({bool available = true, bool repo = true}) => {
      'workspacePath': '/w',
      'repoRoot': '/w',
      'workspaceInRepoPath': '.',
      'branchName': 'main',
      'trackingBranchName': 'origin/main',
      'headRefType': 'branch',
      'ahead': 2,
      'behind': 1,
      'isDirty': true,
      'isGitAvailable': available,
      'isRepository': repo,
    };

Map<String, Object?> changeJson(String path,
        {String kind = 'modified',
        String section = 'unstaged',
        bool untracked = false,
        bool staged = false}) =>
    {
      'path': path,
      'repoRelativePath': path,
      'workspaceRelativePath': path,
      'x': ' ',
      'y': 'M',
      'kind': kind,
      'section': section,
      'added': 3,
      'removed': 1,
      'isStaged': staged,
      'isUntracked': untracked,
      'isConflicted': false,
    };

void main() {
  group('RpcFileTreeSource', () {
    test('readDirectory maps entries, passes includeHidden and childDepth', () async {
      final rpc = FakeRpc({
        'host/file/readdir': [
          {'name': 'lib', 'path': '/w/lib', 'type': 'directory', 'isSymbolicLink': false},
          {'name': 'a.dart', 'path': '/w/a.dart', 'type': 'file', 'isSymbolicLink': true},
        ],
      });
      final nodes = await RpcFileTreeSource(rpc.fn, '/w').readDirectory('/w', 3);
      expect(rpc.calls.single.$1, 'host/file/readdir');
      expect(rpc.calls.single.$2, {'path': '/w', 'includeHidden': true});
      expect(nodes.length, 2);
      expect(nodes[0].type, fx.EntryType.directory);
      expect(nodes[0].depth, 3);
      expect(nodes[1].type, fx.EntryType.file);
      expect(nodes[1].isSymbolicLink, isTrue);
      expect(nodes[1].name, 'a.dart');
    });

    test('gitStatus unavailable when git is missing or not a repo', () async {
      for (final s in [
        summaryJson(available: false),
        summaryJson(repo: false),
      ]) {
        final rpc = FakeRpc({'host/git/getRepositorySummary': s});
        final snap = await RpcFileTreeSource(rpc.fn, '/w').gitStatus();
        expect(snap.available, isFalse);
        expect(snap.changes, isEmpty);
        // No getChanges calls when the repo check fails.
        expect(rpc.calls.map((c) => c.$1), ['host/git/getRepositorySummary']);
      }
    });

    test('gitStatus merges unstaged and staged changes and maps kinds', () async {
      final rpc = FakeRpc({
        'host/git/getRepositorySummary': summaryJson(),
        'host/git/getChanges': [
          changeJson('/w/a.dart', kind: 'added', untracked: true, section: 'untracked'),
          changeJson('/w/b.dart', kind: 'renamed', staged: true, section: 'staged'),
        ],
      });
      final snap = await RpcFileTreeSource(rpc.fn, '/w').gitStatus();
      expect(snap.available, isTrue);
      expect(snap.changes.length, 4); // stub answers both calls with the same list
      final first = snap.changes.first;
      expect(first.kind, fx.GitStatus.added);
      expect(first.isUntracked, isTrue);
      expect(first.section, 'untracked');
      expect(snap.changes[1].kind, fx.GitStatus.renamed);
      final sources = rpc.calls
          .where((c) => c.$1 == 'host/git/getChanges')
          .map((c) => c.$2['sourceId']);
      expect(sources, ['unstaged', 'staged']);
    });
  });

  group('RpcGitService', () {
    test('refresh decodes summary, identity, changes and comparison', () async {
      final rpc = FakeRpc({
        'host/git/refresh': {
          'summary': summaryJson(),
          'identity': {'userName': 'Ahmed', 'userEmail': 'a@b.c'},
          'unstagedChanges': [changeJson('/w/u.dart')],
          'stagedChanges': [changeJson('/w/s.dart', section: 'staged', staged: true)],
          'branchComparison': {
            'baseRef': 'main',
            'headRef': 'feature',
            'comparisonLabel': 'main...feature',
            'changes': [changeJson('/w/c.dart', kind: 'deleted', section: 'branch')],
          },
        },
      });
      final r = await RpcGitService(rpc.fn)
          .refresh('/w', includeIdentity: true, includeBranchComparison: true);
      expect(rpc.calls.single.$2['includeIdentity'], true);
      expect(r.summary.branchName, 'main');
      expect(r.summary.ahead, 2);
      expect(r.identity!.userName, 'Ahmed');
      expect(r.unstagedChanges.single.kind, GitChangeKind.modified);
      expect(r.stagedChanges.single.section, GitChangeSectionId.staged);
      expect(r.branchComparison!.changes.single.kind, GitChangeKind.deleted);
      expect(r.branchComparison!.changes.single.section, GitChangeSectionId.branch);
    });

    test('getChanges maps sourceId enum to the wire name', () async {
      final rpc = FakeRpc({'host/git/getChanges': []});
      await RpcGitService(rpc.fn).getChanges('/w', GitChangeSourceId.staged);
      expect(rpc.calls.single.$2, {'workspacePath': '/w', 'sourceId': 'staged'});
    });

    test('getDiff maps availability and optional fields', () async {
      final rpc = FakeRpc({
        'host/git/getDiff': {
          'path': '/w/a.dart',
          'availability': 'patch',
          'patch': '@@ -1 +1 @@',
          'beforeContent': 'a',
          'afterContent': 'b',
          'summary': '1 changed',
        },
      });
      final d = await RpcGitService(rpc.fn).getDiff('/w', '/w/a.dart', GitChangeSourceId.unstaged);
      expect(d.availability, GitDiffAvailability.patch);
      expect(d.patch, '@@ -1 +1 @@');
      final rpc2 = FakeRpc({
        'host/git/getDiff': {'path': '/w/img.png', 'availability': 'binary'},
      });
      final d2 = await RpcGitService(rpc2.fn).getDiff('/w', '/w/img.png', GitChangeSourceId.unstaged);
      expect(d2.availability, GitDiffAvailability.binary);
      expect(d2.patch, isNull);
    });

    test('getLocalBranches decodes the branch list', () async {
      final rpc = FakeRpc({
        'host/git/getLocalBranches': {
          'headRefType': 'branch',
          'currentBranchName': 'main',
          'branches': [
            {'name': 'main', 'isCurrent': true, 'upstreamName': 'origin/main', 'commitHash': 'abc', 'commitTimestampMs': 7},
            {'name': 'dev', 'isCurrent': false},
          ],
        },
      });
      final r = await RpcGitService(rpc.fn).getLocalBranches('/w');
      expect(r.currentBranchName, 'main');
      expect(r.branches.length, 2);
      expect(r.branches[0].isCurrent, isTrue);
      expect(r.branches[0].commitTimestampMs, 7);
      expect(r.branches[1].upstreamName, isNull);
    });

    test('branch mutation decodes kebab-case issue codes', () async {
      final rpc = FakeRpc({
        'host/git/switchBranch': {
          'ok': false,
          'action': 'switch',
          'branchName': 'dev',
          'didChange': false,
          'created': false,
          'summary': summaryJson(),
          'issues': [
            {'code': 'tracked-changes-would-be-overwritten', 'message': 'nope', 'paths': ['/w/a.dart']},
            {'code': 'branch-in-other-worktree', 'message': 'busy'},
            {'code': 'something-new', 'message': '?'},
          ],
        },
      });
      final r = await RpcGitService(rpc.fn).switchBranch('/w', 'dev');
      expect(r.ok, isFalse);
      expect(r.action, GitBranchMutationAction.switchBranch);
      expect(r.issues[0].code, GitBranchMutationIssueCode.trackedChangesWouldBeOverwritten);
      expect(r.issues[0].paths, ['/w/a.dart']);
      expect(r.issues[1].code, GitBranchMutationIssueCode.branchInOtherWorktree);
      expect(r.issues[2].code, GitBranchMutationIssueCode.unknown);

      final rpc2 = FakeRpc({
        'host/git/createBranchAndSwitch': {
          'ok': true,
          'action': 'create-and-switch',
          'branchName': 'feat',
          'didChange': true,
          'created': true,
          'summary': summaryJson(),
          'issues': [],
        },
      });
      final r2 = await RpcGitService(rpc2.fn).createBranchAndSwitch('/w', 'feat');
      expect(r2.action, GitBranchMutationAction.createAndSwitch);
      expect(r2.created, isTrue);
    });

    test('stagePaths, commit and push send the right payloads', () async {
      final rpc = FakeRpc({
        'host/git/stagePaths': null,
        'host/git/commit': {'commitHash': 'deadbeef', 'summary': summaryJson()},
        'host/git/push': {
          'branchName': 'main',
          'trackingBranchName': 'origin/main',
          'remoteName': 'origin',
          'setUpstream': true,
          'summary': 'pushed',
        },
      });
      final g = RpcGitService(rpc.fn);
      await g.stagePaths('/w', ['/w/a.dart']);
      expect(rpc.calls[0].$2, {'workspacePath': '/w', 'paths': ['/w/a.dart']});
      final c = await g.commit('/w', message: 'msg', paths: ['/w/a.dart']);
      expect(c.commitHash, 'deadbeef');
      expect(rpc.calls[1].$2['stagedOnly'], false);
      final p = await g.push('/w');
      expect(p.setUpstream, isTrue);
      expect(p.remoteName, 'origin');
    });

    test('getCommitGraph decodes commits, parents and ref kinds', () async {
      final rpc = FakeRpc({
        'host/git/getCommitGraph': {
          'hasMore': true,
          'commits': [
            {
              'hash': 'abc',
              'parents': ['p1', 'p2'],
              'refs': [
                {'name': 'main', 'kind': 'branch'},
                {'name': 'origin/main', 'kind': 'remote'},
                {'name': 'v1', 'kind': 'tag'},
                {'name': 'HEAD', 'kind': 'head'},
              ],
              'subject': 'subject',
              'authorName': 'Ahmed',
              'authoredAtMs': 42,
            },
          ],
        },
      });
      final g = await RpcGitService(rpc.fn).getCommitGraph('/w', maxCount: 10, skip: 5);
      expect(rpc.calls.single.$2, {'workspacePath': '/w', 'maxCount': 10, 'skip': 5});
      expect(g.hasMore, isTrue);
      final c = g.commits.single;
      expect(c.parents, ['p1', 'p2']);
      expect(c.refs.map((r) => r.kind), [
        GitCommitGraphRefKind.branch,
        GitCommitGraphRefKind.remote,
        GitCommitGraphRefKind.tag,
        GitCommitGraphRefKind.head,
      ]);
      expect(c.authoredAtMs, 42);
    });

    test('generateCommitMessage is surfaced as unavailable', () {
      expect(() => RpcGitService(FakeRpc({}).fn).generateCommitMessage('/w'),
          throwsUnsupportedError);
    });

    test('RPC errors propagate to the caller', () async {
      final rpc = FakeRpc({}, errors: {'host/git/refresh': StateError('fault.git.failed')});
      expect(() => RpcGitService(rpc.fn).refresh('/w'), throwsStateError);
    });
  });
}
