use crate::db::DbState;
use rusqlite::{params, OptionalExtension, types::Type};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Conversation {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    pub created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateConversationInput {
    pub agent_id: String,
    pub title: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub turn_plan_json: Option<serde_json::Value>,
    pub created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMessageInput {
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub turn_plan_json: Option<serde_json::Value>,
}

fn row_to_conversation(row: &rusqlite::Row<'_>) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        title: row.get(2)?,
        created_at: row.get(3)?,
    })
}

fn row_to_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<Message> {
    let plan_str: Option<String> = row.get(4)?;
    Ok(Message {
        id: row.get(0)?,
        conversation_id: row.get(1)?,
        role: row.get(2)?,
        content: row.get(3)?,
        turn_plan_json: plan_str
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(4, Type::Text, Box::new(e)))?,
        created_at: row.get(5)?,
    })
}

#[tauri::command]
pub fn create_conversation(
    state: State<'_, DbState>,
    input: CreateConversationInput,
) -> Result<Conversation, String> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    let conn = &*state.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO conversations (id, agent_id, title, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![id, input.agent_id, input.title, now],
    )
    .map_err(|e| e.to_string())?;

    Ok(Conversation {
        id,
        agent_id: input.agent_id,
        title: input.title,
        created_at: now,
    })
}

#[tauri::command]
pub fn get_conversation(state: State<'_, DbState>, id: String) -> Result<Option<Conversation>, String> {
    let conn = &*state.conn.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT id, agent_id, title, created_at FROM conversations WHERE id = ?1",
    ).map_err(|e| e.to_string())?;

    let conversation: Option<Conversation> = stmt
        .query_row(params![id], row_to_conversation)
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(conversation)
}

#[tauri::command]
pub fn list_conversations(
    state: State<'_, DbState>,
    agent_id: String,
) -> Result<Vec<Conversation>, String> {
    let conn = &*state.conn.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT id, agent_id, title, created_at FROM conversations WHERE agent_id = ?1 ORDER BY created_at DESC, rowid DESC",
    ).map_err(|e| e.to_string())?;

    let conversations: Vec<Conversation> = stmt
        .query_map(params![agent_id], row_to_conversation)
        .map_err(|e| e.to_string())?
        .map(|r| r.map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(conversations)
}

#[tauri::command]
pub fn save_message(
    state: State<'_, DbState>,
    input: SaveMessageInput,
) -> Result<Message, String> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let plan_json = match &input.turn_plan_json {
        Some(p) => Some(serde_json::to_string(&p).map_err(|e| e.to_string())?),
        None => None,
    };

    let conn = &*state.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO messages (id, conversation_id, role, content, turn_plan_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, input.conversation_id, input.role, input.content, plan_json, now],
    )
    .map_err(|e| e.to_string())?;

    Ok(Message {
        id,
        conversation_id: input.conversation_id,
        role: input.role,
        content: input.content,
        turn_plan_json: input.turn_plan_json,
        created_at: now,
    })
}

#[tauri::command]
pub fn load_messages(
    state: State<'_, DbState>,
    conversation_id: String,
) -> Result<Vec<Message>, String> {
    let conn = &*state.conn.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT id, conversation_id, role, content, turn_plan_json, created_at FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC, rowid ASC",
    ).map_err(|e| e.to_string())?;

    let messages: Vec<Message> = stmt
        .query_map(params![conversation_id], row_to_message)
        .map_err(|e| e.to_string())?
        .map(|r| r.map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(messages)
}

#[cfg(test)]
mod conversation_history {
    //! Conversation history through Tauri's IPC layer: what the chat pane saves
    //! is what it reads back when the agent is reopened, in order and with the
    //! plan the assistant returned.

    use super::{create_conversation, get_conversation, list_conversations, load_messages, save_message};
    use crate::db::{init_db, DbState};
    use rusqlite::params;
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
    fn saved_messages_load_back_in_order() {
        let dir = std::env::temp_dir().join(format!("opifex-chat-{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("opifex.db");
        let state = init_db(&db_path).expect("init database");
        {
            let conn = state.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO agents (id, name, description, spec_json, model, is_starter)
                 VALUES (?1, ?2, NULL, ?3, ?4, 0)",
                params![
                    "agent-1",
                    "Support Triage",
                    r#"{"goal":"Triage support tickets","steps":[]}"#,
                    "ollama"
                ],
            )
            .expect("agent row");
        }

        let app = mock_builder()
            .manage::<DbState>(state)
            .invoke_handler(tauri::generate_handler![
                create_conversation,
                get_conversation,
                list_conversations,
                save_message,
                load_messages
            ])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");

        let agent_id = "agent-1".to_string();

        let conversation = invoke(
            &webview,
            "create_conversation",
            serde_json::json!({ "input": { "agentId": agent_id, "title": "Triage chat" } }),
        )
        .expect("created conversation");
        let conversation_id = conversation["id"]
            .as_str()
            .expect("conversation id")
            .to_string();

        let plan = serde_json::json!({
            "goal": "Triage support tickets by urgency",
            "steps": [{ "action": "Read the ticket", "inputs": [], "requiresApproval": false }],
            "tools": [],
            "knowledgeSources": [],
            "triggers": [],
            "outputs": []
        });

        invoke(
            &webview,
            "save_message",
            serde_json::json!({
                "input": {
                    "conversationId": conversation_id,
                    "role": "user",
                    "content": "Build a triage agent",
                    "turnPlanJson": null
                }
            }),
        )
        .expect("saved user message");
        invoke(
            &webview,
            "save_message",
            serde_json::json!({
                "input": {
                    "conversationId": conversation_id,
                    "role": "assistant",
                    "content": "Here is the plan",
                    "turnPlanJson": plan
                }
            }),
        )
        .expect("saved assistant message");

        // The pane the reopen path renders: both turns, in the order they were saved.
        let loaded = invoke(
            &webview,
            "load_messages",
            serde_json::json!({ "conversationId": conversation_id }),
        )
        .expect("loaded messages");
        let messages = loaded.as_array().expect("message list");
        assert_eq!(messages.len(), 2, "both turns load back");
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"], "Build a triage agent");
        assert_eq!(messages[0]["turnPlanJson"], serde_json::Value::Null);
        assert_eq!(messages[1]["role"], "assistant");
        assert_eq!(messages[1]["content"], "Here is the plan");
        assert_eq!(
            messages[1]["turnPlanJson"], plan,
            "the plan the assistant returned comes back with its message"
        );

        let fetched = invoke(
            &webview,
            "get_conversation",
            serde_json::json!({ "id": conversation_id }),
        )
        .expect("fetched conversation");
        assert_eq!(fetched["title"], "Triage chat");
        assert_eq!(fetched["agentId"], agent_id.as_str());

        // A second conversation is newer, so it is the one the UI reopens.
        let newer = invoke(
            &webview,
            "create_conversation",
            serde_json::json!({ "input": { "agentId": agent_id, "title": "Second chat" } }),
        )
        .expect("created second conversation");
        let listed = invoke(
            &webview,
            "list_conversations",
            serde_json::json!({ "agentId": agent_id }),
        )
        .expect("listed conversations");
        let rows = listed.as_array().expect("conversation list");
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0]["id"], newer["id"],
            "the newest conversation is first"
        );

        // An unknown conversation is an empty history, not an error.
        let empty = invoke(
            &webview,
            "load_messages",
            serde_json::json!({ "conversationId": "missing" }),
        )
        .expect("empty history");
        assert_eq!(empty.as_array().map(|rows| rows.len()), Some(0));

        drop(app);
        std::fs::remove_dir_all(&dir).ok();
    }
}