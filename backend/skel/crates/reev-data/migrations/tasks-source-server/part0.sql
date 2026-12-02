
  SELECT path, canonical_key, created_at, updated_at FROM workspace_alias WHERE 0;
  SELECT migration_id, path, canonical_key, variant_keys_json, status, phase,
    task_backup_path, session_backup_path, error, created_at, updated_at,
    abandoned_at, abandoned_trigger, abandoned_activity_json, session_db_generation
    FROM workspace_migration_ledger WHERE 0;
  SELECT migration_id, path, conflict_kind, conflict_key, task_id, relative_path,
    source_key, canonical_key, reason, created_at FROM workspace_migration_conflicts WHERE 0;
