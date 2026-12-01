use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Mutex, time::Duration};
use tauri::{Manager, State};

const API_ROOT: &str = "https://api.e2b.app";
const ENVD_ROOT: &str = "https://sandbox.e2b.app";
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_COMMAND_BYTES: usize = 16 * 1024;
const MAX_RUNTIME_SECONDS: u32 = 86_400;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PersistedSettings {
    template_id: String,
    timeout_seconds: u32,
    #[serde(default)]
    sandbox_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct E2bConfigSummary {
    template_id: String,
    timeout_seconds: u32,
    has_key: bool,
    connected: bool,
    sandbox_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxSummary {
    sandbox_id: String,
    template_id: String,
    domain: Option<String>,
    timeout_seconds: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateResponse {
    #[serde(rename = "sandboxID", alias = "sandboxId")]
    sandbox_id: String,
    #[serde(rename = "templateID", alias = "templateId", default)]
    template_id: Option<String>,
    #[serde(rename = "envdAccessToken", alias = "envd_access_token", default)]
    envd_access_token: Option<String>,
    #[serde(default)]
    domain: Option<String>,
    #[serde(rename = "trafficAccessToken", alias = "traffic_access_token", default)]
    traffic_access_token: Option<String>,
}

#[derive(Debug, Clone)]
struct ActiveSandbox {
    sandbox_id: String,
    envd_access_token: String,
    domain: String,
    traffic_access_token: String,
}

pub struct E2bGateway {
    settings_path: PathBuf,
    settings: Mutex<PersistedSettings>,
    api_key: Mutex<Option<String>>,
    sandbox: Mutex<Option<ActiveSandbox>>,
    preview: Mutex<Option<crate::e2b_preview::PreviewServer>>,
    client: Client,
}

impl E2bGateway {
    pub fn new(settings_path: PathBuf) -> Self {
        let settings = fs::read(&settings_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            settings_path,
            settings: Mutex::new(settings),
            api_key: Mutex::new(None),
            sandbox: Mutex::new(None),
            preview: Mutex::new(None),
            client: Client::builder()
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(120))
                .build()
                .expect("E2B HTTP client should initialize"),
        }
    }

    pub fn clear_runtime_secrets(&self) {
        if let Ok(mut preview) = self.preview.lock() {
            if let Some(server) = preview.take() {
                server.stop();
            }
        }
        if let Ok(mut key) = self.api_key.lock() {
            *key = None;
        }
        if let Ok(mut sandbox) = self.sandbox.lock() {
            *sandbox = None;
        }
    }

    fn save_settings(&self, settings: &PersistedSettings) -> Result<(), String> {
        if let Some(parent) = self.settings_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("无法创建设置目录：{e}"))?;
        }
        let bytes = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
        fs::write(&self.settings_path, bytes).map_err(|e| format!("无法保存 E2B 设置：{e}"))
    }

    fn api_key(&self) -> Result<String, String> {
        self.api_key
            .lock()
            .map_err(|_| "E2B 密钥状态不可用".to_string())?
            .clone()
            .ok_or_else(|| "请先输入 E2B API key".to_string())
    }

    fn active_sandbox(&self) -> Result<ActiveSandbox, String> {
        self.sandbox
            .lock()
            .map_err(|_| "E2B 沙箱状态不可用".to_string())?
            .clone()
            .ok_or_else(|| "当前没有已连接的 E2B 沙箱".to_string())
    }
}

#[tauri::command]
pub fn e2b_get_config(state: State<'_, E2bGateway>) -> Result<E2bConfigSummary, String> {
    let settings = state.settings.lock().map_err(|_| "E2B 设置不可用")?.clone();
    let has_key = state
        .api_key
        .lock()
        .map_err(|_| "E2B 密钥状态不可用")?
        .is_some();
    let connected = state
        .sandbox
        .lock()
        .map_err(|_| "E2B 沙箱状态不可用")?
        .is_some();
    let sandbox_id = state
        .sandbox
        .lock()
        .map_err(|_| "E2B 沙箱状态不可用")?
        .as_ref()
        .map(|s| s.sandbox_id.clone())
        .or(settings.sandbox_id.clone());
    Ok(E2bConfigSummary {
        template_id: settings.template_id,
        timeout_seconds: settings.timeout_seconds,
        has_key,
        connected,
        sandbox_id,
    })
}

