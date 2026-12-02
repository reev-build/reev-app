
        CREATE INDEX IF NOT EXISTS idx_workspace_migration_ledger_status_path
        ON workspace_migration_ledger(status, path);
      