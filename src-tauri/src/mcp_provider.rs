use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use axum::{
    body::Body,
    extract::State as AxumState,
    http::{header::AUTHORIZATION, HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::get,
    Router,
};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
    transport::streamable_http_server::session::local::LocalSessionManager,
    ServerHandler,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};
use tokio::{net::TcpListener, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use crate::{agent::AgentGateway, mcp::McpGateway};

const PROVIDER_PORT: u16 = 47_832;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProviderConfig {
    schema_version: u8,
    token: String,
}

struct RunningServer {
    shutdown: CancellationToken,
    task: JoinHandle<()>,
}

struct ProviderInner {
    token: String,
    workspace: Option<String>,
    server: Option<RunningServer>,
}

pub struct McpProviderState {
    config_path: PathBuf,
    inner: Arc<Mutex<ProviderInner>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub running: bool,
    pub url: String,
    pub token: String,
    pub stdio_command: String,
}

impl McpProviderState {
    pub fn new(config_path: PathBuf) -> Self {
        let token = fs::read_to_string(&config_path)
            .ok()
            .and_then(|text| serde_json::from_str::<ProviderConfig>(&text).ok())
            .filter(|config| config.schema_version == 1 && !config.token.trim().is_empty())
            .map(|config| config.token)
            .unwrap_or_default();
        Self {
            config_path,
            inner: Arc::new(Mutex::new(ProviderInner {
                token,
                workspace: None,
                server: None,
            })),
        }
    }

    fn token(&self) -> Result<String, String> {
        self.inner
            .lock()
            .map(|inner| inner.token.clone())
            .map_err(|_| "MCP Provider 状态不可用".to_owned())
    }

    fn workspace(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| inner.workspace.clone())
    }

    fn persist_token(&self, token: &str) -> Result<(), String> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).map_err(|_| "无法创建 MCP Provider 配置目录".to_owned())?;
        }
        let config = ProviderConfig {
            schema_version: 1,
            token: token.to_owned(),
        };
        let bytes = serde_json::to_vec_pretty(&config)
            .map_err(|_| "无法序列化 MCP Provider 配置".to_owned())?;
        fs::write(&self.config_path, bytes).map_err(|_| "无法保存 MCP Provider 配置".to_owned())
    }

    pub async fn start(&self, app: AppHandle) -> Result<ProviderStatus, String> {
        let token = self.token()?;
        let token = if token.is_empty() {
            let generated = uuid::Uuid::new_v4().to_string();
            self.persist_token(&generated)?;
            if let Ok(mut inner) = self.inner.lock() {
                inner.token = generated.clone();
            }
            generated
        } else {
            token
        };

        if self
            .inner
            .lock()
            .map_err(|_| "MCP Provider 状态不可用")?
            .server
            .is_some()
        {
            return Ok(self.status_with_app(&app)?);
        }

        let listener = TcpListener::bind(("127.0.0.1", PROVIDER_PORT))
            .await
            .map_err(|_| {
                format!("本机 MCP 端口 {PROVIDER_PORT} 无法监听，请检查端口占用后重试。")
            })?;

        let cancel = CancellationToken::new();
        let service_app = app.clone();
        let service = rmcp::transport::streamable_http_server::tower::StreamableHttpService::new(
            move || Ok(CupboxMcpServer::new(service_app.clone())),
            LocalSessionManager::default().into(),
            rmcp::transport::streamable_http_server::tower::StreamableHttpServerConfig::default()
                .with_cancellation_token(cancel.child_token()),
        );

        let router = Router::new()
            .route("/health", get(|| async { "Cupbox MCP is running" }))
            .nest_service("/mcp", service)
            .layer(middleware::from_fn_with_state(
                self.inner.clone(),
                authenticate,
            ));
        let task_cancel = cancel.clone();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(task_cancel.cancelled_owned())
                .await;
        });
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "MCP Provider 状态不可用".to_owned())?;
        inner.server = Some(RunningServer {
            shutdown: cancel,
            task,
        });
        drop(inner);
        Ok(self.status_with_token(token, true, Some(&app)))
    }

    pub fn status(&self) -> Result<ProviderStatus, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "MCP Provider 状态不可用".to_owned())?;
        Ok(self.status_with_token(inner.token.clone(), inner.server.is_some(), None))
    }

    pub fn status_with_app(&self, app: &AppHandle) -> Result<ProviderStatus, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "MCP Provider 状态不可用".to_owned())?;
        Ok(self.status_with_token(inner.token.clone(), inner.server.is_some(), Some(app)))
    }

    fn status_with_token(
        &self,
        token: String,
        running: bool,
        _app: Option<&AppHandle>,
    ) -> ProviderStatus {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(PathBuf::from))
            .map(|path| path.join("cupbox-mcp.exe"))
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|| "cupbox-mcp.exe".to_owned());
        ProviderStatus {
            running,
            url: format!("http://127.0.0.1:{PROVIDER_PORT}/mcp"),
            token,
            stdio_command: exe,
        }
    }

    pub fn rotate_token(&self, app: &AppHandle) -> Result<ProviderStatus, String> {
        let token = uuid::Uuid::new_v4().to_string();
        self.persist_token(&token)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "MCP Provider 状态不可用".to_owned())?;
        inner.token = token.clone();
        Ok(self.status_with_token(token, inner.server.is_some(), Some(app)))
    }

    pub async fn stop(&self, app: &AppHandle) -> Result<ProviderStatus, String> {
        let running = self
            .inner
            .lock()
            .map_err(|_| "MCP Provider 状态不可用".to_owned())?
            .server
            .take();
        if let Some(server) = running {
            server.shutdown.cancel();
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), server.task).await;
        }
        self.status_with_app(app)
    }

    pub async fn shutdown(&self) {
        let running = self
            .inner
            .lock()
            .ok()
            .and_then(|mut inner| inner.server.take());
        if let Some(server) = running {
            server.shutdown.cancel();
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), server.task).await;
        }
    }
}