#[tauri::command]
pub fn e2b_configure(
    template_id: String,
    timeout_seconds: u32,
    api_key: String,
    state: State<'_, E2bGateway>,
) -> Result<E2bConfigSummary, String> {
    let template_id = template_id.trim();
    let api_key = api_key.trim();
    if template_id.is_empty()
        || template_id.len() > 128
        || template_id.chars().any(char::is_control)
    {
        return Err("请输入有效的 E2B 模板 ID".into());
    }
    if timeout_seconds < 60 || timeout_seconds > MAX_RUNTIME_SECONDS {
        return Err("运行时长需在 60 秒到 24 小时之间".into());
    }
    if !api_key.is_empty() && (api_key.len() > 512 || api_key.chars().any(char::is_control)) {
        return Err("E2B API key 格式无效".into());
    }
    let mut settings = state.settings.lock().map_err(|_| "E2B 设置不可用")?;
    settings.template_id = template_id.to_string();
    settings.timeout_seconds = timeout_seconds;
    state.save_settings(&settings)?;
    drop(settings);
    if !api_key.is_empty() {
        *state.api_key.lock().map_err(|_| "E2B 密钥状态不可用")? = Some(api_key.to_string());
    }
    e2b_get_config(state)
}

#[tauri::command]
pub fn e2b_clear_key(state: State<'_, E2bGateway>) -> Result<(), String> {
    if state
        .sandbox
        .lock()
        .map_err(|_| "E2B 沙箱状态不可用")?
        .is_some()
        || state
            .settings
            .lock()
            .map_err(|_| "E2B 设置不可用")?
            .sandbox_id
            .is_some()
    {
        return Err("请先关闭当前 E2B 沙箱，再清除密钥。".into());
    }
    *state.api_key.lock().map_err(|_| "E2B 密钥状态不可用")? = None;
    Ok(())
}

#[tauri::command]
pub async fn e2b_create_sandbox(state: State<'_, E2bGateway>) -> Result<SandboxSummary, String> {
    let key = state.api_key()?;
    let settings = state.settings.lock().map_err(|_| "E2B 设置不可用")?.clone();
    if settings.template_id.is_empty() {
        return Err("请先设置 E2B 模板 ID".into());
    }
    if settings.timeout_seconds < 60 || settings.timeout_seconds > MAX_RUNTIME_SECONDS {
        return Err("请先保存 60 秒到 24 小时之间的沙箱运行时长".into());
    }
    if settings.sandbox_id.is_some() {
        return Err("已存在一个 E2B 沙箱记录；请先连接并关闭它。".into());
    }
    let response = state
        .client
        .post(format!("{API_ROOT}/v2/sandboxes"))
        .header("X-API-Key", key)
        .header("Idempotency-Key", format!("cupbox-{}", uuid_v4_compact()))
        .json(&json!({
            "templateID": settings.template_id,
            "timeout": settings.timeout_seconds,
            "allow_internet_access": false,
            "network": { "allowPublicTraffic": false }
        }))
        .send()
        .await
        .map_err(|e| format!("无法连接 E2B：{e}"))?;
    let status = response.status();
    let body = read_bounded(response).await?;
    if !status.is_success() {
        return Err(provider_error(status, &body));
    }
    let created: CreateResponse =
        serde_json::from_slice(&body).map_err(|e| format!("E2B 返回数据无法识别：{e}"))?;
    let token = created
        .envd_access_token
        .ok_or_else(|| "E2B 响应缺少沙箱访问令牌；请确认模板支持安全访问".to_string())?;
    let domain = created
        .domain
        .clone()
        .ok_or_else(|| "E2B 响应缺少沙箱域名".to_string())?;
    let traffic_access_token = created
        .traffic_access_token
        .ok_or_else(|| "E2B 响应缺少端口访问令牌".to_string())?;
    let sandbox = ActiveSandbox {
        sandbox_id: created.sandbox_id.clone(),
        envd_access_token: token,
        domain,
        traffic_access_token,
    };
    let mut persisted = settings.clone();
    persisted.sandbox_id = Some(created.sandbox_id.clone());
    if let Err(error) = state.save_settings(&persisted) {
        let _ = state
            .client
            .delete(format!("{API_ROOT}/sandboxes/{}", created.sandbox_id))
            .header("X-API-Key", state.api_key()?)
            .send()
            .await;
        return Err(error);
    }
    *state.settings.lock().map_err(|_| "E2B 设置不可用")? = persisted;
    *state.sandbox.lock().map_err(|_| "E2B 沙箱状态不可用")? = Some(sandbox);
    Ok(SandboxSummary {
        sandbox_id: created.sandbox_id,
        template_id: created.template_id.unwrap_or(settings.template_id),
        domain: created.domain,
        timeout_seconds: settings.timeout_seconds,
    })
}

