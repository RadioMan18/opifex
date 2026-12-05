//! Run and pin management commands for Opifex v2.0.0.
//! Phase 3-6: Execution engine integration with Tauri.
//!
//! These commands allow the frontend to:
//! - Run agent graphs (execute nodes)
//! - Pin/unpin node outputs for iterative development
//! - Query run status and pinned data
//! - Manage skills, knowledge sources, triggers
//! - Manage subagents, abilities, channels
//! - Manage instruction changes, evaluations, reflections
//! - Manage artifacts, messaging modes, setup steps
//! - Apply Oppy edits

use crate::db::DbState;
use opifex_core::{
    store::{Run, RunMode, RunStatus},
    AgentGraph,
};
use opifex_engine::ExecutionEngine;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use uuid::Uuid;

// ============================================================================
// Run commands (Phase 3)
// ============================================================================

#[derive(Deserialize)]
pub struct RunAgentGraphInput {
    pub agent_id: String,
    pub mode: RunMode,
}

#[derive(Deserialize)]
pub struct PinDataInput {
    pub agent_id: String,
    pub node_id: String,
    pub port_id: String,
    pub value: Value,
}

#[derive(Deserialize)]
pub struct UnpinDataInput {
    pub agent_id: String,
    pub node_id: String,
    pub port_id: String,
}

#[derive(Deserialize)]
pub struct GetPinnedDataInput {
    pub agent_id: String,
}

#[derive(Serialize)]
pub struct RunStatusDto {
    pub run_id: String,
    pub agent_id: String,
    pub status: RunStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub node_count: usize,
}

#[tauri::command]
pub async fn run_agent_graph(
    db: State<'_, DbState>,
    input: RunAgentGraphInput,
) -> Result<Run, String> {
    // Load the agent spec_json first (hold lock briefly)
    let spec_json: String = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT spec_json FROM agents WHERE id = ?1",
            params![input.agent_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Agent not found: {}", e))?
    };

    // Parse the graph from spec_json
    let graph: AgentGraph = serde_json::from_str(&spec_json)
        .map_err(|e| format!("Failed to parse agent graph: {}", e))?;

    // Create execution engine and run (async, no mutex held)
    let engine = ExecutionEngine::new(graph);
    let run = engine.run_graph(input.mode).await
        .map_err(|e| format!("Execution failed: {}", e))?;

    Ok(run)
}

// ============================================================================
// Simulation (canvas graph)
// ============================================================================

/// Simulate a graph the caller holds rather than one stored on an agent.
///
/// The canvas graph is session-only, so there is nothing in the database to
/// load: the frontend sends the graph and the block definitions the validator
/// checks ports against, and gets back the verdict and one row per node.
/// Validation and execution live in `opifex_engine::SimulationRequest` so they
/// can be covered by tests without a Tauri shell.
#[tauri::command]
pub async fn simulate_agent_graph(
    input: opifex_engine::SimulationRequest,
) -> Result<opifex_engine::SimulationReport, String> {
    input.into_report().await
}

#[tauri::command]
pub async fn pin_agent_data(
    db: State<'_, DbState>,
    input: PinDataInput,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT OR REPLACE INTO pinned_data (agent_id, node_id, port_id, value_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            input.agent_id,
            input.node_id,
            input.port_id,
            serde_json::to_string(&input.value).map_err(|e| e.to_string())?,
            now
        ],
    ).map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub async fn unpin_agent_data(
    db: State<'_, DbState>,
    input: UnpinDataInput,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    conn.execute(
        "DELETE FROM pinned_data WHERE agent_id = ?1 AND node_id = ?2 AND port_id = ?3",
        params![input.agent_id, input.node_id, input.port_id],
    ).map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub async fn get_pinned_data(
    db: State<'_, DbState>,
    input: GetPinnedDataInput,
) -> Result<Vec<PinnedDataDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT node_id, port_id, value_json, created_at FROM pinned_data WHERE agent_id = ?1 ORDER BY node_id, port_id"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![input.agent_id], row_to_pinned_data)
        .map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_run_status(
    _db: State<'_, DbState>,
    _input: GetPinnedDataInput,
) -> Result<Option<RunStatusDto>, String> {
    Ok(None)
}

// ============================================================================
// Skill commands (Phase 4)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateSkillInput {
    pub agent_id: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: String,
    pub ai_editing_enabled: bool,
    pub instructions: String,
}

