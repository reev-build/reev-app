/// Family argument for every workspace-scoped provider (rule 6). Value
/// equality means switching workspace disposes the old instance, which
/// replaces the web `loadedWorkspaceKey` race guards.
class WorkspaceKey {
  const WorkspaceKey(this.path, {this.identity = '', this.authority = 'local'});
  final String path;
  final String identity;
  final String authority;

  @override
  bool operator ==(Object o) =>
      o is WorkspaceKey &&
      o.path == path &&
      o.identity == identity &&
      o.authority == authority;
  @override
  int get hashCode => Object.hash(path, identity, authority);
  @override
  String toString() => 'WorkspaceKey($path|$identity|$authority)';
}