#[tauri::command]
pub async fn e2b_connect_sandbox(state: State<'_, E2bGateway>) -> Result<SandboxSummary, String> {
    let key = state.api_key()?;
    let settings = state.settings.lock().map_err(|_| "E2B 设置不可用")?.clone();
    let sandbox_id = settings
        .sandbox_id
        .clone()
        .ok_or_else(|| "没有可恢复的 E2B 沙箱记录。".to_string())?;
    if !valid_sandbox_id(&sandbox_id) {
        return Err("本机保存的沙箱 ID 格式无效。".into());
    }
    let response = state
        .client
        .post(format!("{API_ROOT}/v2/sandboxes/{sandbox_id}/connect"))
        .json(&json!({"timeout": settings.timeout_seconds}))
        .header("X-API-Key", key)
        .send()
        .await
        .map_err(|e| format!("无法恢复 E2B 沙箱：{e}"))?;
    let status = response.status();
    let body = read_bounded(response).await?;
    if !status.is_success() {
        if status == StatusCode::NOT_FOUND {
            let mut current = state.settings.lock().map_err(|_| "E2B 设置不可用")?;
            current.sandbox_id = None;
            state.save_settings(&current)?;
            return Err("E2B 沙箱不存在或已到期；本机过期记录已清除，可以创建新沙箱。".into());
        }
        return Err(provider_error(status, &body));
    }
    let connected: CreateResponse =
        serde_json::from_slice(&body).map_err(|e| format!("E2B 恢复响应无法识别：{e}"))?;
    if connected.sandbox_id != sandbox_id {
        return Err("E2B 恢复响应中的沙箱 ID 不匹配。".into());
    }
    let token = connected
        .envd_access_token
        .ok_or_else(|| "E2B 恢复响应缺少沙箱访问令牌。".to_string())?;
    let domain = connected
        .domain
        .clone()
        .ok_or_else(|| "E2B 恢复响应缺少沙箱域名。".to_string())?;
    let traffic_access_token = connected
        .traffic_access_token
        .ok_or_else(|| "E2B 恢复响应缺少端口访问令牌。".to_string())?;
    *state.sandbox.lock().map_err(|_| "E2B 沙箱状态不可用")? = Some(ActiveSandbox {
        sandbox_id: sandbox_id.clone(),
        envd_access_token: token,
        domain,
        traffic_access_token,
    });
    Ok(SandboxSummary {
        sandbox_id,
        template_id: connected
            .template_id
            .unwrap_or(settings.template_id.clone()),
        domain: connected.domain,
        timeout_seconds: settings.timeout_seconds,
    })
}

