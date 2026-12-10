/// Projects: what the management screen reads, and the two changes it makes.
///
/// Everything here comes from one `readTree {includeDeleted:true}` answer
/// (`reev-data/src/projects.rs::read_tree`): the projects, the soft-deleted ones, and the task list
/// the session counts are derived from. Nothing is cached between reads, and that is deliberate -
/// the confirm dialog shows a count the person just asked for, so a row rendered ten minutes ago
/// cannot put a number in front of a click that removes a different number of sessions.
///
/// Three facts this file keeps straight, each of which was a wrong screen waiting to happen:
///   - a project's sessions are its tasks, counted from the tree's task list by `projectId`. The
///     project row itself carries no count, and `projects.rs` never computes one, so a screen that
///     showed a number from anywhere else would be showing a number nobody computed.
///   - `lastActiveAt` is the newest `updatedAt` among those tasks. A project with no tasks has no
///     last-active time at all, and null is not zero: "never" and "1970" are different claims.
///   - removal is a soft delete (`deleted=1, deleted_at`), and restore is `saveProject` with
///     `restoreProjectId`. The repository refuses a restore whose roots do not exactly match the
///     roots the project had, so [ManagedProject.roots] travels with the row and is sent back
///     unchanged. Rebuilding the roots from the current folder list would be a guess, and the
///     repository would answer `project.restore-roots-mismatch` to it.
library;

/// One project as the management screen shows it.
class ManagedProject {
  const ManagedProject({
    required this.id,
    required this.name,
    required this.roots,
    required this.sessions,
    required this.lastActiveAt,
    required this.createdAt,
    required this.pinned,
    required this.deleted,
  });

  final String id;
  final String name;

  /// Absolute root paths, primary first: the repository orders roots by position and marks one
  /// primary, so this list is already in the order the project itself uses.
  final List<String> roots;

  /// Sessions the tree's task list attributes to this project. Archived sessions count: they are
  /// still sessions the project owns, and the reference counts them too.
  final int sessions;

  /// Newest `updatedAt` among those sessions, epoch milliseconds. Null when the project has none.
  final int? lastActiveAt;

  final int createdAt;
  final bool pinned;

  /// True for a project in the removed list. The tree carries both kinds, and the screen splits
  /// them, so a row can never be drawn as active and removed at once.
  final bool deleted;

  String? get primaryRoot => roots.isEmpty ? null : roots.first;
}

/// One read of the tree, split the way the screen draws it.
class ProjectTreeSnapshot {
  const ProjectTreeSnapshot({required this.projects, required this.removed});

  /// Projects that are not deleted, in the repository's order (position, then id).
  final List<ManagedProject> projects;

  /// Soft-deleted projects, newest removal first.
  final List<ManagedProject> removed;

  ManagedProject? byId(String id) {
    for (final p in projects) {
      if (p.id == id) return p;
    }
    return null;
  }
}

/// A read that did not produce a tree. Never an empty tree: an empty list is a claim that there are
/// no projects, and a failed read is not that claim.
class ProjectsUnavailable implements Exception {
  const ProjectsUnavailable([this.reason = '']);
  final String reason;
  @override
  String toString() => reason.isEmpty ? 'ProjectsUnavailable' : 'ProjectsUnavailable: $reason';
}

/// A removal the repository refused. [code] is the rule it answered with (`project.not-found`,
/// `project.cross-host-move`, ...), when it sent one.
class ProjectRemoveFailed implements Exception {
  const ProjectRemoveFailed([this.code]);
  final String? code;
}

/// A restore the repository refused. `project.restore-roots-mismatch` means the roots sent back were
/// not the ones the project had, which is the failure this wire exists to avoid.
class ProjectRestoreFailed implements Exception {
  const ProjectRestoreFailed([this.code]);
  final String? code;
}

abstract class ProjectManagementWire {
  /// Read the whole tree, deleted projects included.
  Future<ProjectTreeSnapshot> read();

