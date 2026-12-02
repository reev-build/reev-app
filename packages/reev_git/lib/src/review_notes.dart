import 'package:material_ui/material_ui.dart';

/// One review note attached to a diff line (or a file when [lineNumber] is
/// null). Read-only API: notes live in memory only; a later sync layer can
/// push them to a backend without changing call sites.
class GitReviewNote {
  const GitReviewNote({
    required this.id,
    required this.path,
    required this.body,
    this.lineNumber,
    this.lineContent,
    required this.createdAtMs,
  });

  final int id;
  final String path;
  final String body;

  /// 1-based line number within the rendered diff rows, when known.
  final int? lineNumber;
  final String? lineContent;
  final int createdAtMs;
}

/// In-memory store for review notes written while reading a diff. Deliberate
/// sketch scope: no persistence and no backend; [notes] is the read API.
class GitReviewNotesController extends ChangeNotifier {
  final _notes = <GitReviewNote>[];
  var _nextId = 1;

  List<GitReviewNote> get notes => List.unmodifiable(_notes);

  List<GitReviewNote> forPath(String path) =>
      _notes.where((n) => n.path == path).toList(growable: false);

  GitReviewNote add({
    required String path,
    required String body,
    int? lineNumber,
    String? lineContent,
  }) {
    final n = GitReviewNote(
      id: _nextId++,
      path: path,
      body: body,
      lineNumber: lineNumber,
      lineContent: lineContent,
      createdAtMs: DateTime.now().millisecondsSinceEpoch,
    );
    _notes.add(n);
    notifyListeners();
    return n;
  }

  void remove(int id) {
    _notes.removeWhere((n) => n.id == id);
    notifyListeners();
  }

  void clear() {
    _notes.clear();
    notifyListeners();
  }
}
