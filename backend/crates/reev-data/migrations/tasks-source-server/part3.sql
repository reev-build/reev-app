
      CREATE TABLE workspace_migration_ledger_v2 (
        migration_id TEXT PRIMARY KEY,
        path TEXT NOT NULL,
        canonical_key TEXT NOT NULL,
        variant_keys_json TEXT NOT NULL,
        status TEXT NOT NULL CHECK(status IN ('running', 'completed', 'failed', 'abandoned')),
        phase TEXT CHECK(phase IN ('preflight', 'backups-created', 'task-db-merged', 'session-db-merged', 'config-dirs-merged', 'alias-published', 'completed')),
        task_backup_path TEXT NOT NULL,
        session_backup_path TEXT,
        error TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        abandoned_at INTEGER,
        abandoned_trigger TEXT,
        abandoned_activity_json TEXT,
        session_db_generation TEXT
      );
      CREATE TABLE workspace_migration_conflicts_v2 (
        migration_id TEXT NOT NULL,
        path TEXT NOT NULL,
        conflict_kind TEXT NOT NULL CHECK(conflict_kind IN ('task-identity', 'config-file')),
        conflict_key TEXT NOT NULL,
        task_id TEXT,
        relative_path TEXT,
        source_key TEXT NOT NULL,
        canonical_key TEXT NOT NULL,
        reason TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (migration_id, conflict_kind, conflict_key, source_key)
      );
    