//! Database migrations for Opifex v2.0.0.
//! Migrations are additive — no data is dropped. The one exception is a guarded
//! rebuild of `agent_grants` in `widen_agent_grant_kinds`, because SQLite cannot
//! alter a CHECK constraint and its copy keeps every existing row.
//! Applied via `run_migrations` in the Tauri `db.rs`.

use rusqlite::Connection;

/// Run all additive migrations for v2.0.0.
/// Safe to call repeatedly — each statement uses IF NOT EXISTS / ALTER ... ADD COLUMN IF NOT EXISTS pattern.
pub fn run_v2_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        r#"
        -- Block definitions (reusable block templates, incl. user-authored)
        CREATE TABLE IF NOT EXISTS block_definitions (
            id TEXT NOT NULL,
            version INTEGER NOT NULL,
            name TEXT NOT NULL,
            description TEXT,
            category TEXT NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('trigger','llm','agent','tool','control','output','utility','subgraph')),
            origin TEXT NOT NULL CHECK (origin IN ('user','imported')),
            spec_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (id, version)
        );

        -- Agent block graphs (canonical agent form, replaces/augments spec_json)
        CREATE TABLE IF NOT EXISTS agent_graphs (
            id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL REFERENCES agents(id),
            name TEXT NOT NULL,
            schema_version INTEGER NOT NULL,
            graph_json TEXT NOT NULL,
            graph_hash TEXT NOT NULL,
            is_default INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        -- Graph snapshots (auto/manual/pre-migration/pre-ai-edit)
        CREATE TABLE IF NOT EXISTS graph_snapshots (
            id TEXT PRIMARY KEY,
            graph_id TEXT NOT NULL REFERENCES agent_graphs(id),
            kind TEXT NOT NULL CHECK (kind IN ('auto','manual','pre-migration','pre-ai-edit')),
            label TEXT,
            graph_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        -- Validation runs (audit trail of logic checks)
        CREATE TABLE IF NOT EXISTS validation_runs (
            id TEXT PRIMARY KEY,
            graph_id TEXT NOT NULL REFERENCES agent_graphs(id),
            graph_hash TEXT NOT NULL,
            status TEXT NOT NULL,
            error_count INTEGER NOT NULL DEFAULT 0,
            warning_count INTEGER NOT NULL DEFAULT 0,
            errors_json TEXT NOT NULL,
            duration_ms INTEGER NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        -- Runs (per-node execution history)
        CREATE TABLE IF NOT EXISTS runs (
            id TEXT PRIMARY KEY,
            graph_id TEXT NOT NULL REFERENCES agent_graphs(id),
            graph_hash TEXT NOT NULL,
            mode TEXT NOT NULL CHECK (mode IN ('live','mock')),
            scope_json TEXT NOT NULL,
            trigger_json TEXT,
            status TEXT NOT NULL CHECK (status IN ('running','succeeded','failed','cancelled')),
            error_json TEXT,
            started_at TEXT NOT NULL,
            ended_at TEXT
        );

        -- Node runs (individual node execution within a run)
        CREATE TABLE IF NOT EXISTS node_runs (
            id TEXT PRIMARY KEY,
            run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
            parent_node_run_id TEXT,
            node_path TEXT NOT NULL,
            attempt INTEGER NOT NULL DEFAULT 1,
            status TEXT NOT NULL CHECK (status IN ('queued','running','succeeded','failed','skipped','cancelled')),
            input_json TEXT,
            output_json TEXT,
            error_json TEXT,
            truncated INTEGER NOT NULL DEFAULT 0,
            tokens_in INTEGER,
            tokens_out INTEGER,
            started_at TEXT,
            ended_at TEXT
        );

        -- Pinned data (user-pinned node outputs for iterative development)
        -- Owned by the agent: the canvas graph is session-only, so there is no
        -- agent_graphs row for a pin to point at.
        CREATE TABLE IF NOT EXISTS pinned_data (
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            node_id TEXT NOT NULL,
            port_id TEXT NOT NULL,
            value_json TEXT NOT NULL,
            source_node_run_id TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (agent_id, node_id, port_id)
        );

        -- Agent grants (capability grants, e.g. network access)
        CREATE TABLE IF NOT EXISTS agent_grants (
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            kind TEXT NOT NULL CHECK (kind IN ('network','connector')),
            value TEXT NOT NULL,
            granted_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (agent_id, kind, value)
        );

        -- Model capabilities (probed tier per provider/model)
        CREATE TABLE IF NOT EXISTS model_capabilities (
            provider TEXT NOT NULL,
            model TEXT NOT NULL,
            probe_json TEXT NOT NULL,
            tier INTEGER NOT NULL,
            probed_at TEXT NOT NULL,
            PRIMARY KEY (provider, model)
        );

        -- Add default_graph_id to agents (additive, nullable)
        "#,
    )?;

    // Add default_graph_id only if not already present (SQLite lacks ADD COLUMN IF NOT EXISTS)
    {
        let has_column: bool = conn
            .prepare("SELECT 1 FROM pragma_table_info('agents') WHERE name='default_graph_id'")
            .and_then(|mut stmt| {
                stmt.query_row([], |row| row.get::<_, i64>(0).map(|c: i64| c > 0))
            })
            .unwrap_or(false);
        if !has_column {
            conn.execute("ALTER TABLE agents ADD COLUMN default_graph_id TEXT", [])?;
        }
    }

    run_v2_1_migrations(conn)?;

    Ok(())
}

/// Follow-up migrations for agent attachments.
///
/// `skills`, `knowledge_sources` and `triggers` had Tauri commands and inspector
/// screens but no tables, so every create/list call failed at runtime. Connectors
/// are not part of this: they are stored as `block_definitions` rows with
/// `kind = 'tool'` and granted through `agent_grants`.
pub fn run_v2_1_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        r#"
        -- Skills (named instruction sets attached to an agent)
        CREATE TABLE IF NOT EXISTS skills (
            id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            description TEXT,
            kind TEXT NOT NULL,
            ai_editing_enabled INTEGER NOT NULL DEFAULT 0,
            instructions TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_skills_agent ON skills(agent_id);

        -- Knowledge sources (grounding providers, with a JSON list of source ids)
        CREATE TABLE IF NOT EXISTS knowledge_sources (
            id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            provider TEXT NOT NULL,
            source_ids TEXT NOT NULL DEFAULT '[]',
            citations_enabled INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_knowledge_sources_agent ON knowledge_sources(agent_id);

        -- Triggers (how an agent starts, optionally AI-managed)
        CREATE TABLE IF NOT EXISTS triggers (
            id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            kind TEXT NOT NULL,
            config TEXT NOT NULL DEFAULT '{}',
            ai_managed INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_triggers_agent ON triggers(agent_id);
        "#,
    )?;

    widen_agent_grant_kinds(conn)?;
    rename_pinned_data_owner(conn)?;

    Ok(())
}

/// `agent_grants` was created with `CHECK (kind IN ('network'))`, but
/// `grant_connector` stores grants as `kind = 'connector'`, so every connector
/// grant failed the constraint. SQLite cannot change a CHECK in place: databases
/// created before this fix get their table rebuilt once, copying their rows.
fn widen_agent_grant_kinds(conn: &Connection) -> Result<(), rusqlite::Error> {
    let table_sql: Option<String> = conn
        .prepare("SELECT sql FROM sqlite_master WHERE type='table' AND name='agent_grants'")
        .and_then(|mut stmt| stmt.query_row([], |row| row.get::<_, Option<String>>(0)))
        .unwrap_or(None);

    // A missing table means this database predates v2 entirely; the CREATE above
    // already uses the wider CHECK, so there is nothing to rebuild.
    let needs_rebuild = matches!(table_sql, Some(sql) if !sql.contains("'connector'"));
    if !needs_rebuild {
        return Ok(());
    }

    conn.execute_batch(
        r#"
        BEGIN;
        CREATE TABLE agent_grants_rebuilt (
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            kind TEXT NOT NULL CHECK (kind IN ('network','connector')),
            value TEXT NOT NULL,
            granted_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (agent_id, kind, value)
        );
        INSERT OR IGNORE INTO agent_grants_rebuilt (agent_id, kind, value, granted_at)
            SELECT agent_id, kind, value, granted_at FROM agent_grants;
        DROP TABLE agent_grants;
        ALTER TABLE agent_grants_rebuilt RENAME TO agent_grants;
        COMMIT;
        "#,
    )
}

/// `pinned_data` was created with its owner column named `graph_id`, pointing at
/// `agent_graphs`, while the commands always wrote the agent id into it. Pins
/// belong to the agent, so the column is `agent_id`; a database created before
/// the rename gets its table rebuilt once, copying its rows.
fn rename_pinned_data_owner(conn: &Connection) -> Result<(), rusqlite::Error> {
    let table_sql: Option<String> = conn
        .prepare("SELECT sql FROM sqlite_master WHERE type='table' AND name='pinned_data'")
        .and_then(|mut stmt| stmt.query_row([], |row| row.get::<_, Option<String>>(0)))
        .unwrap_or(None);

    // A missing table means this database predates v2 entirely; the CREATE above
    // already uses `agent_id`, so there is nothing to rebuild.
    let needs_rebuild = matches!(table_sql, Some(sql) if sql.contains("graph_id"));
    if !needs_rebuild {
        return Ok(());
    }

    conn.execute_batch(
        r#"
        BEGIN;
        CREATE TABLE pinned_data_rebuilt (
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            node_id TEXT NOT NULL,
            port_id TEXT NOT NULL,
            value_json TEXT NOT NULL,
            source_node_run_id TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (agent_id, node_id, port_id)
        );
        INSERT OR REPLACE INTO pinned_data_rebuilt (agent_id, node_id, port_id, value_json, source_node_run_id, created_at)
            SELECT graph_id, node_id, port_id, value_json, source_node_run_id, created_at FROM pinned_data;
        DROP TABLE pinned_data;
        ALTER TABLE pinned_data_rebuilt RENAME TO pinned_data;
        COMMIT;
        "#,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn test_v2_migrations_are_additive() {
        let conn = Connection::open_in_memory().unwrap();
        // First create base v1 tables
        conn.execute_batch(
            r#"
            CREATE TABLE agents (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                spec_json TEXT NOT NULL,
                model TEXT NOT NULL DEFAULT 'ollama',
                is_starter INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            "#,
        )
        .unwrap();

        // Run v2 migrations
        run_v2_migrations(&conn).unwrap();

        // Verify all v2 tables exist
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();

        let expected = [
            "agent_graphs",
            "agent_grants",
            "block_definitions",
            "graph_snapshots",
            "model_capabilities",
            "node_runs",
            "pinned_data",
            "runs",
            "validation_runs",
        ];
        for expected_table in &expected {
            assert!(
                tables.contains(&expected_table.to_string()),
                "missing table: {}",
                expected_table
            );
        }

        // Verify agents has default_graph_id column
        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(agents)")
            .unwrap()
            .query_map([], |row| row.get(1))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert!(
            columns.contains(&"default_graph_id".to_string()),
            "agents table missing default_graph_id column"
        );
    }

    /// A database created before the owner column was renamed keeps its pins.
    #[test]
    fn test_pinned_data_owner_is_the_agent() {
        let conn = base_db();
        conn.execute_batch(
            r#"
            -- A pre-rename database already had the graph table the old foreign
            -- key pointed at, so the fixture builds it too.
            CREATE TABLE agent_graphs (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL REFERENCES agents(id),
                name TEXT NOT NULL,
                schema_version INTEGER NOT NULL,
                graph_json TEXT NOT NULL,
                graph_hash TEXT NOT NULL,
                is_default INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            INSERT INTO agent_graphs (id, agent_id, name, schema_version, graph_json, graph_hash)
                VALUES ('a1', 'a1', 'Triage', 1, '{}', 'hash');
            CREATE TABLE pinned_data (
                graph_id TEXT NOT NULL REFERENCES agent_graphs(id) ON DELETE CASCADE,
                node_id TEXT NOT NULL,
                port_id TEXT NOT NULL,
                value_json TEXT NOT NULL,
                source_node_run_id TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (graph_id, node_id, port_id)
            );
            INSERT INTO pinned_data (graph_id, node_id, port_id, value_json, created_at)
                VALUES ('a1', 'node-1', 'output', '{"answer":42}', '2025-01-01T00:00:00Z');
            "#,
        )
        .unwrap();

        run_v2_migrations(&conn).unwrap();

        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(pinned_data)")
            .unwrap()
            .query_map([], |row| row.get(1))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert!(
            columns.contains(&"agent_id".to_string()),
            "columns: {columns:?}"
        );
        assert!(
            !columns.contains(&"graph_id".to_string()),
            "the old owner column is gone: {columns:?}"
        );

        let (agent_id, value): (String, String) = conn
            .query_row(
                "SELECT agent_id, value_json FROM pinned_data WHERE agent_id = 'a1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(agent_id, "a1");
        assert_eq!(value, r#"{"answer":42}"#);

        // Running again is a no-op, not a second rebuild.
        run_v2_migrations(&conn).unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM pinned_data", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_v2_migrations_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE agents (id TEXT PRIMARY KEY, name TEXT NOT NULL, spec_json TEXT NOT NULL);",
        )
        .unwrap();

        // Run twice — should not error
        run_v2_migrations(&conn).unwrap();
        run_v2_migrations(&conn).unwrap();
    }

    fn base_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE agents (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                spec_json TEXT NOT NULL
            );
            INSERT INTO agents (id, name, spec_json) VALUES ('a1', 'Agent', '{}');
            "#,
        )
        .unwrap();
        conn
    }

    /// The insert statements are copied from the Tauri commands, so this fails if
    /// a table drifts away from what `create_skill` / `create_knowledge_source` /
    /// `create_trigger` write.
    #[test]
    fn test_attachment_tables_accept_command_writes() {
        let conn = base_db();
        run_v2_migrations(&conn).unwrap();

        conn.execute(
            r#"INSERT INTO skills (id, agent_id, name, description, kind, ai_editing_enabled, instructions, created_at, updated_at)
               VALUES ('s1', 'a1', 'Research', 'Look things up', 'write_instructions', 1, 'Always cite.', '2025-01-01T00:00:00Z', '2025-01-01T00:00:00Z')"#,
            [],
        )
        .unwrap();
        conn.execute(
            r#"INSERT INTO knowledge_sources (id, agent_id, name, provider, source_ids, citations_enabled, created_at, updated_at)
               VALUES ('k1', 'a1', 'Docs', 'notion', '["page-1"]', 1, '2025-01-01T00:00:00Z', '2025-01-01T00:00:00Z')"#,
            [],
        )
        .unwrap();
        conn.execute(
            r#"INSERT INTO triggers (id, agent_id, kind, config, ai_managed, created_at, updated_at)
               VALUES ('t1', 'a1', 'scheduled', '{"cron":"0 9 * * *"}', 0, '2025-01-01T00:00:00Z', '2025-01-01T00:00:00Z')"#,
            [],
        )
        .unwrap();

        let skill_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM skills WHERE agent_id = 'a1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(skill_count, 1);

        let (source_ids, citations): (String, i64) = conn
            .query_row(
                "SELECT source_ids, citations_enabled FROM knowledge_sources WHERE id = 'k1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(source_ids, "[\"page-1\"]");
        assert_eq!(citations, 1);

        let trigger_kind: String = conn
            .query_row("SELECT kind FROM triggers WHERE id = 't1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(trigger_kind, "scheduled");
    }

    /// Connectors are granted as `kind = 'connector'`, which the original
    /// `CHECK (kind IN ('network'))` rejected.
    #[test]
    fn test_connector_grants_are_allowed() {
        let conn = base_db();
        run_v2_migrations(&conn).unwrap();

        conn.execute(
            "INSERT OR REPLACE INTO agent_grants (agent_id, kind, value, granted_at) VALUES ('a1', 'connector', 'c1', '2025-01-01T00:00:00Z')",
            [],
        )
        .unwrap();

        let grants: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM agent_grants WHERE kind = 'connector' AND agent_id = 'a1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(grants, 1);
    }

    /// A database created before the fix keeps its network grant through the
    /// table rebuild and can then accept connector grants.
    #[test]
    fn test_agent_grant_rebuild_keeps_existing_rows() {
        let conn = base_db();
        conn.execute_batch(
            r#"
            CREATE TABLE agent_grants (
                agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
                kind TEXT NOT NULL CHECK (kind IN ('network')),
                value TEXT NOT NULL,
                granted_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (agent_id, kind, value)
            );
            INSERT INTO agent_grants (agent_id, kind, value) VALUES ('a1', 'network', 'https://example.com');
            "#,
        )
        .unwrap();

        run_v2_migrations(&conn).unwrap();

        let value: String = conn
            .query_row(
                "SELECT value FROM agent_grants WHERE kind = 'network'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(value, "https://example.com");

        conn.execute(
            "INSERT INTO agent_grants (agent_id, kind, value) VALUES ('a1', 'connector', 'c1')",
            [],
        )
        .unwrap();
    }
}
