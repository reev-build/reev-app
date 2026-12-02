ALTER TABLE tasks ADD COLUMN archived_at INTEGER;
CREATE INDEX idx_tasks_archive_scan ON tasks(host_id, archived, pinned, cli_updated_at) WHERE deleted=0 AND coalesce(cli_deleted,0)=0;
CREATE INDEX idx_tasks_list_pinned ON tasks(workspace_key, pinned, cli_updated_at DESC) WHERE deleted=0 AND coalesce(cli_deleted,0)=0;
CREATE INDEX idx_tasks_list_archived ON tasks(workspace_key, archived, cli_updated_at DESC) WHERE deleted=0 AND coalesce(cli_deleted,0)=0;
CREATE INDEX idx_tasks_auto_delete ON tasks(host_id, cli_updated_at) WHERE archived=1 AND deleted=0 AND pinned=0;
