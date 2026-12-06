import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

import 'host_services.dart';

/// One file's blame, as a side-pane tab.
///
/// The states are the package's: a failed read renders as a destructive notice
/// carrying the service's message (never as an empty file), loading is a
/// spinner, an empty file says it has no lines, and a long file says it was
/// cut rather than silently stopping.
class BlamePane extends ConsumerStatefulWidget {
  const BlamePane({
    super.key,
    required this.workspacePath,
    required this.path,
    required this.service,
    this.onOpenCommit,
  });

  final String workspacePath;
  final String path;
  final GitBlameService service;

  /// Opens a commit's detail. Null leaves the headers inert.
  final void Function(String hash)? onOpenCommit;

  @override
  ConsumerState<BlamePane> createState() => _BlamePaneState();
}

class _BlamePaneState extends ConsumerState<BlamePane> {
  GitBlameController? _controller;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final c = _controller;
    if (c == null) {
      _controller = GitBlameController(
        service: widget.service,
        workspacePath: widget.workspacePath,
        strings: GitStrings.of(context),
      );
      _controller!.load(widget.path);
    } else {
      c.strings = GitStrings.of(context);
    }
  }

  @override
  void dispose() {
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = _controller;
    if (c == null) return const SizedBox.shrink();
    return ColoredBox(
      color: context.colors.background,
      child: GitBlameView(
        controller: c,
        strings: GitStrings.of(context),
        onOpenCommit: widget.onOpenCommit,
      ),
    );
  }
}

/// [GitBlameService] over the hub `git` channel. Contract: `blame
/// {workspacePath, path, rev?}` returning one entry per line, 1-based, from
/// `git blame --porcelain` (backend `services/git_blame_worktree.rs`).
GitBlameService blameService(HostRpc rpc) =>
    GitBlameChannelService((method, params) => rpc('host/git/$method', params));

/// Stands in when the hub is not connected: the pane shows the failure instead
/// of pretending the file has no history.
class UnimplementedBlameService implements GitBlameService {
  const UnimplementedBlameService();

  @override
  Future<List<GitBlameLine>> blame(
    String workspacePath,
    String path, {
    String? rev,
  }) => Future<List<GitBlameLine>>.error(
    UnimplementedError('the git channel is not connected'),
  );
}
