
      ALTER TABLE workspace_migration_ledger_v2 RENAME TO workspace_migration_ledger;
      ALTER TABLE workspace_migration_conflicts_v2 RENAME TO workspace_migration_conflicts;
      CREATE INDEX idx_workspace_migration_ledger_status_path
      ON workspace_migration_ledger(status, path);
    