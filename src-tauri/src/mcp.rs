use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    process::Stdio,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use process_wrap::tokio::CommandWrap;
#[cfg(windows)]
use process_wrap::tokio::JobObject;
use rmcp::{
    model::{CallToolRequestParams, ReadResourceRequestParams},
    service::{RoleClient, RunningService},
    transport::{which_command, TokioChildProcess},
    ServiceExt,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{Manager, State};
use tokio::sync::{watch, Mutex as AsyncMutex};

const CONFIG_VERSION: u32 = 1;
const HISTORY_LIMIT: usize = 100;
const LIST_PAGE_LIMIT: usize = 32;
const CAPABILITY_ITEMS_LIMIT: usize = 256;
const TEXT_LIMIT_CHARS: usize = 16_384;
const SCHEMA_LIMIT_BYTES: usize = 65_536;
const RESULT_LIMIT_BYTES: usize = 1_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDefinition {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub cwd: Option<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub secret_keys: Vec<String>,
    #[serde(default)]
    pub agent_tools: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSummary {
    #[serde(flatten)]
    pub definition: ServiceDefinition,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSummary {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceSummary {
    pub uri: String,
    pub name: String,
    pub description: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptArgumentSummary {
    pub name: String,
    pub description: Option<String>,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptSummary {
    pub name: String,
    pub description: Option<String>,
    pub arguments: Vec<PromptArgumentSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub tools: Vec<ToolSummary>,
    pub resources: Vec<ResourceSummary>,
    pub prompts: Vec<PromptSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMcpTool {
    pub function_name: String,
    pub service_id: String,
    pub service_name: String,
    pub tool_name: String,
    pub description: Option<String>,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalPreview {
    pub id: String,
    pub service_id: String,
    pub service_name: String,
    pub kind: String,
    pub target: String,
    pub preview: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRecord {
    pub id: String,
    pub service_id: String,
    pub service_name: String,
    pub kind: String,
    pub target: String,
    pub decision: String,
    pub status: String,
    pub created_at: String,
    pub summary: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigFile {
    schema_version: u32,
    services: Vec<ServiceDefinition>,
}

struct McpSession {
    client: Arc<AsyncMutex<RunningService<RoleClient, ()>>>,
    capabilities: Capabilities,
    cancel: watch::Sender<bool>,
    generation: u64,
    _secrets: HashMap<String, String>,
}

enum PendingOperation {
    Tool {
        service_id: String,
        service_name: String,
        target: String,
        arguments: Map<String, Value>,
    },
    Resource {
        service_id: String,
        service_name: String,
        target: String,
    },
}

struct GatewayInner {
    services: HashMap<String, ServiceDefinition>,
    sessions: HashMap<String, McpSession>,
    connecting: HashMap<String, watch::Sender<bool>>,
    pending: HashMap<String, PendingOperation>,
    history: Vec<ApprovalRecord>,
    errors: HashMap<String, String>,
}

pub struct McpGateway {
    config_path: PathBuf,
    inner: Mutex<GatewayInner>,
    next_id: AtomicU64,
}

impl McpGateway {
    pub fn new(config_path: PathBuf) -> Self {
        let services = read_config(&config_path)
            .unwrap_or_default()
            .into_iter()
            .map(|service| (service.id.clone(), service))
            .collect();
        Self {
            config_path,
            inner: Mutex::new(GatewayInner {
                services,
                sessions: HashMap::new(),
                connecting: HashMap::new(),
                pending: HashMap::new(),
                history: Vec::new(),
                errors: HashMap::new(),
            }),
            next_id: AtomicU64::new(1),
        }
    }

    fn id(&self) -> String {
        format!("mcp-{}", self.next_id.fetch_add(1, Ordering::Relaxed))
    }

    fn prepare_tool_call(
        &self,
        service_id: String,
        name: String,
        arguments: Value,
        require_agent_opt_in: bool,
    ) -> Result<ApprovalPreview, String> {
        if name.trim().is_empty() {
            return Err("工具名称不能为空".to_owned());
        }
        let arguments = arguments
            .as_object()
            .cloned()
            .ok_or("工具参数必须是 JSON 对象".to_owned())?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
        let service = inner
            .services
            .get(&service_id)
            .ok_or("MCP 服务配置不存在".to_owned())?;
        if require_agent_opt_in && !service.agent_tools.iter().any(|tool| tool == &name) {
            return Err("该 MCP 工具未启用 Agent 访问".to_owned());
        }
        let session = inner
            .sessions
            .get(&service_id)
            .ok_or("MCP 服务尚未连接".to_owned())?;
        if !session
            .capabilities
            .tools
            .iter()
            .any(|tool| tool.name == name)
        {
            return Err("该工具不在已发现清单中".to_owned());
        }
        let service_name = service.name.clone();
        let id = self.id();
        let preview = serde_json::to_value(&arguments).unwrap_or(Value::Null);
        inner.pending.insert(
            id.clone(),
            PendingOperation::Tool {
                service_id: service_id.clone(),
                service_name: service_name.clone(),
                target: name.clone(),
                arguments,
            },
        );
        Ok(ApprovalPreview {
            id,
            service_id,
            service_name,
            kind: "tool".to_owned(),
            target: name,
            preview,
        })
    }

    pub fn agent_tool_catalog(&self) -> Result<Vec<AgentMcpTool>, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
        let mut result = Vec::new();
        let mut names = HashSet::new();
        for (service_id, session) in &inner.sessions {
            let Some(service) = inner.services.get(service_id) else {
                continue;
            };
            for tool in &session.capabilities.tools {
                if !service
                    .agent_tools
                    .iter()
                    .any(|enabled| enabled == &tool.name)
                {
                    continue;
                }
                let service_tag: String = service_id
                    .chars()
                    .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .take(12)
                    .collect();
                let tool_tag: String = tool
                    .name
                    .chars()
                    .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .take(44)
                    .collect();
                let function_name = format!("mcp_{service_tag}_{tool_tag}");
                if names.insert(function_name.clone()) {
                    result.push(AgentMcpTool {
                        function_name,
                        service_id: service_id.clone(),
                        service_name: service.name.clone(),
                        tool_name: tool.name.clone(),
                        description: tool.description.clone(),
                        input_schema: tool.input_schema.clone(),
                    });
                }
            }
        }
        Ok(result)
    }

    fn persist(&self, services: &HashMap<String, ServiceDefinition>) -> Result<(), String> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).map_err(|_| "无法创建 MCP 配置目录".to_owned())?;
        }
        let config = ConfigFile {
            schema_version: CONFIG_VERSION,
            services: services.values().cloned().collect(),
        };
        let bytes =
            serde_json::to_vec_pretty(&config).map_err(|_| "无法序列化 MCP 配置".to_owned())?;
        fs::write(&self.config_path, bytes).map_err(|_| "无法保存 MCP 配置".to_owned())
    }

    fn record(&self, record: ApprovalRecord) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.history.push(record);
            if inner.history.len() > HISTORY_LIMIT {
                let excess = inner.history.len() - HISTORY_LIMIT;
                inner.history.drain(0..excess);
            }
        }
    }

    pub async fn shutdown(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            for sender in inner.connecting.values() {
                let _ = sender.send(true);
            }
            inner.connecting.clear();
            inner.pending.clear();
            let sessions = inner
                .sessions
                .drain()
                .map(|(_, session)| session)
                .collect::<Vec<_>>();
            drop(inner);
            for session in sessions {
                let _ = session.cancel.send(true);
                if let Ok(mut client) =
                    tokio::time::timeout(std::time::Duration::from_secs(2), session.client.lock())
                        .await
                {
                    let _ = client
                        .close_with_timeout(std::time::Duration::from_secs(2))
                        .await;
                }
            }
        }
    }
}

fn read_config(path: &PathBuf) -> Option<Vec<ServiceDefinition>> {
    let text = fs::read_to_string(path).ok()?;
    let config: ConfigFile = serde_json::from_str(&text).ok()?;
    if config.schema_version != CONFIG_VERSION {
        return None;
    }
    Some(
        config
            .services
            .into_iter()
            .map(sanitize_definition)
            .collect(),
    )
}

fn sanitize_definition(mut definition: ServiceDefinition) -> ServiceDefinition {
    let secret_keys: HashSet<String> = definition
        .secret_keys
        .iter()
        .map(|key| key.to_lowercase())
        .collect();
    definition
        .env
        .retain(|key, _| !secret_keys.contains(&key.to_lowercase()));
    definition.secret_keys.sort();
    definition.secret_keys.dedup();
    definition
}

fn validate_definition(definition: &ServiceDefinition) -> Result<(), String> {
    if definition.id.trim().is_empty()
        || definition.name.trim().is_empty()
        || definition.command.trim().is_empty()
        || definition.id.len() > 128
        || definition.name.chars().count() > 128
        || definition.command.len() > 4096
    {
        return Err("服务 ID、名称和命令不能为空且长度需在限制内".to_owned());
    }
    if definition.command.contains('\n') || definition.command.contains('\r') {
        return Err("命令不能包含换行符".to_owned());
    }
    if definition.args.len() > 128
        || definition.env.len() > 128
        || definition.secret_keys.len() > 128
    {
        return Err("服务参数或环境变量数量超出限制".to_owned());
    }
    if definition.args.iter().any(|arg| arg.len() > 4096) {
        return Err("单个启动参数超出长度限制".to_owned());
    }
    if definition.env.iter().any(|(key, value)| {
        key.is_empty() || key.contains('=') || key.contains('\0') || value.contains('\0')
    }) || definition
        .secret_keys
        .iter()
        .any(|key| key.is_empty() || key.contains('=') || key.contains('\0'))
    {
        return Err("环境变量名称或值格式无效".to_owned());
    }
    Ok(())
}

fn safe_status(definition: ServiceDefinition, inner: &GatewayInner) -> ServiceSummary {
    let status = if inner.sessions.contains_key(&definition.id) {
        "connected"
    } else if inner.connecting.contains_key(&definition.id) {
        "connecting"
    } else if inner.errors.contains_key(&definition.id) {
        "error"
    } else {
        "disconnected"
    };
    ServiceSummary {
        error: inner.errors.get(&definition.id).cloned(),
        definition,
        status: status.to_owned(),
    }
}

fn timestamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("unix-ms:{}", elapsed.as_millis())
}

#[tauri::command]
pub fn mcp_list_services(state: State<'_, McpGateway>) -> Result<Vec<ServiceSummary>, String> {
    let inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    let mut services: Vec<_> = inner
        .services
        .values()
        .cloned()
        .map(|service| safe_status(service, &inner))
        .collect();
    services.sort_by(|a, b| {
        a.definition
            .name
            .to_lowercase()
            .cmp(&b.definition.name.to_lowercase())
    });
    Ok(services)
}

#[tauri::command]
pub fn mcp_save_service(
    mut definition: ServiceDefinition,
    state: State<'_, McpGateway>,
) -> Result<(), String> {
    validate_definition(&definition)?;
    definition = sanitize_definition(definition);
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    if inner.sessions.contains_key(&definition.id) || inner.connecting.contains_key(&definition.id)
    {
        return Err("请先断开服务，再修改配置".to_owned());
    }
    if let Some(existing) = inner.services.get(&definition.id) {
        if existing.name != definition.name
            && inner.services.values().any(|item| {
                item.id != definition.id && item.name.eq_ignore_ascii_case(&definition.name)
            })
        {
            return Err("服务名称已存在".to_owned());
        }
    } else if inner
        .services
        .values()
        .any(|item| item.name.eq_ignore_ascii_case(&definition.name))
    {
        return Err("服务名称已存在".to_owned());
    }
    let mut candidate = inner.services.clone();
    candidate.insert(definition.id.clone(), definition);
    state.persist(&candidate)?;
    inner.services = candidate;
    Ok(())
}

#[tauri::command]
pub fn mcp_remove_service(service_id: String, state: State<'_, McpGateway>) -> Result<(), String> {
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    if inner.sessions.contains_key(&service_id) || inner.connecting.contains_key(&service_id) {
        return Err("请先断开服务，再移除配置".to_owned());
    }
    let mut candidate = inner.services.clone();
    candidate.remove(&service_id);
    state.persist(&candidate)?;
    inner.services = candidate;
    inner.errors.remove(&service_id);
    inner.pending.retain(|_, op| match op {
        PendingOperation::Tool {
            service_id: pending_service,
            ..
        }
        | PendingOperation::Resource {
            service_id: pending_service,
            ..
        } => pending_service != &service_id,
    });
    Ok(())
}

#[tauri::command]
pub async fn mcp_connect(
    service_id: String,
    secret_env: HashMap<String, String>,
    app: tauri::AppHandle,
    state: State<'_, McpGateway>,
) -> Result<Capabilities, String> {
    let (definition, cancel_tx, cancel_rx, generation) = {
        let mut inner = state
            .inner
            .lock()
            .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
        if inner.sessions.contains_key(&service_id) || inner.connecting.contains_key(&service_id) {
            return Err("该服务已经连接或正在连接".to_owned());
        }
        let definition = inner
            .services
            .get(&service_id)
            .cloned()
            .ok_or("找不到该 MCP 服务")?;
        if secret_env.keys().any(|key| {
            !definition
                .secret_keys
                .iter()
                .any(|secret_key| secret_key.eq_ignore_ascii_case(key))
        }) {
            return Err("连接参数包含未声明的敏感变量".to_owned());
        }
        if secret_env.values().any(|value| value.contains('\0')) {
            return Err("敏感环境变量值格式无效".to_owned());
        }
        let (cancel_tx, cancel_rx) = watch::channel(false);
        inner
            .connecting
            .insert(service_id.clone(), cancel_tx.clone());
        inner.errors.remove(&service_id);
        let generation = state.next_id.fetch_add(1, Ordering::Relaxed);
        (definition, cancel_tx, cancel_rx, generation)
    };
    let result = create_session(definition, secret_env, cancel_rx, generation).await;
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    let still_current = inner
        .connecting
        .get(&service_id)
        .is_some_and(|sender| sender.same_channel(&cancel_tx));
    if still_current {
        inner.connecting.remove(&service_id);
    }
    match result {
        Ok(session) => {
            if !still_current || *cancel_tx.borrow() {
                return Err("连接已取消".to_owned());
            }
            let capabilities = session.capabilities.clone();
            let client = session.client.clone();
            let connected_id = service_id.clone();
            inner.errors.remove(&service_id);
            inner.sessions.insert(service_id, session);
            drop(inner);
            tauri::async_runtime::spawn(async move {
                watch_session_exit(app, connected_id, generation, client).await;
            });
            Ok(capabilities)
        }
        Err(error) => {
            if still_current {
                inner.errors.insert(service_id, error.clone());
            }
            Err(error)
        }
    }
}

async fn create_session(
    definition: ServiceDefinition,
    secret_env: HashMap<String, String>,
    mut cancel_rx: watch::Receiver<bool>,
    generation: u64,
) -> Result<McpSession, String> {
    let mut command = which_command(&definition.command)
        .map_err(|_| "找不到启动程序，请检查路径或系统 PATH".to_owned())?;
    command.args(&definition.args);
    if let Some(cwd) = definition
        .cwd
        .as_deref()
        .filter(|cwd| !cwd.trim().is_empty())
    {
        command.current_dir(cwd);
    }
    for (key, value) in &definition.env {
        command.env(key, value);
    }
    for (key, value) in &secret_env {
        command.env(key, value);
    }
    let mut command = CommandWrap::from(command);
    #[cfg(windows)]
    command.wrap(JobObject);
    let transport = TokioChildProcess::builder(command)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 MCP 服务，请检查程序路径和权限".to_owned())?
        .0;
    let client = tokio::select! {
        _ = cancel_rx.changed() => return Err("连接已取消".to_owned()),
        result = ().serve(transport) => result.map_err(|_| "MCP 握手失败，请确认该程序提供 stdio MCP 服务".to_owned())?,
    };
    let peer = client.peer();
    let advertised = peer.peer_info().map(|info| info.capabilities.clone());
    let tools = if advertised.as_ref().is_some_and(|caps| caps.tools.is_some()) {
        tokio::select! { _ = cancel_rx.changed() => return Err("连接已取消".to_owned()), result = peer.list_all_tools_with_max_pages(LIST_PAGE_LIMIT) => result.map_err(|_| "无法读取 MCP 工具清单".to_owned())?.items }
    } else {
        Vec::new()
    };
    let resources = if advertised
        .as_ref()
        .is_some_and(|caps| caps.resources.is_some())
    {
        tokio::select! { _ = cancel_rx.changed() => return Err("连接已取消".to_owned()), result = peer.list_all_resources_with_max_pages(LIST_PAGE_LIMIT) => result.map_err(|_| "无法读取 MCP 资源清单".to_owned())?.items }
    } else {
        Vec::new()
    };
    let prompts = if advertised
        .as_ref()
        .is_some_and(|caps| caps.prompts.is_some())
    {
        tokio::select! { _ = cancel_rx.changed() => return Err("连接已取消".to_owned()), result = peer.list_all_prompts_with_max_pages(LIST_PAGE_LIMIT) => result.map_err(|_| "无法读取 MCP 提示模板清单".to_owned())?.items }
    } else {
        Vec::new()
    };
    let mut tools = tools;
    let mut resources = resources;
    let mut prompts = prompts;
    tools.truncate(CAPABILITY_ITEMS_LIMIT);
    resources.truncate(CAPABILITY_ITEMS_LIMIT);
    prompts.truncate(CAPABILITY_ITEMS_LIMIT);
    let capabilities = Capabilities {
        tools: tools
            .into_iter()
            .filter(|tool| tool.name.len() <= 1024)
            .map(|tool| {
                let schema = serde_json::to_value(&*tool.input_schema).unwrap_or(Value::Null);
                let schema = if serde_json::to_vec(&schema)
                    .map(|bytes| bytes.len() <= SCHEMA_LIMIT_BYTES)
                    .unwrap_or(false)
                {
                    schema
                } else {
                    Value::Null
                };
                ToolSummary {
                    name: clip_text(&tool.name, 1024),
                    description: tool
                        .description
                        .map(|text| clip_text(&text, TEXT_LIMIT_CHARS)),
                    input_schema: schema,
                }
            })
            .collect(),
        resources: resources
            .into_iter()
            .filter(|resource| resource.uri.len() <= 4096)
            .map(|resource| ResourceSummary {
                uri: resource.uri,
                name: clip_text(&resource.name, 1024),
                description: resource
                    .description
                    .map(|text| clip_text(&text, TEXT_LIMIT_CHARS)),
                mime_type: resource.mime_type,
            })
            .collect(),
        prompts: prompts
            .into_iter()
            .filter(|prompt| prompt.name.len() <= 1024)
            .map(|prompt| PromptSummary {
                name: clip_text(&prompt.name, 1024),
                description: prompt
                    .description
                    .map(|text| clip_text(&text, TEXT_LIMIT_CHARS)),
                arguments: prompt
                    .arguments
                    .unwrap_or_default()
                    .into_iter()
                    .map(|argument| PromptArgumentSummary {
                        name: clip_text(&argument.name, 1024),
                        description: argument.description.map(|text| clip_text(&text, 4096)),
                        required: argument.required.unwrap_or(false),
                    })
                    .collect(),
            })
            .collect(),
    };
    let (cancel, _) = watch::channel(false);
    Ok(McpSession {
        client: Arc::new(AsyncMutex::new(client)),
        capabilities,
        cancel,
        generation,
        _secrets: secret_env,
    })
}

async fn watch_session_exit(
    app: tauri::AppHandle,
    service_id: String,
    generation: u64,
    client: Arc<AsyncMutex<RunningService<RoleClient, ()>>>,
) {
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let gateway = app.state::<McpGateway>();
        let cancelled = gateway
            .inner
            .lock()
            .ok()
            .and_then(|inner| {
                inner
                    .sessions
                    .get(&service_id)
                    .filter(|session| session.generation == generation)
                    .map(|session| *session.cancel.borrow())
            })
            .unwrap_or(true);
        if cancelled {
            if let Ok(mut client) = client.try_lock() {
                let _ = client
                    .close_with_timeout(std::time::Duration::from_secs(2))
                    .await;
            }
            return;
        }
        if let Ok(client) = client.try_lock() {
            if client.is_closed() {
                let gateway = app.state::<McpGateway>();
                if let Ok(mut inner) = gateway.inner.lock() {
                    if inner
                        .sessions
                        .get(&service_id)
                        .is_some_and(|session| session.generation == generation)
                    {
                        inner.sessions.remove(&service_id);
                        inner.pending.retain(|_, operation| match operation {
                            PendingOperation::Tool { service_id: id, .. }
                            | PendingOperation::Resource { service_id: id, .. } => {
                                id.as_str() != service_id.as_str()
                            }
                        });
                        inner
                            .errors
                            .insert(service_id, "MCP 服务进程已退出".to_owned());
                    }
                }
                return;
            }
        }
    }
}

fn clip_text(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

#[tauri::command]
pub async fn mcp_disconnect(
    service_id: String,
    state: State<'_, McpGateway>,
) -> Result<(), String> {
    let (session, connecting) = {
        let mut inner = state
            .inner
            .lock()
            .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
        inner.pending.retain(|_, operation| match operation {
            PendingOperation::Tool { service_id: id, .. }
            | PendingOperation::Resource { service_id: id, .. } => id != &service_id,
        });
        inner.errors.remove(&service_id);
        (
            inner.sessions.remove(&service_id),
            inner.connecting.remove(&service_id),
        )
    };
    if let Some(connecting) = connecting {
        let _ = connecting.send(true);
    }
    if let Some(session) = session {
        let _ = session.cancel.send(true);
        if let Ok(mut client) =
            tokio::time::timeout(std::time::Duration::from_secs(2), session.client.lock()).await
        {
            let _ = client
                .close_with_timeout(std::time::Duration::from_secs(2))
                .await;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn mcp_list_capabilities(
    service_id: String,
    state: State<'_, McpGateway>,
) -> Result<Capabilities, String> {
    let inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    inner
        .sessions
        .get(&service_id)
        .map(|session| session.capabilities.clone())
        .ok_or("MCP 服务尚未连接".to_owned())
}

#[tauri::command]
pub fn mcp_prepare_tool_call(
    service_id: String,
    name: String,
    arguments: Value,
    state: State<'_, McpGateway>,
) -> Result<ApprovalPreview, String> {
    state.prepare_tool_call(service_id, name, arguments, false)
}

pub fn mcp_prepare_agent_tool_call(
    service_id: String,
    name: String,
    arguments: Value,
    gateway: &McpGateway,
) -> Result<ApprovalPreview, String> {
    gateway.prepare_tool_call(service_id, name, arguments, true)
}

#[tauri::command]
pub fn mcp_set_agent_tool_enabled(
    service_id: String,
    tool_name: String,
    enabled: bool,
    state: State<'_, McpGateway>,
) -> Result<(), String> {
    if tool_name.trim().is_empty() || tool_name.len() > 128 {
        return Err("MCP 工具名称无效。".into());
    }
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    if !inner.services.contains_key(&service_id) {
        return Err("MCP 服务配置不存在。".into());
    }
    if enabled {
        let session = inner
            .sessions
            .get(&service_id)
            .ok_or("请先连接 MCP 服务并查看工具清单。".to_owned())?;
        if !session
            .capabilities
            .tools
            .iter()
            .any(|tool| tool.name == tool_name)
        {
            return Err("工具不在已发现清单中。".into());
        }
    }
    let mut candidate = inner.services.clone();
    let service = candidate
        .get_mut(&service_id)
        .unwrap_or_else(|| unreachable!());
    if enabled {
        if !service.agent_tools.contains(&tool_name) {
            if service.agent_tools.len() >= CAPABILITY_ITEMS_LIMIT {
                return Err("Agent MCP 工具授权数已达上限。".into());
            }
            service.agent_tools.push(tool_name);
            service.agent_tools.sort();
        }
    } else {
        service.agent_tools.retain(|tool| tool != &tool_name);
    }
    state.persist(&candidate)?;
    inner.services = candidate;
    Ok(())
}

#[tauri::command]
pub fn mcp_prepare_resource_read(
    service_id: String,
    uri: String,
    state: State<'_, McpGateway>,
) -> Result<ApprovalPreview, String> {
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    let session = inner
        .sessions
        .get(&service_id)
        .ok_or("MCP 服务尚未连接".to_owned())?;
    if !session
        .capabilities
        .resources
        .iter()
        .any(|resource| resource.uri == uri)
    {
        return Err("该资源不在已发现清单中".to_owned());
    }
    let service_name = inner
        .services
        .get(&service_id)
        .map(|service| service.name.clone())
        .unwrap_or_else(|| service_id.clone());
    let id = state.id();
    inner.pending.insert(
        id.clone(),
        PendingOperation::Resource {
            service_id: service_id.clone(),
            service_name: service_name.clone(),
            target: uri.clone(),
        },
    );
    Ok(ApprovalPreview {
        id,
        service_id,
        service_name,
        kind: "resource".to_owned(),
        target: uri.clone(),
        preview: Value::String(uri),
    })
}

pub async fn mcp_resolve_approval_inner(
    approval_id: String,
    approved: bool,
    state: &McpGateway,
) -> Result<Value, String> {
    let operation = {
        let mut inner = state
            .inner
            .lock()
            .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
        inner
            .pending
            .remove(&approval_id)
            .ok_or("审批已取消、过期或处理过".to_owned())?
    };
    let (service_id, service_name, kind, target) = match &operation {
        PendingOperation::Tool {
            service_id,
            service_name,
            target,
            ..
        } => (
            service_id.clone(),
            service_name.clone(),
            "tool",
            target.clone(),
        ),
        PendingOperation::Resource {
            service_id,
            service_name,
            target,
        } => (
            service_id.clone(),
            service_name.clone(),
            "resource",
            target.clone(),
        ),
    };
    if !approved {
        state.record(ApprovalRecord {
            id: approval_id,
            service_id,
            service_name,
            kind: kind.to_owned(),
            target,
            decision: "rejected".to_owned(),
            status: "cancelled".to_owned(),
            created_at: timestamp(),
            summary: None,
        });
        return Ok(Value::Null);
    }
    let (client, mut cancel_rx) = {
        let inner = state
            .inner
            .lock()
            .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
        let session = inner
            .sessions
            .get(&service_id)
            .ok_or("MCP 服务已断开，操作已取消".to_owned())?;
        (session.client.clone(), session.cancel.subscribe())
    };
    let result = {
        let client = client.lock().await;
        match operation {
            PendingOperation::Tool {
                target, arguments, ..
            } => {
                let mut params = CallToolRequestParams::new(target.clone());
                params.arguments = Some(arguments);
                tokio::select! {
                    _ = cancel_rx.changed() => Err("MCP 服务已断开，操作已取消".to_owned()),
                    result = tokio::time::timeout(std::time::Duration::from_secs(60), client.peer().call_tool(params)) => match result {
                        Ok(Ok(response)) => Ok((target, serde_json::to_value(&response).unwrap_or(Value::Null), response.is_error.unwrap_or(false))),
                        Ok(Err(_)) => Err("MCP 工具调用失败".to_owned()),
                        Err(_) => Err("MCP 工具调用超时（60 秒）".to_owned()),
                    }
                }
            }
            PendingOperation::Resource { target, .. } => tokio::select! {
                _ = cancel_rx.changed() => Err("MCP 服务已断开，操作已取消".to_owned()),
                result = tokio::time::timeout(std::time::Duration::from_secs(60), client.peer().read_resource(ReadResourceRequestParams::new(target.clone()))) => match result {
                    Ok(Ok(response)) => Ok((target, serde_json::to_value(response).unwrap_or(Value::Null), false)),
                    Ok(Err(_)) => Err("MCP 资源读取失败".to_owned()),
                    Err(_) => Err("MCP 资源读取超时（60 秒）".to_owned()),
                }
            },
        }
    };
    match result {
        Ok((target, value, remote_error)) => {
            if remote_error {
                state.record(ApprovalRecord {
                    id: approval_id,
                    service_id,
                    service_name,
                    kind: kind.to_owned(),
                    target,
                    decision: "approved".to_owned(),
                    status: "failed".to_owned(),
                    created_at: timestamp(),
                    summary: Some("MCP 工具返回 isError=true".to_owned()),
                });
                return Ok(value);
            }
            let serialized = serde_json::to_vec(&value).unwrap_or_default();
            if serialized.len() > RESULT_LIMIT_BYTES {
                state.record(ApprovalRecord {
                    id: approval_id,
                    service_id,
                    service_name,
                    kind: kind.to_owned(),
                    target,
                    decision: "approved".to_owned(),
                    status: "failed".to_owned(),
                    created_at: timestamp(),
                    summary: Some("返回内容超过显示限制".to_owned()),
                });
                return Err("MCP 返回内容超过 1 MB 显示限制".to_owned());
            }
            state.record(ApprovalRecord {
                id: approval_id,
                service_id,
                service_name,
                kind: kind.to_owned(),
                target,
                decision: "approved".to_owned(),
                status: "succeeded".to_owned(),
                created_at: timestamp(),
                summary: None,
            });
            Ok(value)
        }
        Err(error) => {
            state.record(ApprovalRecord {
                id: approval_id,
                service_id,
                service_name,
                kind: kind.to_owned(),
                target,
                decision: "approved".to_owned(),
                status: "failed".to_owned(),
                created_at: timestamp(),
                summary: Some(error.clone()),
            });
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn mcp_resolve_approval(
    approval_id: String,
    approved: bool,
    state: State<'_, McpGateway>,
) -> Result<Value, String> {
    mcp_resolve_approval_inner(approval_id, approved, &state).await
}

#[tauri::command]
pub fn mcp_list_history(state: State<'_, McpGateway>) -> Result<Vec<ApprovalRecord>, String> {
    let inner = state
        .inner
        .lock()
        .map_err(|_| "MCP 网关暂时不可用".to_owned())?;
    Ok(inner.history.iter().rev().cloned().collect())
}
