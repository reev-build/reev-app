/// The project tree over the app's host RPC: read it, remove a project, restore one.
///
/// The three calls are the `project` channel's own methods (`reev-services/src/project.rs::call`),
/// positional-argument style because that is how the channel dispatches:
///   - `readTree {includeDeleted:true}` -> `{projects, tasks}`. The task list is what the session
///     counts come from, so it is not optional here.
///   - `deleteProject [projectId]` -> the repository's soft delete (`deleted=1, deleted_at`). The
///     project's sessions are not touched.
///   - `saveProject [{restoreProjectId, roots}]` -> undeletes the project. The roots are sent back
///     exactly as the tree returned them, because the repository refuses a restore whose roots do
///     not match the ones the project had (`project.restore-roots-mismatch`) - and because the route
///     checks that each root is still a directory, a restore of a project whose folder is gone is
///     refused with `project.directory-required`. Both are reported, not papered over.
library;

import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';

const _readTree = 'host/project/readTree';
const _deleteProject = 'host/project/deleteProject';
const _saveProject = 'host/project/saveProject';

class HubProjectManagementWire implements ProjectManagementWire {
  HubProjectManagementWire(this._rpc);

  final HostRpc _rpc;

  @override
  Future<ProjectTreeSnapshot> read() async {
    Object? res;
    try {
      res = await _rpc(_readTree, const {
        'args': [
          {'includeDeleted': true},
        ],
      });
    } on Object catch (e) {
      throw ProjectsUnavailable('$e');
    }
    final snapshot = parseProjectTree(res);
    if (snapshot == null) {
      // An answer that is not a tree is not an empty tree. Saying "no projects" here would be a
      // claim about the person's data that this read never made.
      throw const ProjectsUnavailable('readTree answered no tree');
    }
    return snapshot;
  }

  @override
  Future<void> remove(String projectId) async {
    try {
      await _rpc(_deleteProject, {
        'args': [projectId],
      });
    } on Object catch (e) {
      throw ProjectRemoveFailed('$e');
    }
  }

  @override
  Future<void> restore(ManagedProject project) async {
    try {
      await _rpc(_saveProject, {
        'args': [
          {'restoreProjectId': project.id, 'roots': project.roots},
        ],
      });
    } on Object catch (e) {
      throw ProjectRestoreFailed('$e');
    }
  }
}
