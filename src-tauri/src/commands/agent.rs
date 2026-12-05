use crate::db::DbState;
use rusqlite::params;
use rusqlite::types::Type;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

const MANIFEST_JSON: &str = include_str!("../../seeds/agents.manifest.json");
const CUSTOMER_SUPPORT_JSON: &str = include_str!("../../seeds/customer_support.json");
const RESEARCH_AGENT_JSON: &str = include_str!("../../seeds/research_agent.json");
const RAG_KNOWLEDGE_AGENT_JSON: &str = include_str!("../../seeds/rag_knowledge_agent.json");
const CODE_REVIEW_AGENT_JSON: &str = include_str!("../../seeds/code_review_agent.json");
const CONTENT_WRITER_AGENT_JSON: &str = include_str!("../../seeds/content_writer_agent.json");

fn seed_file_content(name: &str) -> Option<&'static str> {
    match name {
        "customer_support.json" => Some(CUSTOMER_SUPPORT_JSON),
        "research_agent.json" => Some(RESEARCH_AGENT_JSON),
        "rag_knowledge_agent.json" => Some(RAG_KNOWLEDGE_AGENT_JSON),
        "code_review_agent.json" => Some(CODE_REVIEW_AGENT_JSON),
        "content_writer_agent.json" => Some(CONTENT_WRITER_AGENT_JSON),
        _ => None,
    }
}

fn validate_agent_spec(spec: &Value) -> Result<(), String> {
    let goal = spec
        .get("goal")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Invalid agent: missing required field 'goal'".to_string())?;
    if goal.trim().is_empty() {
        return Err("Invalid agent: field 'goal' must not be empty".to_string());
    }
    if spec.get("steps").is_none() {
        return Err("Invalid agent: missing required field 'steps'".to_string());
    }
    Ok(())
}