#[tauri::command]
pub async fn e2b_run_command(
    command: String,
    cwd: String,
    state: State<'_, E2bGateway>,
) -> Result<String, String> {
    e2b_run_command_inner(&command, &cwd, &state).await
}

pub(crate) async fn e2b_run_command_inner(
    command: &str,
    cwd: &str,
    state: &E2bGateway,
) -> Result<String, String> {
    let sandbox = state.active_sandbox()?;
    let command = command.trim();
    if command.is_empty() || command.len() > MAX_COMMAND_BYTES || command.chars().any(|c| c == '\0')
    {
        return Err("命令不能为空且不能超过 16 KB".into());
    }
    if !cwd.starts_with('/') || cwd.contains('\0') || cwd.split('/').any(|p| p == "..") {
        return Err("远程工作目录必须是沙箱内绝对路径，且不能包含 ..".into());
    }
    let payload = serde_json::to_vec(&json!({
        "process": { "cmd": "/bin/bash", "args": ["-lc", command], "cwd": cwd },
        "stdin": false
    }))
    .map_err(|e| e.to_string())?;
    if payload.len() > u32::MAX as usize {
        return Err("远程命令请求过大".into());
    }
    let mut frame = Vec::with_capacity(payload.len() + 5);
    frame.push(0);
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    let response = state
        .client
        .post(format!("{ENVD_ROOT}/process.Process/Start"))
        .header("E2b-Sandbox-Id", &sandbox.sandbox_id)
        .header("E2b-Sandbox-Port", "49983")
        .header("X-Access-Token", &sandbox.envd_access_token)
        .header("Content-Type", "application/connect+json")
        .header("Accept", "application/connect+json")
        .header("Connect-Protocol-Version", "1")
        .body(frame)
        .send()
        .await
        .map_err(|e| format!("远程命令连接失败：{e}"))?;
    let status = response.status();
    let body = read_bounded(response).await?;
    if !status.is_success() {
        return Err(provider_error(status, &body));
    }
    parse_connect_output(&body)
}

pub(crate) async fn agent_run_command_stream<F>(
    app: &tauri::AppHandle,
    command: String,
    cwd: String,
    on_chunk: F,
) -> Result<String, String>
where
    F: FnMut(String),
{
    let state = app.state::<E2bGateway>();
    e2b_run_command_stream_inner(&state, &command, &cwd, on_chunk).await
}