async fn authenticate(
    AxumState(inner): AxumState<Arc<Mutex<ProviderInner>>>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    if !valid_host(request.headers()) || !valid_origin(request.headers()) {
        return Err(StatusCode::FORBIDDEN);
    }
    let expected = inner
        .lock()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .token
        .clone();
    let expected_header = format!("Bearer {expected}");
    if expected.is_empty()
        || request
            .headers()
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            != Some(expected_header.as_str())
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

fn valid_host(headers: &HeaderMap) -> bool {
    let Some(host) = headers.get("host").and_then(|value| value.to_str().ok()) else {
        return false;
    };
    let Ok(authority) = host.parse::<http::uri::Authority>() else {
        return false;
    };
    matches!(authority.host(), "127.0.0.1" | "localhost")
}

fn valid_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get("origin") else {
        return true;
    };
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    let Ok(origin) = reqwest::Url::parse(origin) else {
        return false;
    };
    origin.scheme() == "http"
        && origin.username().is_empty()
        && origin.password().is_none()
        && origin.path() == "/"
        && origin.query().is_none()
        && origin.fragment().is_none()
        && matches!(origin.host_str(), Some("127.0.0.1" | "localhost"))
}

#[derive(Clone)]
struct CupboxMcpServer {
    app: AppHandle,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct CallMcpToolArgs {
    /// Service ID returned by cupbox_list_tools.
    service_id: String,
    /// Tool name returned by cupbox_list_tools.
    tool_name: String,
    /// JSON object containing the external tool arguments.
    arguments: Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct TaskIdArgs {
    task_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PromptArgs {
    prompt: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SshCommandArgs {
    /// Shell command to run on Cupbox's currently configured SSH host.
    command: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct E2bCommandArgs {
    /// Command to run in the already-connected E2B sandbox.
    command: String,
    /// Absolute directory inside the sandbox.
    cwd: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct WebSearchArgs {
    /// Public web search query, at most 1 KiB.
    query: String,
    /// Maximum results, from 1 to 8. Defaults to 5.
    limit: Option<u8>,
}

impl CupboxMcpServer {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            tool_router: Self::tool_router(),
        }
    }
}

#[tool_router(router = tool_router)]
impl CupboxMcpServer {
    /// Get Cupbox MCP status and the currently connected tool count.
    #[tool]
    async fn cupbox_status(&self) -> String {
        let state = self.app.state::<McpProviderState>();
        let provider = state.status().ok();
        let tools = self
            .app
            .state::<McpGateway>()
            .agent_tool_catalog()
            .unwrap_or_default();
        serde_json::to_string(&json!({
            "application": "Cupbox Workstation",
            "providerRunning": provider.as_ref().is_some_and(|status| status.running),
            "mcpToolsAvailable": tools.len(),
            "httpUrl": provider.map(|status| status.url),
        }))
        .unwrap_or_else(|_| "{}".to_owned())
    }

    /// Search public web pages. Cupbox shows the query and waits for approval before sending it.
    #[tool]
    async fn cupbox_search_web(&self, params: Parameters<WebSearchArgs>) -> String {
        let query = params.0.query.trim().to_owned();
        if query.is_empty() || query.len() > 1024 {
            return "Search query must be non-empty and at most 1 KiB.".to_owned();
        }
        let limit = params.0.limit.unwrap_or(5).clamp(1, 8) as usize;
        if !self.approve(
            "外部 AI 请求搜索网页",
            json!({ "query": query, "limit": limit, "destination": "DuckDuckGo 公共网页搜索", "notice": "只发送搜索词；不会附带工作区文件、密钥或自动打开结果页。" }),
        ).await {
            return "Cupbox user denied the web search; no network request was sent.".to_owned();
        }
        match crate::web_search::search_web(&query, limit).await {
            Ok(results) => serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_owned()),
            Err(error) => error,
        }
    }

    /// List external MCP tools explicitly enabled for Cupbox Agent access.
    #[tool]
    async fn cupbox_list_tools(&self) -> String {
        let result = self
            .app
            .state::<McpGateway>()
            .agent_tool_catalog()
            .unwrap_or_default();
        serde_json::to_string(&result).unwrap_or_else(|_| "[]".to_owned())
    }

    /// Return the active Cupbox workspace path, if one is open.
    #[tool]
    async fn cupbox_get_workspace(&self) -> String {
        let workspace = self.app.state::<McpProviderState>().workspace();
        serde_json::to_string(&json!({ "workspace": workspace }))
            .unwrap_or_else(|_| "{}".to_owned())
    }

    /// List saved Agent task summaries. Cupbox asks before sharing project paths and file names.
    #[tool]
    async fn cupbox_list_tasks(&self) -> String {
        let agents = self.app.state::<AgentGateway>();
        if !self
            .approve(
                "外部 AI 请求读取 Agent 任务列表",
                json!({ "operation": "list_tasks" }),
            )
            .await
        {
            return "Cupbox user denied access to task summaries.".to_owned();
        }
        match crate::agent::agent_list_tasks_inner(&agents) {
            Ok(value) => serde_json::to_string(&value).unwrap_or_else(|_| "[]".to_owned()),
            Err(error) => error,
        }
    }

    /// Read events for a saved Agent task. Cupbox asks before sharing task content with this AI.
    #[tool]
    async fn cupbox_task_events(&self, params: Parameters<TaskIdArgs>) -> String {
        let task_id = params.0.task_id;
        if task_id.len() > 128 {
            return "Invalid task ID.".to_owned();
        }
        let agents = self.app.state::<AgentGateway>();
        if !self
            .approve(
                "外部 AI 请求读取 Agent 任务记录",
                json!({ "taskId": task_id }),
            )
            .await
        {
            return "Cupbox user denied access to task events.".to_owned();
        }
        match crate::agent::agent_get_events_inner(&task_id, &agents) {
            Ok(value) => serde_json::to_string(&value).unwrap_or_else(|_| "[]".to_owned()),
            Err(error) => error,
        }
    }

    /// Read before/after file diffs for a saved task. Cupbox asks before sharing source code.
    #[tool]
    async fn cupbox_task_diff(&self, params: Parameters<TaskIdArgs>) -> String {
        let task_id = params.0.task_id;
        if task_id.len() > 128 {
            return "Invalid task ID.".to_owned();
        }
        let agents = self.app.state::<AgentGateway>();
        if !self
            .approve(
                "外部 AI 请求读取 Agent 代码差异",
                json!({ "taskId": task_id }),
            )
            .await
        {
            return "Cupbox user denied access to task diffs.".to_owned();
        }
        match crate::agent::agent_get_review_inner(&task_id, &agents) {
            Ok(value) => bounded_json(&value),
            Err(error) => error,
        }
    }

    /// Read Git branch and changed paths for the active workspace. Cupbox asks before sharing them.
    #[tool]
    async fn cupbox_git_status(&self) -> String {
        let Some(workspace) = self.app.state::<McpProviderState>().workspace() else {
            return "No active Cupbox workspace.".to_owned();
        };
        if !self
            .approve(
                "外部 AI 请求读取当前项目 Git 状态",
                json!({ "workspace": workspace }),
            )
            .await
        {
            return "Cupbox user denied access to Git status.".to_owned();
        }
        match crate::git_view::git_view_status_inner(&workspace).await {
            Ok(value) => bounded_json(&value),
            Err(error) => error,
        }
    }

    /// Run a command on Cupbox's configured SSH host after showing the full command for approval.
    #[tool]
    async fn cupbox_ssh_run_command(&self, params: Parameters<SshCommandArgs>) -> String {
        let command = params.0.command;
        if command.trim().is_empty() || command.len() > 16_384 {
            return "Command must be non-empty and at most 16 KiB.".to_owned();
        }
        if !self
            .approve(
                "外部 AI 请求在 SSH 主机执行命令",
                json!({ "command": command }),
            )
            .await
        {
            return "Cupbox user denied the SSH command.".to_owned();
        }
        match crate::ssh_remote::ssh_run_command_inner(
            &command,
            &self.app.state::<crate::ssh_remote::SshGateway>(),
        )
        .await
        {
            Ok(value) => bounded_text(value),
            Err(error) => error,
        }
    }

    /// Run a command in the already-connected E2B sandbox after showing the command and cwd for approval.
    #[tool]
    async fn cupbox_e2b_run_command(&self, params: Parameters<E2bCommandArgs>) -> String {
        let args = params.0;
        if args.command.trim().is_empty() || args.command.len() > 16_384 {
            return "Command must be non-empty and at most 16 KiB.".to_owned();
        }
        if !self
            .approve(
                "外部 AI 请求在 E2B 沙箱执行命令",
                json!({ "command": args.command, "cwd": args.cwd }),
            )
            .await
        {
            return "Cupbox user denied the E2B command.".to_owned();
        }
        match crate::e2b::e2b_run_command_inner(
            &args.command,
            &args.cwd,
            &self.app.state::<crate::e2b::E2bGateway>(),
        )
        .await
        {
            Ok(value) => bounded_text(value),
            Err(error) => error,
        }
    }

    /// Start a local coding Agent task for the active workspace. Cupbox asks before sending the prompt.
    #[tool]
    async fn cupbox_start_agent_task(&self, params: Parameters<PromptArgs>) -> String {
        let prompt = params.0.prompt;
        if prompt.trim().is_empty() || prompt.len() > 32_000 {
            return "Prompt must be non-empty and at most 32 KB.".to_owned();
        }
        let Some(workspace) = self.app.state::<McpProviderState>().workspace() else {
            return "Open a Cupbox workspace first.".to_owned();
        };
        let agents = self.app.state::<AgentGateway>();
        let provider = match agents.provider_summary() {
            Ok(provider) if provider.has_key => provider,
            Ok(_) => {
                return "Enter the model API key in Cupbox first; the key is kept in memory.".into()
            }
            Err(error) => return error,
        };
        let preview = json!({ "workspace": workspace, "endpoint": provider.endpoint, "model": provider.model, "prompt": prompt });
        if !self.approve("外部 AI 请求启动编码任务", preview).await {
            return "Cupbox user denied the Agent task.".to_owned();
        }
        match crate::agent::agent_start_inner(
            workspace,
            prompt,
            "local".to_owned(),
            false,
            self.app.clone(),
            &agents,
        ) {
            Ok(task_id) => {
                serde_json::to_string(&json!({ "taskId": task_id, "status": "running" }))
                    .unwrap_or_else(|_| task_id)
            }
            Err(error) => error,
        }
    }

    /// Cancel a running Agent task. Cupbox asks before cancelling it.
    #[tool]
    async fn cupbox_cancel_task(&self, params: Parameters<TaskIdArgs>) -> String {
        let task_id = params.0.task_id;
        if task_id.len() > 128 {
            return "Invalid task ID.".to_owned();
        }
        let agents = self.app.state::<AgentGateway>();
        if !self
            .approve("外部 AI 请求取消 Agent 任务", json!({ "taskId": task_id }))
            .await
        {
            return "Cupbox user denied task cancellation.".to_owned();
        }
        match crate::agent::agent_cancel_inner(&task_id, &agents) {
            Ok(()) => "Task cancellation requested.".to_owned(),
            Err(error) => error,
        }
    }

    /// Call a connected MCP tool. Cupbox displays the exact request and waits for approval.
    #[tool]
    async fn cupbox_call_tool(&self, params: Parameters<CallMcpToolArgs>) -> String {
        self.call_connected_tool(params.0).await
    }
}

impl CupboxMcpServer {
    async fn approve(&self, title: &str, preview: Value) -> bool {
        self.app
            .state::<AgentGateway>()
            .request_external_approval(&self.app, "external", title, preview)
            .await
            .unwrap_or(false)
    }

    async fn call_connected_tool(&self, params: CallMcpToolArgs) -> String {
        if params.service_id.len() > 128 || params.tool_name.len() > 128 {
            return "Invalid service ID or tool name.".to_owned();
        }
        if !params.arguments.is_object() {
            return "Tool arguments must be a JSON object.".to_owned();
        }
        let preview = match crate::mcp::mcp_prepare_agent_tool_call(
            params.service_id.clone(),
            params.tool_name.clone(),
            params.arguments,
            &self.app.state::<McpGateway>(),
        ) {
            Ok(preview) => preview,
            Err(error) => return error,
        };
        let agents = self.app.state::<AgentGateway>();
        let approved = agents
            .request_external_approval(
                &self.app,
                "mcp",
                &format!("外部 AI 请求调用 MCP 工具：{}", preview.target),
                json!({
                    "service": preview.service_name,
                    "tool": preview.target,
                    "arguments": preview.preview,
                }),
            )
            .await;
        let approved = match approved {
            Ok(approved) => approved,
            Err(error) => {
                let _ = crate::mcp::mcp_resolve_approval_inner(
                    preview.id,
                    false,
                    &self.app.state::<McpGateway>(),
                )
                .await;
                return error;
            }
        };
        match crate::mcp::mcp_resolve_approval_inner(
            preview.id,
            approved,
            &self.app.state::<McpGateway>(),
        )
        .await
        {
            Ok(value) => serde_json::to_string(&value).unwrap_or_else(|_| "null".to_owned()),
            Err(error) => error,
        }
    }
}

fn bounded_json<T: Serialize>(value: &T) -> String {
    match serde_json::to_vec(value) {
        Ok(bytes) if bytes.len() <= 1_000_000 => String::from_utf8(bytes)
            .unwrap_or_else(|_| "Unable to encode Cupbox result.".to_owned()),
        _ => "Cupbox result exceeded the 1 MB response limit.".to_owned(),
    }
}

fn bounded_text(value: String) -> String {
    const MAX: usize = 1_000_000;
    if value.len() <= MAX {
        value
    } else {
        let mut end = MAX;
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}\n[output truncated at 1 MB]", &value[..end])
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for CupboxMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("cupbox-workstation", env!("CARGO_PKG_VERSION")),
        )
    }
}

#[tauri::command]
pub async fn mcp_provider_start(
    app: AppHandle,
    state: State<'_, McpProviderState>,
) -> Result<ProviderStatus, String> {
    state.start(app).await
}

#[tauri::command]
pub fn mcp_provider_set_workspace(
    workspace: Option<String>,
    state: State<'_, McpProviderState>,
) -> Result<(), String> {
    let canonical = workspace
        .map(|path| {
            let resolved = fs::canonicalize(path).map_err(|_| "工作区路径不可用".to_owned())?;
            if !resolved.is_dir() {
                return Err("工作区不是有效目录".to_owned());
            }
            Ok::<_, String>(resolved.to_string_lossy().to_string())
        })
        .transpose()?;
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| "MCP Provider 状态不可用".to_owned())?;
    inner.workspace = canonical;
    Ok(())
}

#[tauri::command]
pub fn mcp_provider_status(
    app: AppHandle,
    state: State<'_, McpProviderState>,
) -> Result<ProviderStatus, String> {
    state.status_with_app(&app)
}

#[tauri::command]
pub async fn mcp_provider_stop(
    app: AppHandle,
    state: State<'_, McpProviderState>,
) -> Result<ProviderStatus, String> {
    state.stop(&app).await
}

#[tauri::command]
pub fn mcp_provider_rotate_token(
    app: AppHandle,
    state: State<'_, McpProviderState>,
) -> Result<ProviderStatus, String> {
    state.rotate_token(&app)
}