fn user_agents_dir() -> Result<PathBuf, String> {
    if cfg!(target_os = "windows") {
        std::env::var("APPDATA")
            .map(|p| PathBuf::from(p).join("Opifex").join("agents"))
            .map_err(|_| "APPDATA environment variable not set".to_string())
    } else if cfg!(target_os = "macos") {
        std::env::var("HOME")
            .map(|p| PathBuf::from(p).join("Library/Application Support/Opifex/agents"))
            .map_err(|_| "HOME environment variable not set".to_string())
    } else {
        std::env::var("HOME")
            .map(|p| PathBuf::from(p).join(".local/share/Opifex/agents"))
            .map_err(|_| "HOME environment variable not set".to_string())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub spec_json: serde_json::Value,
    pub model: String,
    pub is_starter: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentInput {
    pub name: String,
    pub description: Option<String>,
    pub spec_json: serde_json::Value,
    pub model: Option<String>,
    pub is_starter: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAgentInput {
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub spec_json: Option<serde_json::Value>,
    pub model: Option<String>,
    pub is_starter: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentListItem {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub model: String,
    pub is_starter: bool,
    pub updated_at: String,
}

fn row_to_agent(row: &rusqlite::Row<'_>) -> rusqlite::Result<Agent> {
    let spec_str: String = row.get(3)?;
    Ok(Agent {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        spec_json: serde_json::from_str(&spec_str)
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, Type::Text, Box::new(e)))?,
        model: row.get(4)?,
        is_starter: row.get::<_, i32>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

#[tauri::command]
pub fn create_agent(state: State<'_, DbState>, input: CreateAgentInput) -> Result<Agent, String> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let model = input.model.unwrap_or_else(|| "ollama".to_string());
    let is_starter = input.is_starter.unwrap_or(false);
    let spec_json = serde_json::to_string(&input.spec_json).map_err(|e| e.to_string())?;

    let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO agents (id, name, description, spec_json, model, is_starter, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            input.name,
            input.description,
            spec_json,
            model,
            is_starter as i32,
            now,
            now
        ],
    )
    .map_err(|e| e.to_string())?;

    Ok(Agent {
        id,
        name: input.name,
        description: input.description,
        spec_json: input.spec_json,
        model,
        is_starter,
        created_at: now.clone(),
        updated_at: now,
    })
}

#[tauri::command]
pub fn get_agent(state: State<'_, DbState>, id: String) -> Result<Option<Agent>, String> {
    let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let mut stmt = conn.prepare(
        "SELECT id, name, description, spec_json, model, is_starter, created_at, updated_at
         FROM agents WHERE id = ?1",
    ).map_err(|e| e.to_string())?;

    let agent: Option<Agent> = stmt
        .query_row(params![id], row_to_agent)
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(agent)
}

#[tauri::command]
pub fn list_agents(
    state: State<'_, DbState>,
    include_starters: Option<bool>,
) -> Result<Vec<AgentListItem>, String> {
    let conn = &*state.conn.lock().unwrap();
    let query = match include_starters {
        Some(false) => {
            "SELECT id, name, description, model, is_starter, updated_at FROM agents WHERE is_starter = 0 ORDER BY updated_at DESC"
        }
        _ => {
            "SELECT id, name, description, model, is_starter, updated_at FROM agents ORDER BY is_starter DESC, updated_at DESC"
        }
    };

    let mut stmt = conn.prepare(query).map_err(|e| e.to_string())?;
    let agents: Vec<AgentListItem> = stmt
        .query_map([], |row| {
            Ok(AgentListItem {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                model: row.get(3)?,
                is_starter: row.get::<_, i32>(4)? != 0,
                updated_at: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .map(|r| r.map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(agents)
}

#[tauri::command]
pub fn update_agent(
    state: State<'_, DbState>,
    id: String,
    input: UpdateAgentInput,
) -> Result<Agent, String> {
    let id_for_lookup = id.clone();

    {
        let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());

        let mut stmt = conn.prepare(
            "SELECT name, description, spec_json, model, is_starter FROM agents WHERE id = ?1",
        ).map_err(|e| e.to_string())?;

        let existing: Option<(String, Option<String>, String, String, i32)> = stmt
            .query_row(params![&id_for_lookup], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
            })
            .optional()
            .map_err(|e| e.to_string())?;

        let (name, description, spec_json_str, model, is_starter) = match existing {
            Some(t) => t,
            None => return Err(format!("Agent not found: {}", id_for_lookup)),
        };

        let new_name = input.name.unwrap_or(name);
        let new_description = input.description.unwrap_or(description);
        let new_spec_json: serde_json::Value = match &input.spec_json {
            Some(v) => v.clone(),
            None => serde_json::from_str(&spec_json_str).map_err(|e| e.to_string())?,
        };
        let new_model = input.model.unwrap_or(model);
        let new_is_starter: i32 = input.is_starter.map(|b| b as i32).unwrap_or(is_starter);
        let new_spec_json_str = serde_json::to_string(&new_spec_json).map_err(|e| e.to_string())?;

        conn.execute(
            "UPDATE agents SET name = ?1, description = ?2, spec_json = ?3, model = ?4, is_starter = ?5, updated_at = datetime('now') WHERE id = ?6",
            params![new_name, new_description, new_spec_json_str, new_model, new_is_starter, id_for_lookup],
        )
        .map_err(|e| e.to_string())?;
    }

        get_agent(state, id.clone())?
            .ok_or_else(|| format!("Agent not found: {}", id))
}

#[tauri::command]
pub fn rename_agent(state: State<'_, DbState>, id: String, new_name: String) -> Result<Agent, String> {
    let name = new_name.trim();
    if name.is_empty() {
        return Err("Agent name must not be empty".to_string());
    }

    {
        let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
        let changes = conn
            .execute(
                "UPDATE agents SET name = ?1, updated_at = ?2 WHERE id = ?3",
                params![name, chrono::Utc::now().to_rfc3339(), id],
            )
            .map_err(|e| e.to_string())?;
        if changes == 0 {
            return Err(format!("Agent not found: {}", id));
        }
    }

    get_agent(state, id.clone())?.ok_or_else(|| format!("Agent not found: {}", id))
}

#[tauri::command]
pub fn duplicate_agent(
    state: State<'_, DbState>,
    id: String,
    new_name: Option<String>,
) -> Result<Agent, String> {
    let source = {
        let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn
            .prepare(
                "SELECT id, name, description, spec_json, model, is_starter, created_at, updated_at
                 FROM agents WHERE id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let source: Option<Agent> = stmt
            .query_row(params![&id], row_to_agent)
            .optional()
            .map_err(|e| e.to_string())?;
        source
    };
    let source = source.ok_or_else(|| format!("Agent not found: {}", id))?;

    // A copy always becomes a user agent: it takes a new id and stops being a
    // starter, so editing it never touches the seeded row.
    let name = new_name
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("{} copy", source.name));

    let new_id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let spec_json = serde_json::to_string(&source.spec_json).map_err(|e| e.to_string())?;

    {
        let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO agents (id, name, description, spec_json, model, is_starter, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![new_id, name, source.description, spec_json, source.model, 0i32, now, now],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(Agent {
        id: new_id,
        name,
        description: source.description,
        spec_json: source.spec_json,
        model: source.model,
        is_starter: false,
        created_at: now.clone(),
        updated_at: now,
    })
}

#[tauri::command]
pub fn delete_agent(state: State<'_, DbState>, id: String) -> Result<bool, String> {
    let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let changes = conn.execute("DELETE FROM agents WHERE id = ?1", params![id]).map_err(|e| e.to_string())?;
    Ok(changes > 0)
}

#[tauri::command]
pub fn export_agent(state: State<'_, DbState>, id: String) -> Result<String, String> {
    let agent = get_agent(state, id.clone())?
        .ok_or_else(|| format!("Agent not found: {}", id))?;
    serde_json::to_string(&agent).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_agent(state: State<'_, DbState>, agent_json: String) -> Result<Agent, String> {
    let mut agent: Agent = serde_json::from_str(&agent_json).map_err(|e| e.to_string())?;

    // Validate required AgentPlan fields
    let spec_value = &agent.spec_json;
    let goal = spec_value.get("goal")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Invalid agent: missing required field 'goal'".to_string())?;
    if goal.trim().is_empty() {
        return Err("Invalid agent: field 'goal' must not be empty".to_string());
    }
    if spec_value.get("steps").is_none() {
        return Err("Invalid agent: missing required field 'steps'".to_string());
    }

    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    agent.id = id;
    agent.created_at = now.clone();
    agent.updated_at = now.clone();
    agent.is_starter = false;

    let spec_json = serde_json::to_string(&agent.spec_json).map_err(|e| e.to_string())?;

    let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "INSERT INTO agents (id, name, description, spec_json, model, is_starter, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            agent.id,
            agent.name,
            agent.description,
            spec_json,
            agent.model,
            agent.is_starter as i32,
            now,
            now
        ],
    )
    .map_err(|e| e.to_string())?;

    Ok(agent)
}

#[tauri::command]
pub fn seed_starter_agents(state: State<'_, DbState>) -> Result<Vec<String>, String> {
    seed_starter_rows(&state)
}

/// Insert the embedded starters when the database has none, and return the
/// starter ids present afterwards. Startup calls this on every launch; the
/// existing-rows guard is what keeps a relaunch from adding a second set.
pub fn seed_starter_rows(state: &DbState) -> Result<Vec<String>, String> {
    let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());

    let mut stmt = conn.prepare("SELECT id FROM agents WHERE is_starter = 1").map_err(|e| e.to_string())?;
    let existing: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .map(|r| r.map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;

    if !existing.is_empty() {
        return Ok(existing);
    }

    let now = chrono::Utc::now().to_rfc3339();
    let manifest: Value = serde_json::from_str(MANIFEST_JSON)
        .map_err(|e| format!("Failed to parse seed manifest: {}", e))?;

    let starter_files: Vec<String> = manifest["starters"]
        .as_array()
        .ok_or("Seed manifest missing 'starters' array")?
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();

    let mut created = Vec::new();
    for file_name in starter_files {
        let content = seed_file_content(&file_name)
            .ok_or_else(|| format!("Seed file not embedded: {}", file_name))?;

        let mut agent: Agent = serde_json::from_str(content)
            .map_err(|e| format!("Failed to parse {}: {}", file_name, e))?;

        validate_agent_spec(&agent.spec_json)?;

        let id = Uuid::new_v4().to_string();
        agent.id = id.clone();
        agent.created_at = now.clone();
        agent.updated_at = now.clone();
        agent.is_starter = true;

        let spec_json = serde_json::to_string(&agent.spec_json).map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO agents (id, name, description, spec_json, model, is_starter, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                agent.id,
                agent.name,
                agent.description,
                spec_json,
                agent.model,
                agent.is_starter as i32,
                now,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        created.push(id);
    }

    Ok(created)
}

#[cfg(test)]
mod starter_seed {
    //! The rows existing is not the promise; the library's Starters section is.
    //! `list_agents` is the command the window asks, so it is invoked here over
    //! the mock IPC layer rather than only counting rows in SQLite.

    use super::*;
    use crate::db::init_db;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY,
    };
    use tauri::webview::InvokeRequest;

    fn starter_count(state: &DbState) -> i64 {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row("SELECT COUNT(*) FROM agents WHERE is_starter = 1", [], |row| row.get(0))
            .expect("count starter agents")
    }

    fn invoke<W: AsRef<tauri::Webview<MockRuntime>>>(
        webview: &W,
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, serde_json::Value> {
        get_ipc_response(
            webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().expect("invoke url"),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize::<serde_json::Value>().expect("json body"))
    }

    fn listed_ids(listing: &serde_json::Value) -> Vec<String> {
        listing
            .as_array()
            .expect("a listing is an array")
            .iter()
            .map(|row| row["id"].as_str().expect("every row has an id").to_string())
            .collect()
    }

    #[test]
    fn seeding_populates_once_and_survives_a_relaunch() {
        let dir = std::env::temp_dir().join(format!("opifex-seed-{}", Uuid::new_v4()));
        let db_path = dir.join("opifex.db");

        // First launch: migrations run, then the startup seed.
        let first_state = init_db(&db_path).expect("init database");
        let mut first_ids = seed_starter_rows(&first_state).expect("seed starters");
        assert!(!first_ids.is_empty(), "no starters were seeded");
        let seeded = starter_count(&first_state);
        assert_eq!(seeded as usize, first_ids.len());

        // What the window asks for: the startup command, then both listings.
        let app = mock_builder()
            .manage::<DbState>(first_state)
            .invoke_handler(tauri::generate_handler![seed_starter_agents, list_agents])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");

        let reseeded = invoke(&webview, "seed_starter_agents", serde_json::json!({}))
            .expect("startup seed");
        let mut reseeded_ids: Vec<String> = reseeded
            .as_array()
            .expect("the seed command returns ids")
            .iter()
            .map(|id| id.as_str().expect("ids are strings").to_string())
            .collect();
        first_ids.sort();
        reseeded_ids.sort();
        assert_eq!(reseeded_ids, first_ids, "the startup seed reported a different set");

        let library = invoke(
            &webview,
            "list_agents",
            serde_json::json!({ "includeStarters": true }),
        )
        .expect("library listing");
        let mut listed = listed_ids(&library);
        assert_eq!(listed.len(), first_ids.len(), "the library must list every starter");
        listed.sort();
        assert_eq!(listed, first_ids, "the library listed a different set of starters");
        assert!(
            library
                .as_array()
                .expect("array")
                .iter()
                .all(|row| row["isStarter"] == true),
            "every seeded row must reach the Starters section"
        );

        let user_only = invoke(
            &webview,
            "list_agents",
            serde_json::json!({ "includeStarters": false }),
        )
        .expect("user listing");
        assert!(
            listed_ids(&user_only).is_empty(),
            "a freshly seeded database has no user agents"
        );

        drop(app);

        // Relaunch: same file reopened, startup seed runs again.
        let second_state = init_db(&db_path).expect("reopen database");
        let mut second_ids = seed_starter_rows(&second_state).expect("seed again");
        first_ids.sort();
        second_ids.sort();
        assert_eq!(second_ids, first_ids, "relaunch seeded a different set");
        assert_eq!(starter_count(&second_state), seeded, "relaunch duplicated starters");

        drop(second_state);
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod export_import_roundtrip {
    //! `export_agent` → `import_agent` through Tauri's IPC layer on the mock
    //! runtime, over a real SQLite file: the document Export writes is exactly
    //! what Import Agent reads back.

    use super::{export_agent, import_agent, seed_starter_rows};
    use crate::db::{init_db, DbState};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY,
    };
    use tauri::webview::InvokeRequest;

    fn invoke<W: AsRef<tauri::Webview<MockRuntime>>>(
        webview: &W,
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, serde_json::Value> {
        get_ipc_response(
            webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().expect("invoke url"),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize::<serde_json::Value>().expect("json body"))
    }

    #[test]
    fn exported_agent_imports_again() {
        let dir = std::env::temp_dir().join(format!("opifex-export-{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("opifex.db");
        let state = init_db(&db_path).expect("init database");
        let seeded = seed_starter_rows(&state).expect("seed starters");
        let original_id = seeded.first().cloned().expect("a starter agent to export");

        let app = mock_builder()
            .manage::<DbState>(state)
            .invoke_handler(tauri::generate_handler![export_agent, import_agent])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");

        let exported = invoke(&webview, "export_agent", serde_json::json!({ "id": original_id }))
            .expect("exported agent");
        let document = exported.as_str().expect("export returns a JSON document").to_string();
        let original: serde_json::Value = serde_json::from_str(&document).expect("agent json");

        let imported = invoke(
            &webview,
            "import_agent",
            serde_json::json!({ "agentJson": document }),
        )
        .expect("imported agent");

        assert_eq!(imported["name"], original["name"]);
        assert_eq!(imported["description"], original["description"]);
        assert_eq!(imported["model"], original["model"]);
        assert_eq!(imported["specJson"], original["specJson"]);
        assert_ne!(imported["id"], original["id"], "import must create a new row");
        assert_eq!(imported["isStarter"], false, "an imported copy is a user agent");

        drop(app);
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod row_actions {
    //! Rename and duplicate over Tauri's IPC layer: the two commands the agent
    //! library's row buttons call, including the refusals the UI has to show.

    use super::{duplicate_agent, get_agent, rename_agent, seed_starter_rows};
    use crate::db::{init_db, DbState};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY,
    };
    use tauri::webview::InvokeRequest;

    fn invoke<W: AsRef<tauri::Webview<MockRuntime>>>(
        webview: &W,
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, serde_json::Value> {
        get_ipc_response(
            webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().expect("invoke url"),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize::<serde_json::Value>().expect("json body"))
    }

    fn error_message(err: serde_json::Value) -> String {
        err.as_str()
            .map(|message| message.to_string())
            .unwrap_or_else(|| err.to_string())
    }

    #[test]
    fn rename_and_duplicate_through_ipc() {
        let dir = std::env::temp_dir().join(format!("opifex-rows-{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("opifex.db");
        let state = init_db(&db_path).expect("init database");
        let seeded = seed_starter_rows(&state).expect("seed starters");
        let starter_id = seeded.first().cloned().expect("a starter agent");

        let app = mock_builder()
            .manage::<DbState>(state)
            .invoke_handler(tauri::generate_handler![rename_agent, duplicate_agent, get_agent])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");

        // Rename keeps the row, its plan and its starter flag; the name is trimmed.
        let renamed = invoke(
            &webview,
            "rename_agent",
            serde_json::json!({ "id": starter_id, "newName": "  Support Triage  " }),
        )
        .expect("renamed agent");
        assert_eq!(renamed["id"], starter_id.as_str());
        assert_eq!(renamed["name"], "Support Triage", "the name arrives trimmed");
        assert_eq!(renamed["isStarter"], true, "renaming a starter keeps it a starter");
        let plan = renamed["specJson"].clone();

        // Refusals: a blank name and an unknown id.
        let blank = invoke(
            &webview,
            "rename_agent",
            serde_json::json!({ "id": starter_id, "newName": "   " }),
        )
        .expect_err("a blank name must be refused");
        assert!(
            error_message(blank).contains("must not be empty"),
            "blank rename should explain itself"
        );

        let unknown = invoke(
            &webview,
            "rename_agent",
            serde_json::json!({ "id": "no-such-agent", "newName": "Ghost" }),
        )
        .expect_err("an unknown id must be refused");
        assert!(error_message(unknown).contains("Agent not found"));

        // Duplicate: new id, derived name, same plan, no longer a starter.
        let copied = invoke(
            &webview,
            "duplicate_agent",
            serde_json::json!({ "id": starter_id, "newName": null }),
        )
        .expect("duplicated agent");
        assert_ne!(copied["id"], starter_id.as_str(), "the copy gets its own id");
        assert_eq!(copied["name"], "Support Triage copy");
        assert_eq!(copied["specJson"], plan, "the copy keeps the plan");
        assert_eq!(copied["model"], renamed["model"]);
        assert_eq!(copied["isStarter"], false, "a copy is a user agent");

        let named = invoke(
            &webview,
            "duplicate_agent",
            serde_json::json!({ "id": starter_id, "newName": "Escalations" }),
        )
        .expect("duplicated agent with an explicit name");
        assert_eq!(named["name"], "Escalations");
        assert_ne!(named["id"], copied["id"]);

        let blank_copy = invoke(
            &webview,
            "duplicate_agent",
            serde_json::json!({ "id": starter_id, "newName": "   " }),
        )
        .expect("a blank copy name falls back");
        assert_eq!(blank_copy["name"], "Support Triage copy");

        let unknown_copy = invoke(
            &webview,
            "duplicate_agent",
            serde_json::json!({ "id": "no-such-agent", "newName": null }),
        )
        .expect_err("duplicating an unknown id must be refused");
        assert!(error_message(unknown_copy).contains("Agent not found"));

        // The row the buttons acted on is untouched.
        let original = invoke(&webview, "get_agent", serde_json::json!({ "id": starter_id }))
            .expect("original agent");
        assert_eq!(original["name"], "Support Triage");
        assert_eq!(original["specJson"], plan);
        assert_eq!(original["isStarter"], true);

        drop(app);
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[tauri::command]
pub fn load_user_agents(state: State<'_, DbState>) -> Result<Vec<String>, String> {
    let user_agents_dir = user_agents_dir()?;

    if !user_agents_dir.exists() {
        return Ok(Vec::new());
    }

    let conn = &*state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let now = chrono::Utc::now().to_rfc3339();
    let mut created = Vec::new();

    for entry in std::fs::read_dir(&user_agents_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();

        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }

        let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut agent: Agent = serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse {}: {}", path.display(), e))?;

        validate_agent_spec(&agent.spec_json)?;

        let mut stmt = conn.prepare("SELECT id FROM agents WHERE name = ?1 AND is_starter = 0").map_err(|e| e.to_string())?;
        let existing: Option<String> = stmt
            .query_row(params![agent.name], |row| row.get(0))
            .optional()
            .map_err(|e| e.to_string())?;

        if existing.is_some() {
            continue;
        }

        let id = Uuid::new_v4().to_string();
        agent.id = id.clone();
        agent.created_at = now.clone();
        agent.updated_at = now.clone();
        agent.is_starter = false;

        let spec_json = serde_json::to_string(&agent.spec_json).map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO agents (id, name, description, spec_json, model, is_starter, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                agent.id,
                agent.name,
                agent.description,
                spec_json,
                agent.model,
                agent.is_starter as i32,
                now,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        created.push(id);
    }

    Ok(created)
}