async fn e2b_run_command_stream_inner<F>(
    state: &E2bGateway,
    command: &str,
    cwd: &str,
    on_chunk: F,
) -> Result<String, String>
where
    F: FnMut(String),
{
    let sandbox = state.active_sandbox()?;
    if command.trim().is_empty() || command.len() > MAX_COMMAND_BYTES || command.contains('\0') {
        return Err("命令不能为空且不能超过 16 KB".into());
    }
    if !cwd.starts_with('/') || cwd.contains('\0') || cwd.split('/').any(|part| part == "..") {
        return Err("远程工作目录必须是沙箱内绝对路径，且不能包含 ..".into());
    }
    let payload = serde_json::to_vec(
        &json!({"process":{"cmd":"/bin/bash","args":["-lc",command],"cwd":cwd},"stdin":false}),
    )
    .map_err(|e| e.to_string())?;
    let mut frame = Vec::with_capacity(payload.len() + 5);
    frame.push(0);
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    let response = state
        .client
        .post(format!("{ENVD_ROOT}/process.Process/Start"))
        .header("E2b-Sandbox-Id", &sandbox.sandbox_id)
        .header("E2b-Sandbox-Port", "49983")
        .header("X-Access-Token", &sandbox.envd_access_token)
        .header("Content-Type", "application/connect+json")
        .header("Accept", "application/connect+json")
        .header("Connect-Protocol-Version", "1")
        .body(frame)
        .send()
        .await
        .map_err(|e| format!("远程命令连接失败：{e}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = read_bounded(response).await?;
        return Err(provider_error(status, &body));
    }
    stream_connect_output(response, on_chunk).await
}

async fn stream_connect_output<F>(
    mut response: reqwest::Response,
    mut on_chunk: F,
) -> Result<String, String>
where
    F: FnMut(String),
{
    let mut pending = Vec::<u8>::new();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut exit_code = None;
    let mut end_error = None;
    let mut received_bytes = 0usize;
    let mut truncated = false;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("读取 E2B 输出流失败：{e}"))?
    {
        received_bytes = received_bytes.saturating_add(chunk.len());
        if received_bytes > MAX_RESPONSE_BYTES {
            return Err("E2B 流式响应超过 1 MiB 上限".into());
        }
        pending.extend_from_slice(&chunk);
        loop {
            if pending.len() < 5 {
                break;
            }
            let flags = pending[0];
            let len = u32::from_be_bytes(pending[1..5].try_into().map_err(|_| "E2B 响应帧损坏")?)
                as usize;
            if len > MAX_RESPONSE_BYTES {
                return Err("E2B 输出帧超过 1 MiB 上限".into());
            }
            if pending.len() < len + 5 {
                break;
            }
            let frame = pending[5..5 + len].to_vec();
            pending.drain(..5 + len);
            let value: Value =
                serde_json::from_slice(&frame).map_err(|e| format!("E2B 命令输出格式错误：{e}"))?;
            if flags == 2 {
                end_error = value
                    .get("error")
                    .and_then(|item| item.get("message"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                continue;
            }
            if let Some(event) = value.get("event") {
                if let Some(data) = event.get("data") {
                    for field in ["stdout", "stderr"] {
                        if let Some(encoded) = data.get(field).and_then(Value::as_str) {
                            use base64::Engine as _;
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(encoded)
                                .unwrap_or_else(|_| encoded.as_bytes().to_vec());
                            let budget = (768 * 1024usize)
                                .saturating_sub(stdout.len().saturating_add(stderr.len()));
                            if budget == 0 {
                                continue;
                            }
                            let text = String::from_utf8_lossy(&bytes);
                            let mut used = 0usize;
                            let part = text
                                .chars()
                                .take_while(|ch| {
                                    if used.saturating_add(ch.len_utf8()) > budget {
                                        return false;
                                    }
                                    used += ch.len_utf8();
                                    true
                                })
                                .collect::<String>();
                            truncated |= used < text.len();
                            if !part.is_empty() {
                                if field == "stdout" {
                                    stdout.push_str(&part);
                                    on_chunk(part);
                                } else {
                                    stderr.push_str(&part);
                                    on_chunk(format!("[stderr] {part}"));
                                }
                            }
                        }
                    }
                }
                if let Some(end) = event.get("end") {
                    exit_code = end.get("exitCode").and_then(Value::as_i64);
                    end_error = end
                        .get("error")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .or(end_error);
                }
            }
        }
    }
    if !pending.is_empty() {
        return Err("E2B 返回了不完整的命令输出帧".into());
    }
    if let Some(error) = end_error {
        return Err(format!("E2B 命令失败：{error}"));
    }
    let mut result = format!("退出码：{}\n", exit_code.unwrap_or(-1));
    if !stdout.is_empty() {
        result.push_str("标准输出：\n");
        result.push_str(&stdout);
    }
    if !stderr.is_empty() {
        result.push_str("\n标准错误：\n");
        result.push_str(&stderr);
    }
    if truncated {
        result.push_str("\n[输出已截断：合计最多 768 KiB]");
        on_chunk("\n[输出已截断：合计最多 768 KiB]".to_owned());
    }
    Ok(result)
}

#[tauri::command]
pub async fn e2b_kill_sandbox(state: State<'_, E2bGateway>) -> Result<(), String> {
    let sandbox_id = state
        .active_sandbox()
        .map(|sandbox| sandbox.sandbox_id)
        .or_else(|_| {
            state
                .settings
                .lock()
                .map_err(|_| "E2B 设置不可用".to_string())?
                .sandbox_id
                .clone()
                .ok_or_else(|| "当前没有已连接的 E2B 沙箱".to_string())
        })?;
    if !valid_sandbox_id(&sandbox_id) {
        return Err("本机保存的沙箱 ID 格式无效。".into());
    }
    let key = state.api_key()?;
    let response = state
        .client
        .delete(format!("{API_ROOT}/sandboxes/{sandbox_id}"))
        .header("X-API-Key", key)
        .send()
        .await
        .map_err(|e| format!("无法关闭 E2B 沙箱：{e}"))?;
    let status = response.status();
    let body = read_bounded(response).await?;
    if status != StatusCode::NO_CONTENT && !status.is_success() {
        return Err(provider_error(status, &body));
    }
    *state.sandbox.lock().map_err(|_| "E2B 沙箱状态不可用")? = None;
    if let Some(server) = state
        .preview
        .lock()
        .map_err(|_| "E2B 预览状态不可用")?
        .take()
    {
        server.stop();
    }
    let mut settings = state.settings.lock().map_err(|_| "E2B 设置不可用")?;
    settings.sandbox_id = None;
    state.save_settings(&settings)?;
    Ok(())
}

#[tauri::command]
pub async fn e2b_preview_start(port: u16, state: State<'_, E2bGateway>) -> Result<String, String> {
    let sandbox = state.active_sandbox()?;
    if let Some(previous) = state
        .preview
        .lock()
        .map_err(|_| "E2B 预览状态不可用")?
        .take()
    {
        previous.stop();
    }
    let server = crate::e2b_preview::start(
        port,
        &sandbox.sandbox_id,
        &sandbox.domain,
        &sandbox.traffic_access_token,
    )
    .await?;
    let url = server.url.clone();
    *state.preview.lock().map_err(|_| "E2B 预览状态不可用")? = Some(server);
    Ok(url)
}

#[tauri::command]
pub fn e2b_preview_stop(state: State<'_, E2bGateway>) -> Result<(), String> {
    if let Some(server) = state
        .preview
        .lock()
        .map_err(|_| "E2B 预览状态不可用")?
        .take()
    {
        server.stop();
    }
    Ok(())
}

#[tauri::command]
pub fn e2b_preview_transfer(workspace: String) -> Result<crate::transfer::TransferPreview, String> {
    crate::transfer::scan(&workspace)
}

#[tauri::command]
pub async fn e2b_upload_transfer(
    workspace: String,
    remote_directory: String,
    selected: Vec<String>,
    state: State<'_, E2bGateway>,
) -> Result<String, String> {
    let sandbox = state.active_sandbox()?;
    let directory = remote_directory.trim();
    if !directory.starts_with('/')
        || directory.split('/').any(|part| part == "..")
        || directory.contains('\0')
        || directory.len() > 1024
    {
        return Err("沙箱目标目录必须是绝对路径且不能包含 ..。".into());
    }
    let files = crate::transfer::validate_selection(&workspace, &selected)?;
    let mut sent = 0usize;
    for (relative, bytes) in files {
        let remote_path = format!("{}/{}", directory.trim_end_matches('/'), relative);
        let response = state
            .client
            .post(format!(
                "{ENVD_ROOT}/files?path={}",
                encode_query_value(&remote_path)
            ))
            .header("E2b-Sandbox-Id", &sandbox.sandbox_id)
            .header("E2b-Sandbox-Port", "49983")
            .header("X-Access-Token", &sandbox.envd_access_token)
            .header("Content-Type", "application/octet-stream")
            .body(bytes)
            .send()
            .await
            .map_err(|e| format!("上传 {relative} 失败：{e}"))?;
        let status = response.status();
        let body = read_bounded(response).await?;
        if !status.is_success() {
            return Err(format!(
                "上传 {relative} 失败：{}",
                provider_error(status, &body)
            ));
        }
        sent += 1;
    }
    Ok(format!("已向 E2B 沙箱传输 {sent} 个文件。"))
}

pub(crate) async fn agent_upload_transfer(
    app: &tauri::AppHandle,
    workspace: String,
    remote_directory: String,
    selected: Vec<String>,
) -> Result<String, String> {
    e2b_upload_transfer(
        workspace,
        remote_directory,
        selected,
        app.state::<E2bGateway>(),
    )
    .await
}

pub(crate) fn agent_check_ready(app: &tauri::AppHandle) -> Result<(), String> {
    app.state::<E2bGateway>().active_sandbox().map(|_| ())
}

pub(crate) async fn agent_run_command(
    app: &tauri::AppHandle,
    command: String,
    cwd: String,
) -> Result<String, String> {
    e2b_run_command(command, cwd, app.state::<E2bGateway>()).await
}

#[tauri::command]
pub async fn e2b_preview_download(
    remote_directory: String,
    state: State<'_, E2bGateway>,
) -> Result<crate::transfer::TransferPreview, String> {
    let output = e2b_run_command(
        format!(
            "find '{}' -maxdepth 8 -type f -printf '%P\\t%s\\n' | head -n 300",
            remote_directory.replace('\'', "'\\''")
        ),
        remote_directory.clone(),
        state,
    )
    .await?;
    parse_remote_manifest(&remote_directory, &output)
}

#[tauri::command]
pub async fn e2b_download_transfer(
    remote_directory: String,
    selected: Vec<String>,
    state: State<'_, E2bGateway>,
) -> Result<Vec<crate::transfer::RemoteFileContent>, String> {
    if selected.is_empty() || selected.len() > 20 {
        return Err("请选择 1 到 20 个远端文件。".into());
    }
    let mut files = Vec::new();
    let mut total = 0usize;
    for relative in selected {
        if !crate::transfer::remote_path_allowed(&relative) {
            return Err(format!("远端路径 {relative} 不允许下载。"));
        }
        let quoted = relative.replace('\'', "'\\''");
        let command = format!("p=$(realpath -e -- '{quoted}') && root=$(realpath -e .) && case \"$p\" in \"$root\"/*) ;; *) exit 2 ;; esac && test -f \"$p\" && test ! -L \"$p\" && test \"$(stat -c%s -- \"$p\")\" -le 131072 && base64 -w0 -- \"$p\"");
        let encoded = e2b_run_command(command, remote_directory.clone(), state.clone()).await?;
        let bytes = decode_remote_file(&encoded)?;
        total = total.saturating_add(bytes.len());
        if bytes.len() > 128 * 1024 || total > 2 * 1024 * 1024 {
            return Err("远端文件超出单文件 128 KiB 或总计 2 MiB 的限制。".into());
        }
        let content = String::from_utf8(bytes)
            .map_err(|_| format!("{relative} 不是 UTF-8 文本，已拒绝下载。"))?;
        files.push(crate::transfer::RemoteFileContent {
            path: relative,
            size: content.len() as u64,
            content,
        });
    }
    Ok(files)
}

fn decode_remote_file(encoded: &str) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let clean = encoded.trim();
    base64::engine::general_purpose::STANDARD
        .decode(clean)
        .map_err(|_| "远端文件编码无效，下载已停止。".to_owned())
}

fn parse_remote_manifest(
    remote_directory: &str,
    output: &str,
) -> Result<crate::transfer::TransferPreview, String> {
    let mut files = Vec::new();
    let mut skipped_count = 0;
    let mut skipped_bytes = 0u64;
    for line in output.lines().take(300) {
        let Some((path, size)) = line.rsplit_once('\t') else {
            continue;
        };
        let Ok(size) = size.trim().parse::<u64>() else {
            continue;
        };
        if !crate::transfer::remote_path_allowed(path) || size > 128 * 1024 {
            skipped_count += 1;
            skipped_bytes = skipped_bytes.saturating_add(size);
            continue;
        }
        files.push(crate::transfer::TransferFile {
            path: path.to_owned(),
            size,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let _ = remote_directory;
    Ok(crate::transfer::TransferPreview {
        files,
        skipped_count,
        skipped_bytes,
    })
}

fn valid_sandbox_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn encode_query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

async fn read_bounded(response: reqwest::Response) -> Result<Vec<u8>, String> {
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RESPONSE_BYTES as u64)
    {
        return Err("E2B 响应超过 1 MB 上限".into());
    }
    let mut response = response;
    let mut output = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("读取 E2B 响应失败：{e}"))?
    {
        if output.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("E2B 响应超过 1 MB 上限".into());
        }
        output.extend_from_slice(&chunk);
    }
    Ok(output)
}

fn provider_error(status: StatusCode, body: &[u8]) -> String {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| value.get("error").and_then(Value::as_str))
        .unwrap_or("E2B 请求失败");
    format!(
        "E2B HTTP {}：{}",
        status.as_u16(),
        message.chars().take(500).collect::<String>()
    )
}