#[derive(Serialize)]
pub struct SkillDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: String,
    pub ai_editing_enabled: bool,
    pub instructions: String,
    pub attached_to: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[tauri::command]
pub async fn create_skill(
    db: State<'_, DbState>,
    input: CreateSkillInput,
) -> Result<SkillDto, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO skills (id, agent_id, name, description, kind, ai_editing_enabled, instructions, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            input.agent_id,
            input.name,
            input.description,
            input.kind,
            input.ai_editing_enabled,
            input.instructions,
            now.clone(),
            now.clone()
        ],
    ).map_err(|e| e.to_string())?;

    Ok(SkillDto {
        id,
        name: input.name,
        description: input.description,
        kind: input.kind,
        ai_editing_enabled: input.ai_editing_enabled,
        instructions: input.instructions,
        attached_to: vec![],
        created_at: now.clone(),
        updated_at: now.clone(),
    })
}

#[derive(Deserialize)]
pub struct ListSkillsInput {
    pub agent_id: String,
}

#[tauri::command]
pub async fn list_skills(
    db: State<'_, DbState>,
    input: ListSkillsInput,
) -> Result<Vec<SkillDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT id, name, description, kind, ai_editing_enabled, instructions, created_at, updated_at FROM skills WHERE agent_id = ?1"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![input.agent_id], |row| {
        Ok(SkillDto {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            kind: row.get(3)?,
            ai_editing_enabled: row.get(4)?,
            instructions: row.get(5)?,
            attached_to: vec![],
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    }).map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

// ============================================================================
// Knowledge Source commands (Phase 4)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateKnowledgeSourceInput {
    pub agent_id: String,
    pub name: String,
    pub provider: String,
    pub source_ids: Vec<String>,
    pub citations_enabled: bool,
}

#[derive(Serialize)]
pub struct KnowledgeSourceDto {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub source_ids: Vec<String>,
    pub citations_enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[tauri::command]
pub async fn create_knowledge_source(
    db: State<'_, DbState>,
    input: CreateKnowledgeSourceInput,
) -> Result<KnowledgeSourceDto, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO knowledge_sources (id, agent_id, name, provider, source_ids, citations_enabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            input.agent_id,
            input.name,
            input.provider,
            serde_json::to_string(&input.source_ids).map_err(|e| e.to_string())?,
            input.citations_enabled,
            now.clone(),
            now.clone()
        ],
    ).map_err(|e| e.to_string())?;

    Ok(KnowledgeSourceDto {
        id,
        name: input.name,
        provider: input.provider,
        source_ids: input.source_ids,
        citations_enabled: input.citations_enabled,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
}

#[derive(Deserialize)]
pub struct ListKnowledgeSourcesInput {
    pub agent_id: String,
}

#[tauri::command]
pub async fn list_knowledge_sources(
    db: State<'_, DbState>,
    input: ListKnowledgeSourcesInput,
) -> Result<Vec<KnowledgeSourceDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT id, name, provider, source_ids, citations_enabled, created_at, updated_at FROM knowledge_sources WHERE agent_id = ?1"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![input.agent_id], |row| {
        Ok(KnowledgeSourceDto {
            id: row.get(0)?,
            name: row.get(1)?,
            provider: row.get(2)?,
            source_ids: serde_json::from_str(&row.get::<_, String>(3)?)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            citations_enabled: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    }).map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

// ============================================================================
// Trigger commands (Phase 4)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateTriggerInput {
    pub agent_id: String,
    pub kind: String,
    pub config: serde_json::Value,
    pub ai_managed: bool,
}

#[derive(Serialize)]
pub struct TriggerDto {
    pub id: String,
    pub kind: String,
    pub config: serde_json::Value,
    pub ai_managed: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[tauri::command]
pub async fn create_trigger(
    db: State<'_, DbState>,
    input: CreateTriggerInput,
) -> Result<TriggerDto, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO triggers (id, agent_id, kind, config, ai_managed, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            input.agent_id,
            input.kind,
            serde_json::to_string(&input.config).map_err(|e| e.to_string())?,
            input.ai_managed,
            now.clone(),
            now.clone()
        ],
    ).map_err(|e| e.to_string())?;

    Ok(TriggerDto {
        id,
        kind: input.kind,
        config: input.config,
        ai_managed: input.ai_managed,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
}

#[derive(Deserialize)]
pub struct ListTriggersInput {
    pub agent_id: String,
}

#[tauri::command]
pub async fn list_triggers(
    db: State<'_, DbState>,
    input: ListTriggersInput,
) -> Result<Vec<TriggerDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT id, kind, config, ai_managed, created_at, updated_at FROM triggers WHERE agent_id = ?1"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![input.agent_id], |row| {
        Ok(TriggerDto {
            id: row.get(0)?,
            kind: row.get(1)?,
            config: serde_json::from_str(&row.get::<_, String>(2)?)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            ai_managed: row.get(3)?,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
        })
    }).map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// One pinned value, as the Pins tab reads it.
