enum DiffLineKind { context, added, removed }

class DiffLine {
  const DiffLine(this.kind, this.content, {this.oldNumber, this.newNumber});
  final DiffLineKind kind;
  final String content;
  final int? oldNumber;
  final int? newNumber;

  /// The single number shown in the gutter (unified, one column): the old
  /// number for removed lines, the new number otherwise.
  int? get displayNumber => kind == DiffLineKind.removed ? oldNumber : newNumber;
}

class DiffHunk {
  const DiffHunk({
    required this.oldStart,
    required this.oldCount,
    required this.newStart,
    required this.newCount,
    required this.lines,
    this.section = '',
  });
  final int oldStart;
  final int oldCount;
  final int newStart;
  final int newCount;
  final String section;
  final List<DiffLine> lines;
}

class DiffFile {
  const DiffFile({this.oldPath, this.newPath, required this.hunks});
  final String? oldPath;
  final String? newPath;
  final List<DiffHunk> hunks;
  String? get path => newPath ?? oldPath;
}