fn parse_connect_output(body: &[u8]) -> Result<String, String> {
    let mut offset = 0;
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut exit_code = None;
    let mut end_error = None;
    while offset + 5 <= body.len() {
        let flags = body[offset];
        let len = u32::from_be_bytes(
            body[offset + 1..offset + 5]
                .try_into()
                .map_err(|_| "E2B 响应帧损坏")?,
        ) as usize;
        offset += 5;
        if offset + len > body.len() {
            return Err("E2B 返回了不完整的命令输出".into());
        }
        let frame = &body[offset..offset + len];
        offset += len;
        let value: Value =
            serde_json::from_slice(frame).map_err(|e| format!("E2B 命令输出格式错误：{e}"))?;
        if flags == 2 {
            end_error = value
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .map(str::to_owned);
        } else if let Some(event) = value.get("event") {
            if let Some(data) = event.get("data") {
                if let Some(chunk) = data.get("stdout").and_then(Value::as_str) {
                    append_encoded_bounded(&mut stdout, chunk);
                }
                if let Some(chunk) = data.get("stderr").and_then(Value::as_str) {
                    append_encoded_bounded(&mut stderr, chunk);
                }
            }
            if let Some(end) = event.get("end") {
                exit_code = end.get("exitCode").and_then(Value::as_i64);
                end_error = end
                    .get("error")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or(end_error);
            }
        }
    }
    if let Some(error) = end_error {
        return Err(format!("E2B 命令失败：{error}"));
    }
    let mut output = format!("退出码：{}\n", exit_code.unwrap_or(-1));
    if !stdout.is_empty() {
        output.push_str("标准输出：\n");
        output.push_str(&stdout);
    }
    if !stderr.is_empty() {
        output.push_str("\n标准错误：\n");
        output.push_str(&stderr);
    }
    if output.len() > MAX_RESPONSE_BYTES {
        output.truncate(MAX_RESPONSE_BYTES);
    }
    Ok(output)
}

fn append_encoded_bounded(target: &mut String, value: &str) {
    const OUTPUT_LIMIT: usize = 768 * 1024;
    let remaining = OUTPUT_LIMIT.saturating_sub(target.len());
    if remaining == 0 {
        return;
    }
    use base64::Engine;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(value)
        .unwrap_or_else(|_| value.as_bytes().to_vec());
    let text = String::from_utf8_lossy(&decoded);
    let mut end = text.len().min(remaining);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    target.push_str(&text[..end]);
}

fn uuid_v4_compact() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{:x}-{:x}", now, SEQ.fetch_add(1, Ordering::Relaxed))
}