///
/// `value` is the JSON the simulation produced, parsed here so the panel does
/// not have to unwrap a string. Pins are owned by the agent: the canvas graph is
/// session-only, so no `agent_graphs` row exists to own them.
#[derive(Serialize)]
pub struct PinnedDataDto {
    pub node_id: String,
    pub port_id: String,
    pub value: Value,
    pub created_at: String,
}

fn row_to_pinned_data(row: &rusqlite::Row<'_>) -> rusqlite::Result<PinnedDataDto> {
    let raw: String = row.get(2)?;
    Ok(PinnedDataDto {
        node_id: row.get(0)?,
        port_id: row.get(1)?,
        value: serde_json::from_str(&raw).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
        })?,
        created_at: row.get(3)?,
    })
}

// ============================================================================
// Subagent commands (Phase 5)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateSubagentInput {
    pub agent_id: String,
    pub task: String,
    pub max_concurrent: u32,
    pub wait_for_results: bool,
    pub depth_limit: u32,
}

#[derive(Serialize)]
pub struct SubagentDto {
    pub id: String,
    pub agent_id: String,
    pub task: String,
    pub max_concurrent: u32,
    pub wait_for_results: bool,
    pub depth_limit: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[tauri::command]
pub async fn create_subagent(
    db: State<'_, DbState>,
    input: CreateSubagentInput,
) -> Result<SubagentDto, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO subagents (id, agent_id, task, max_concurrent, wait_for_results, depth_limit, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            input.agent_id,
            input.task,
            input.max_concurrent,
            input.wait_for_results,
            input.depth_limit,
            now.clone(),
            now.clone()
        ],
    ).map_err(|e| e.to_string())?;

    Ok(SubagentDto {
        id,
        agent_id: input.agent_id,
        task: input.task,
        max_concurrent: input.max_concurrent,
        wait_for_results: input.wait_for_results,
        depth_limit: input.depth_limit,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
}

#[derive(Deserialize)]
pub struct ListSubagentsInput {
    pub agent_id: String,
}

#[tauri::command]
pub async fn list_subagents(
    db: State<'_, DbState>,
    input: ListSubagentsInput,
) -> Result<Vec<SubagentDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT id, agent_id, task, max_concurrent, wait_for_results, depth_limit, created_at, updated_at FROM subagents WHERE agent_id = ?1"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![input.agent_id], |row| {
        Ok(SubagentDto {
            id: row.get(0)?,
            agent_id: row.get(1)?,
            task: row.get(2)?,
            max_concurrent: row.get(3)?,
            wait_for_results: row.get(4)?,
            depth_limit: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    }).map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

// ============================================================================
// Ability commands (Phase 5)
// ============================================================================

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct ListAbilitiesInput {
    pub agent_id: String,
}

#[derive(Serialize)]
pub struct AbilityDto {
    pub kind: String,
    pub enabled: bool,
}

#[tauri::command]
pub async fn list_abilities(
    _db: State<'_, DbState>,
    _input: ListAbilitiesInput,
) -> Result<Vec<AbilityDto>, String> {
    let _conn = _db.conn.lock().map_err(|e| e.to_string())?;

    let abilities = vec![
        ("web-search", true),
        ("web-fetch", true),
        ("image-generation", true),
        ("chat-widgets", true),
        ("search-past-conversations", true),
        ("ask-question", true),
        ("tool-discovery", true),
        ("rules-creation", true),
    ];

    Ok(abilities.into_iter().map(|(kind, enabled)| AbilityDto {
        kind: kind.to_string(),
        enabled,
    }).collect())
}

#[tauri::command]
pub async fn toggle_ability(
    _agent_id: String,
    _ability_id: String,
    _enabled: bool,
) -> Result<(), String> {
    Ok(())
}

// ============================================================================
// Channel commands (Phase 5)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateChannelInput {
    pub agent_id: String,
    pub kind: String,
    pub config: serde_json::Value,
}

