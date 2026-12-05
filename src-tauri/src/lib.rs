use crate::commands::{
    create_agent, delete_agent, duplicate_agent, export_agent, get_agent, import_agent, list_agents,
    load_user_agents, rename_agent,
    ollama_chat, ollama_chat_stream,
    ollama_get_default_model, ollama_list_models, ollama_pull_model, ollama_set_default_model,
    seed_starter_agents, update_agent,
    create_conversation, get_conversation, list_conversations, load_messages, save_message,
    save_plan_version, list_plan_versions, restore_plan_version,
    ollama_get_provider, ollama_set_provider, ollama_get_api_key, ollama_set_api_key,
    write_file, read_file,
    add_template_source, list_template_sources, fetch_templates, install_template,
    list_installed_templates,
    create_connector, get_connector, list_connectors, update_connector, delete_connector,
    grant_connector, revoke_connector, list_connector_grants, check_tool_approval,
    pin_agent_data, run_agent_graph, simulate_agent_graph, unpin_agent_data, get_pinned_data, get_run_status,
    create_skill, list_skills,
    create_knowledge_source, list_knowledge_sources,
    create_trigger, list_triggers,
    create_subagent, list_subagents,
    list_abilities, toggle_ability,
    create_channel, list_channels,
};
use crate::db::init_db;
use std::path::PathBuf;
use tauri::Manager;

mod commands;
mod db;

fn app_data_dir() -> Result<PathBuf, String> {
    if cfg!(target_os = "windows") {
        std::env::var("APPDATA")
            .map(|p| PathBuf::from(p).join("Opifex"))
            .map_err(|_| "APPDATA environment variable not set".to_string())
    } else if cfg!(target_os = "macos") {
        std::env::var("HOME")
            .map(|p| PathBuf::from(p).join("Library/Application Support/Opifex"))
            .map_err(|_| "HOME environment variable not set".to_string())
    } else {
        std::env::var("HOME")
            .map(|p| PathBuf::from(p).join(".local/share/Opifex"))
            .map_err(|_| "HOME environment variable not set".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_log::Builder::new().build())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_fs::init())
    .setup(|app| {
      let data_dir = app_data_dir().expect("Failed to resolve app data directory");
      let db_path = data_dir.join("opifex.db");
      let db_state = init_db(&db_path).expect("Failed to initialize database");
      // Seed before the window exists, so the first list_agents already has the
      // starters; the seed's own guard makes a relaunch a no-op rather than a
      // second set of rows. A bad seed should not stop the app from opening.
      if let Err(err) = crate::commands::seed_starter_rows(&db_state) {
        log::error!("Failed to seed starter agents: {err}");
      }
      app.manage(db_state);
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      create_agent,
      get_agent,
      list_agents,
      update_agent,
      rename_agent,
      duplicate_agent,
      delete_agent,
      export_agent,
      import_agent,
      seed_starter_agents,
      load_user_agents,
      ollama_list_models,
      ollama_pull_model,
      ollama_chat,
      ollama_chat_stream,
      ollama_get_default_model,
      ollama_set_default_model,
      ollama_get_provider,
      ollama_set_provider,
      ollama_get_api_key,
      ollama_set_api_key,
      create_conversation,
      get_conversation,
      list_conversations,
      load_messages,
      save_message,
      save_plan_version,
      list_plan_versions,
      restore_plan_version,
      write_file,
      read_file,
      add_template_source,
      list_template_sources,
      fetch_templates,
      install_template,
      list_installed_templates,
      create_connector,
      get_connector,
      list_connectors,
      update_connector,
      delete_connector,
      grant_connector,
      revoke_connector,
      list_connector_grants,
      check_tool_approval,
      pin_agent_data,
      run_agent_graph,
      simulate_agent_graph,
      unpin_agent_data,
      get_pinned_data,
      get_run_status,
      create_skill,
      list_skills,
      create_knowledge_source,
      list_knowledge_sources,
      create_trigger,
      list_triggers,
      create_subagent,
      list_subagents,
      list_abilities,
      toggle_ability,
      create_channel,
      list_channels,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
