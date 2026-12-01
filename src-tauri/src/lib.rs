mod agent;
mod e2b;
mod e2b_preview;
mod git_view;
mod local_context;
mod mcp;
mod mcp_provider;
pub mod mcp_stdio;
mod ssh_password;
mod ssh_remote;
mod terminal;
mod transfer;
mod web_search;
mod worktree;

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::Manager;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceExport {
    schema_version: u8,
    active_path: Option<String>,
    recent_paths: Vec<String>,
}

fn validate_workspace_export(value: &WorkspaceExport) -> Result<(), String> {
    if value.schema_version != 1
        || value.recent_paths.len() > 10
        || value
            .recent_paths
            .iter()
            .any(|path| path.trim().is_empty() || path.len() > 4096)
    {
        return Err("工作区配置格式无效：版本、项目数或路径不符合要求。".into());
    }
    if value.active_path.as_ref().is_some_and(|active| {
        !value
            .recent_paths
            .iter()
            .any(|path| path.eq_ignore_ascii_case(active))
    }) {
        return Err("当前工作区必须属于最近项目列表。".into());
    }
    Ok(())
}

#[tauri::command]
fn workspace_export_config(destination: String, state: WorkspaceExport) -> Result<(), String> {
    validate_workspace_export(&state)?;
    let path = PathBuf::from(destination);
    if path.file_name().is_none() {
        return Err("导出目标必须是文件路径。".into());
    }
    let bytes = serde_json::to_vec_pretty(&state).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("导出工作区配置失败：{e}"))
}

#[tauri::command]
fn workspace_import_config(source: String) -> Result<WorkspaceExport, String> {
    let metadata = fs::metadata(&source).map_err(|e| format!("无法读取所选配置：{e}"))?;
    if metadata.len() > 64 * 1024 {
        return Err("工作区配置文件超过 64 KiB。".into());
    }
    let bytes = fs::read(source).map_err(|e| format!("读取工作区配置失败：{e}"))?;
    let state: WorkspaceExport =
        serde_json::from_slice(&bytes).map_err(|e| format!("工作区配置 JSON 无效：{e}"))?;
    validate_workspace_export(&state)?;
    Ok(state)
}

#[tauri::command]
fn workspace_path_exists(path: String) -> bool {
    std::path::Path::new(&path).is_dir()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .setup(|app| {
            let config_path = app.path().app_config_dir()?.join("mcp-services.json");
            app.manage(mcp::McpGateway::new(config_path));
            app.manage(mcp_provider::McpProviderState::new(
                app.path().app_config_dir()?.join("mcp-provider.json"),
            ));
            let app_config_dir = app.path().app_config_dir()?;
            let task_dir = app_config_dir.join("agent-tasks");
            let context_dir = app_config_dir.join("workspace-context");
            app.manage(agent::AgentGateway::new(
                app_config_dir.join("agent-provider.json"),
                task_dir,
                context_dir.clone(),
            ));
            app.manage(e2b::E2bGateway::new(
                app_config_dir.join("e2b-settings.json"),
            ));
            app.manage(ssh_remote::SshGateway::new(
                app_config_dir.join("ssh-settings.json"),
            ));
            app.manage(worktree::WorktreeGateway::new(
                app_config_dir.join("worktree-registry"),
            ));
            app.manage(local_context::LocalContextGateway::new(context_dir));
            app.manage(terminal::TerminalState);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_path_exists,
            workspace_export_config,
            workspace_import_config,
            mcp::mcp_list_services,
            mcp::mcp_save_service,
            mcp::mcp_remove_service,
            mcp::mcp_connect,
            mcp::mcp_disconnect,
            mcp::mcp_list_capabilities,
            mcp::mcp_prepare_tool_call,
            mcp::mcp_set_agent_tool_enabled,
            mcp::mcp_prepare_resource_read,
            mcp::mcp_resolve_approval,
            mcp::mcp_list_history,
            mcp_provider::mcp_provider_start,
            mcp_provider::mcp_provider_set_workspace,
            mcp_provider::mcp_provider_status,
            mcp_provider::mcp_provider_stop,
            mcp_provider::mcp_provider_rotate_token,
            agent::agent_get_provider,
            agent::agent_configure_provider,
            agent::agent_clear_provider_key,
            agent::agent_decompose_goal,
            agent::agent_start,
            agent::agent_import_remote_files,
            agent::agent_cancel,
            agent::agent_resolve_approval,
            agent::agent_list_tasks,
            agent::agent_get_events,
            agent::agent_get_review,
            agent::agent_restore_file,
            agent::agent_accept_task,
            e2b::e2b_get_config,
            e2b::e2b_configure,
            e2b::e2b_clear_key,
            e2b::e2b_create_sandbox,
            e2b::e2b_connect_sandbox,
            e2b::e2b_run_command,
            e2b::e2b_kill_sandbox,
            e2b::e2b_preview_start,
            e2b::e2b_preview_stop,
            e2b::e2b_preview_transfer,
            e2b::e2b_preview_download,
            e2b::e2b_download_transfer,
            e2b::e2b_upload_transfer,
            ssh_remote::ssh_get_config,
            ssh_remote::ssh_configure,
            ssh_remote::ssh_set_password,
            ssh_remote::ssh_check_connection,
            ssh_remote::ssh_run_command,
            ssh_remote::ssh_preview_start,
            ssh_remote::ssh_preview_stop,
            ssh_remote::ssh_preview_transfer,
            ssh_remote::ssh_upload_transfer,
            ssh_remote::ssh_preview_download,
            ssh_remote::ssh_download_transfer,
            git_view::git_view_status,
            git_view::git_view_diff,
            git_view::git_view_staged_diff,
            git_view::git_view_stage,
            git_view::git_view_unstage,
            git_view::git_view_commit,
            git_view::git_view_root,
            terminal::terminal_run_local,
            worktree::worktree_create,
            worktree::worktree_get_review,
            worktree::worktree_stage_all,
            worktree::worktree_unstage_all,
            worktree::worktree_commit,
            worktree::worktree_merge,
            worktree::worktree_remove,
            local_context::local_index_build,
            local_context::local_index_search,
            local_context::local_symbol_search,
            local_context::local_index_summary,
            local_context::local_index_delete,
            local_context::local_memory_get,
            local_context::local_memory_save,
            local_context::local_memory_delete,
            local_context::local_index_get_excludes,
            local_context::local_index_save_excludes,
            local_context::local_memory_export,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Cupbox Workstation")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Some(gateway) = app.try_state::<agent::AgentGateway>() {
                    gateway.shutdown();
                }
                if let Some(gateway) = app.try_state::<mcp::McpGateway>() {
                    tauri::async_runtime::block_on(gateway.shutdown());
                }
                if let Some(provider) = app.try_state::<mcp_provider::McpProviderState>() {
                    tauri::async_runtime::block_on(provider.shutdown());
                }
                if let Some(gateway) = app.try_state::<e2b::E2bGateway>() {
                    gateway.clear_runtime_secrets();
                }
                if let Some(gateway) = app.try_state::<ssh_remote::SshGateway>() {
                    tauri::async_runtime::block_on(gateway.shutdown());
                }
            }
        });
}

pub async fn run_mcp_stdio() -> Result<(), String> {
    mcp_stdio::run_stdio_proxy().await
}