#[derive(Serialize)]
pub struct ChannelDto {
    pub id: String,
    pub kind: String,
    pub config: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
}

#[tauri::command]
pub async fn create_channel(
    db: State<'_, DbState>,
    input: CreateChannelInput,
) -> Result<ChannelDto, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO channels (id, agent_id, kind, config, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id,
            input.agent_id,
            input.kind,
            serde_json::to_string(&input.config).map_err(|e| e.to_string())?,
            now.clone(),
            now.clone()
        ],
    ).map_err(|e| e.to_string())?;

    Ok(ChannelDto {
        id,
        kind: input.kind,
        config: input.config,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
}

#[derive(Deserialize)]
pub struct ListChannelsInput {
    pub agent_id: String,
}

#[tauri::command]
pub async fn list_channels(
    db: State<'_, DbState>,
    input: ListChannelsInput,
) -> Result<Vec<ChannelDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT id, kind, config, created_at, updated_at FROM channels WHERE agent_id = ?1"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![input.agent_id], |row| {
        Ok(ChannelDto {
            id: row.get(0)?,
            kind: row.get(1)?,
            config: serde_json::from_str(&row.get::<_, String>(2)?)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            created_at: row.get(3)?,
            updated_at: row.get(4)?,
        })
    }).map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[cfg(test)]
mod simulation_ipc {
    //! The real `simulate_agent_graph` command, invoked through Tauri's IPC layer
    //! on the mock runtime, so the round trip runs with no window and no display.
    //! The browser check cannot prove this: it stubs `__TAURI_INTERNALS__`.

