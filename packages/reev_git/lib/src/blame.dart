import 'package:flutter/foundation.dart';

import 'controllers.dart';
import 'strings.dart';

/// One blamed line, as the git channel's blame call returns it.
class GitBlameLine {
  const GitBlameLine({
    required this.line,
    required this.hash,
    required this.author,
    required this.text,
    this.authoredAtMs,
    this.summary = '',
    this.boundary = false,
  });

  /// 1-based line number in the file.
  final int line;
  final String hash;
  final String author;
  final String text;
  final int? authoredAtMs;
  final String summary;

  /// Root commit of the shown history (git's `^` boundary).
  final bool boundary;
  bool get uncommitted => RegExp(r'^0+$').hasMatch(hash);
}

/// Consecutive lines of one commit, shown under one header. Long runs are cut
/// into chunks so the list stays lazy.
class GitBlameGroup {
  const GitBlameGroup({
    required this.hash,
    required this.author,
    required this.summary,
    required this.startLine,
    required this.lines,
    this.authoredAtMs,
    this.uncommitted = false,
    this.continued = false,
  });
  final String hash;
  final String author;
  final String summary;
  final int startLine;
  final List<String> lines;
  final int? authoredAtMs;
  final bool uncommitted;

  /// A later chunk of a long run: header is shown compact.
  final bool continued;
}

List<GitBlameGroup> groupBlame(List<GitBlameLine> lines, {int maxChunk = 60}) {
  final out = <GitBlameGroup>[];
  var i = 0;
  while (i < lines.length) {
    final first = lines[i];
    var j = i;
    while (j < lines.length && lines[j].hash == first.hash) {
      j++;
    }
    for (var k = i; k < j; k += maxChunk) {
      final end = k + maxChunk < j ? k + maxChunk : j;
      out.add(
        GitBlameGroup(
          hash: first.hash,
          author: first.author,
          summary: first.summary,
          authoredAtMs: first.authoredAtMs,
          startLine: lines[k].line,
          lines: [for (var n = k; n < end; n++) lines[n].text],
          uncommitted: first.uncommitted,
          continued: k > i,
        ),
      );
    }
    i = j;
  }
  return out;
}

abstract interface class GitBlameService {
  /// `git blame --porcelain` of [path] at [rev] (working tree when null).
  Future<List<GitBlameLine>> blame(
    String workspacePath,
    String path, {
    String? rev,
  });
}

class GitBlameController extends ChangeNotifier {
  GitBlameController({
    required this.service,
    required this.workspacePath,
    required this.strings,
    this.maxLines = 5000,
  });
  final GitBlameService service;
  final String workspacePath;
  GitStrings strings;

  /// Files longer than this are cut (the UI says so).
  final int maxLines;

  bool loading = false;
  bool truncated = false;
  String? errorMessage;
  String? path;
  List<GitBlameGroup> groups = const [];
  bool _disposed = false;

  Future<void> load(String path, {String? rev}) async {
    this.path = path;
    loading = true;
    errorMessage = null;
    truncated = false;
    _notify();
    try {
      var lines = await service.blame(workspacePath, path, rev: rev);
      if (lines.length > maxLines) {
        lines = lines.sublist(0, maxLines);
        truncated = true;
      }
      groups = groupBlame(lines);
    } catch (e) {
      groups = const [];
      errorMessage = strings.t('git.blame.error', {
        'error': gitErrorMessage(e),
      });
    } finally {
      loading = false;
      _notify();
    }
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