  /// Soft-delete one project. Its sessions keep their files.
  Future<void> remove(String projectId);

  /// Undo a removal: restore [project] with the exact roots it had.
  Future<void> restore(ManagedProject project);
}

/// How the list is ordered. The reference's three orders, and its tie-break: by name, then by id.
enum ProjectSort { lastActive, name, sessions }

/// Parse a `readTree` answer. Returns null when the answer is not a tree at all, so the caller
/// reports a failed read rather than an empty one.
ProjectTreeSnapshot? parseProjectTree(Object? json) {
  if (json is! Map) return null;
  final rawProjects = json['projects'];
  final rawTasks = json['tasks'];
  if (rawProjects is! List || rawTasks is! List) return null;

  final sessions = <String, int>{};
  final lastActive = <String, int>{};
  for (final t in rawTasks) {
    if (t is! Map) continue;
    final id = t['projectId'];
    if (id is! String || id.isEmpty) continue;
    sessions[id] = (sessions[id] ?? 0) + 1;
    final updated = t['updatedAt'];
    if (updated is num) {
      final at = updated.toInt();
      final prev = lastActive[id];
      if (prev == null || at > prev) lastActive[id] = at;
    }
  }

  final active = <ManagedProject>[];
  final removed = <ManagedProject>[];
  for (final p in rawProjects) {
    if (p is! Map) continue;
    final id = p['id'];
    if (id is! String || id.isEmpty) continue;
    final roots = <String>[];
    final rawRoots = p['roots'];
    if (rawRoots is List) {
      for (final r in rawRoots) {
        if (r is Map) {
          final path = r['rootPath'];
          if (path is String && path.isNotEmpty) roots.add(path);
        } else if (r is String && r.isNotEmpty) {
          roots.add(r);
        }
      }
    }
    final row = ManagedProject(
      id: id,
      name: p['name'] is String && (p['name'] as String).isNotEmpty
          ? p['name'] as String
          : (roots.isEmpty ? id : roots.first),
      roots: roots,
      sessions: sessions[id] ?? 0,
      lastActiveAt: lastActive[id],
      createdAt: p['createdAt'] is num ? (p['createdAt'] as num).toInt() : 0,
      pinned: p['pinned'] == true,
      deleted: p['deleted'] == true,
    );
    (row.deleted ? removed : active).add(row);
  }
  removed.sort((a, b) => b.createdAt.compareTo(a.createdAt));
  return ProjectTreeSnapshot(projects: active, removed: removed);
}

/// Filter and order the rows the way the reference does
/// (`project-management-view.ts::selectProjectManagementRows`): the query is matched
/// case-insensitively against the name and every root path, and every order falls back to name,
/// then id, so two rows that tie never swap places between renders.
List<ManagedProject> selectProjects(
  List<ManagedProject> rows, {
  String query = '',
  ProjectSort sort = ProjectSort.lastActive,
}) {
  final q = query.trim().toLowerCase();
  final out = [
    for (final row in rows)
      if (q.isEmpty ||
          row.name.toLowerCase().contains(q) ||
          row.roots.any((r) => r.toLowerCase().contains(q)))
        row,
  ];
  int byName(ManagedProject a, ManagedProject b) {
    final c = a.name.toLowerCase().compareTo(b.name.toLowerCase());
    return c != 0 ? c : a.id.compareTo(b.id);
  }

  out.sort((a, b) {
    switch (sort) {
      case ProjectSort.sessions:
        final c = b.sessions.compareTo(a.sessions);
        return c != 0 ? c : byName(a, b);
      case ProjectSort.lastActive:
        final c = (b.lastActiveAt ?? -1).compareTo(a.lastActiveAt ?? -1);
        return c != 0 ? c : byName(a, b);
      case ProjectSort.name:
        return byName(a, b);
    }
  });
  return out;
}