    use super::simulate_agent_graph;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets};
    use tauri::test::{MockRuntime, INVOKE_KEY};
    use tauri::webview::InvokeRequest;

    fn node(id: &str, block_id: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "block_id": block_id,
            "block_version": 1,
            "position": { "x": 0, "y": 0 },
            "parameters": {},
            "sub_graph": null,
            "is_collapsed": false,
        })
    }

    fn port(id: &str, port_type: &str, direction: &str, required: bool) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "name": id,
            "type": port_type,
            "direction": direction,
            "required": required,
            "default_value": null,
        })
    }

    fn definition(
        id: &str,
        kind: &str,
        inputs: Vec<serde_json::Value>,
        outputs: Vec<serde_json::Value>,
    ) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "version": 1,
            "name": id,
            "description": null,
            "category": "test",
            "kind": kind,
            "origin": "User",
            "inputs": inputs,
            "outputs": outputs,
            "parameters": [],
            "spec_json": {},
        })
    }

    fn definitions() -> Vec<serde_json::Value> {
        vec![
            definition(
                "builtin:input",
                "Trigger",
                vec![],
                vec![port("message", "String", "Output", false)],
            ),
            definition(
                "builtin:llm-prompt",
                "LLM",
                vec![port("message", "String", "Input", true)],
                vec![port("completion", "String", "Output", false)],
            ),
            definition(
                "builtin:final-answer",
                "Output",
                vec![port("message", "String", "Input", true)],
                vec![],
            ),
        ]
    }

    /// The payload `services/simulation.ts` builds for a trigger → prompt → answer
    /// graph, as JSON: this is the frontend/command contract.
    fn payload() -> serde_json::Value {
        serde_json::json!({
            "graph": {
                "id": "graph-1",
                "name": "Canvas",
                "description": null,
                "schema_version": 1,
                "nodes": [
                    node("n1", "builtin:input"),
                    node("n2", "builtin:llm-prompt"),
                    node("n3", "builtin:final-answer"),
                ],
                "edges": [
                    {
                        "id": "e1",
                        "source": "n1",
                        "source_handle": "message",
                        "target": "n2",
                        "target_handle": "message",
                    },
                    {
                        "id": "e2",
                        "source": "n2",
                        "source_handle": "completion",
                        "target": "n3",
                        "target_handle": "message",
                    },
                ],
                "viewport": null,
                "metadata": null,
            },
            "definitions": definitions(),
            "mode": "Mock",
        })
    }

    fn invoke<W: AsRef<tauri::Webview<MockRuntime>>>(
        webview: &W,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, serde_json::Value> {
        get_ipc_response(
            webview,
            InvokeRequest {
                cmd: "simulate_agent_graph".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().expect("invoke url"),
                body: InvokeBody::Json(serde_json::json!({ "input": payload })),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize::<serde_json::Value>().expect("json body"))
    }

    #[test]
    fn simulate_agent_graph_over_ipc() {
        let app = mock_builder()
            .invoke_handler(tauri::generate_handler![simulate_agent_graph])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");

        let report = invoke(&webview, payload()).expect("a simulation report");
        assert_eq!(report["validation"]["valid"], true, "report: {report}");
        assert_eq!(report["run"]["status"], "Succeeded");
        assert_eq!(report["run"]["mode"], "Mock");
        let nodes = report["nodes"].as_array().expect("node rows");
        assert_eq!(nodes.len(), 3);
        let prompt = nodes
            .iter()
            .find(|row| row["node_path"] == "n2")
            .expect("the prompt node row");
        assert_eq!(prompt["status"], "Succeeded");
        assert!(prompt["output_json"].is_object());

        // A graph with no trigger: a verdict comes back, not an error.
        let mut blocked_payload = payload();
        blocked_payload["graph"]["nodes"] = serde_json::json!([]);
        blocked_payload["graph"]["edges"] = serde_json::json!([]);
        let blocked = invoke(&webview, blocked_payload).expect("a validation verdict");
        assert_eq!(blocked["validation"]["valid"], false);
        assert!(blocked["run"].is_null(), "nothing should have executed");
        assert_eq!(blocked["nodes"].as_array().map(|rows| rows.len()), Some(0));
        let codes: Vec<&str> = blocked["validation"]["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .filter_map(|issue| issue["code"].as_str())
            .collect();
        assert!(codes.contains(&"NO_TRIGGER"), "codes: {codes:?}");
    }
}

#[cfg(test)]
mod pinned_data {
    //! Pin, list and unpin through Tauri's IPC layer: the three commands the
    //! node inspector's pin affordance and the Pins tab call.

    use super::{get_pinned_data, pin_agent_data, unpin_agent_data};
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
    fn pins_persist_one_value_per_node() {
        let dir = std::env::temp_dir().join(format!("opifex-pins-{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("opifex.db");
        let state = init_db(&db_path).expect("init database");

        let app = mock_builder()
            .manage::<DbState>(state)
            .invoke_handler(tauri::generate_handler![
                pin_agent_data,
                get_pinned_data,
                unpin_agent_data
            ])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");

        let pin = |node: &str, port: &str, value: serde_json::Value| {
            invoke(
                &webview,
                "pin_agent_data",
                serde_json::json!({
                    "input": {
                        "agent_id": "agent-1",
                        "node_id": node,
                        "port_id": port,
                        "value": value
                    }
                }),
            )
            .expect("pinned value")
        };

        pin("node-1", "output", serde_json::json!({ "answer": 42 }));
        pin("node-2", "output", serde_json::json!("done"));
        // Pinning the same node again replaces the stored value.
        pin("node-1", "output", serde_json::json!({ "answer": 43 }));

        let pinned = invoke(
            &webview,
            "get_pinned_data",
            serde_json::json!({ "input": { "agent_id": "agent-1" } }),
        )
        .expect("listed pins");
        let rows = pinned.as_array().expect("pin rows");
        assert_eq!(rows.len(), 2, "one row per node: {rows:?}");
        assert_eq!(rows[0]["node_id"], "node-1");
        assert_eq!(
            rows[0]["value"]["answer"], 43,
            "the second pin replaced the first"
        );
        assert!(rows[0]["created_at"].is_string());
        assert_eq!(rows[1]["node_id"], "node-2");
        assert_eq!(rows[1]["value"], "done");

        invoke(
            &webview,
            "unpin_agent_data",
            serde_json::json!({
                "input": { "agent_id": "agent-1", "node_id": "node-2", "port_id": "output" }
            }),
        )
        .expect("unpinned value");
        let remaining = invoke(
            &webview,
            "get_pinned_data",
            serde_json::json!({ "input": { "agent_id": "agent-1" } }),
        )
        .expect("listed pins after unpin");
        assert_eq!(
            remaining.as_array().map(|rows| rows.len()),
            Some(1),
            "only the other node is left"
        );

        // Another agent owns its own pins.
        let other = invoke(
            &webview,
            "get_pinned_data",
            serde_json::json!({ "input": { "agent_id": "agent-2" } }),
        )
        .expect("empty list for another agent");
        assert_eq!(other.as_array().map(|rows| rows.len()), Some(0));

        drop(app);
        std::fs::remove_dir_all(&dir).ok();
    }
}
