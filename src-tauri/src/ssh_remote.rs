use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, process::Stdio, time::Duration};
use tauri::{Manager, State};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::mpsc,
    sync::Mutex,
    time::timeout,
};
use zeroize::Zeroizing;

const OUTPUT_LIMIT: usize = 512 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConfig {
    pub host: String,
    pub username: String,
    pub port: u16,
    pub key_path: String,
    pub remote_directory: String,
}

impl Default for SshConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            username: String::new(),
            port: 22,
            key_path: String::new(),
            remote_directory: String::from("~"),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConfigSummary {
    pub host: String,
    pub username: String,
    pub port: u16,
    pub key_path: String,
    pub remote_directory: String,
    pub configured: bool,
    pub has_password: bool,
}

enum SshTunnel {
    OpenSsh(tokio::process::Child),
    Password(crate::ssh_password::PasswordTunnel),
}

pub struct SshGateway {
    config_path: PathBuf,
    config: Mutex<SshConfig>,
    password: Mutex<Option<Zeroizing<String>>>,
    tunnel: Mutex<Option<SshTunnel>>,
}

impl SshGateway {
    pub fn new(config_path: PathBuf) -> Self {
        let config = fs::read_to_string(&config_path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        Self {
            config_path,
            config: Mutex::new(config),
            password: Mutex::new(None),
            tunnel: Mutex::new(None),
        }
    }

    pub async fn shutdown(&self) {
        if let Some(tunnel) = self.tunnel.lock().await.take() {
            stop_tunnel(tunnel).await;
        }
        self.password.lock().await.take();
    }
}

fn validate(config: &SshConfig) -> Result<(), String> {
    if config.host.is_empty()
        || config.host.starts_with('-')
        || !config
            .host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".:_%-".contains(c))
    {
        return Err(
            "主机名只能包含字母、数字、点、冒号、下划线、百分号和连字符，且不能以连字符开头。"
                .into(),
        );
    }
    if config.username.is_empty()
        || !config
            .username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    {
        return Err("用户名只能包含字母、数字、点、下划线和连字符。".into());
    }
    if config.port == 0 {
        return Err("SSH 端口必须在 1 到 65535 之间。".into());
    }
    let directory = config.remote_directory.trim();
    if directory.is_empty()
        || directory.contains('\0')
        || directory.split('/').any(|part| part == "..")
        || !(directory.starts_with('/') || directory == "~" || directory.starts_with("~/"))
    {
        return Err("远程目录需为绝对路径或 ~ 开头的路径，且不能包含上级目录路径。".into());
    }
    if !config.key_path.trim().is_empty() && !PathBuf::from(&config.key_path).is_file() {
        return Err("找不到所选私钥文件。".into());
    }
    Ok(())
}

fn summary(config: &SshConfig, has_password: bool) -> SshConfigSummary {
    SshConfigSummary {
        host: config.host.clone(),
        username: config.username.clone(),
        port: config.port,
        key_path: config.key_path.clone(),
        remote_directory: config.remote_directory.clone(),
        configured: !config.host.is_empty() && !config.username.is_empty(),
        has_password,
    }
}

#[tauri::command]
pub async fn ssh_get_config(state: State<'_, SshGateway>) -> Result<SshConfigSummary, String> {
    let config = state.config.lock().await;
    let has_password = state.password.lock().await.is_some();
    Ok(summary(&config, has_password))
}

#[tauri::command]
pub async fn ssh_configure(
    host: String,
    username: String,
    port: u16,
    key_path: String,
    remote_directory: String,
    state: State<'_, SshGateway>,
) -> Result<SshConfigSummary, String> {
    let config = SshConfig {
        host: host.trim().to_string(),
        username: username.trim().to_string(),
        port,
        key_path: key_path.trim().to_string(),
        remote_directory: remote_directory.trim().to_string(),
    };
    validate(&config)?;
    if let Some(parent) = state.config_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建 SSH 设置目录：{e}"))?;
    }
    let serialized = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(&state.config_path, serialized).map_err(|e| format!("无法保存 SSH 设置：{e}"))?;
    *state.config.lock().await = config.clone();
    let has_password = state.password.lock().await.is_some();
    Ok(summary(&config, has_password))
}

#[tauri::command]
pub async fn ssh_set_password(
    password: String,
    state: State<'_, SshGateway>,
) -> Result<bool, String> {
    if password.len() > 4096 {
        return Err("SSH 口令长度不能超过 4 KiB。".into());
    }
    let value = if password.is_empty() {
        None
    } else {
        Some(Zeroizing::new(password))
    };
    let has_password = value.is_some();
    *state.password.lock().await = value;
    Ok(has_password)
}

async fn runtime_password(state: &SshGateway) -> Option<Zeroizing<String>> {
    state
        .password
        .lock()
        .await
        .as_ref()
        .map(|password| Zeroizing::new(password.to_string()))
}

async fn stop_tunnel(tunnel: SshTunnel) {
    match tunnel {
        SshTunnel::OpenSsh(mut child) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        SshTunnel::Password(tunnel) => tunnel.stop().await,
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

async fn read_limited<R: tokio::io::AsyncRead + Unpin>(
    mut reader: R,
) -> Result<(Vec<u8>, bool), String> {
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut chunk = [0u8; 8192];
    loop {
        let count = reader
            .read(&mut chunk)
            .await
            .map_err(|e| format!("无法读取 SSH 输出：{e}"))?;
        if count == 0 {
            break;
        }
        let remaining = OUTPUT_LIMIT.saturating_sub(kept.len());
        let copy = remaining.min(count);
        kept.extend_from_slice(&chunk[..copy]);
        truncated |= copy < count;
    }
    Ok((kept, truncated))
}

async fn invoke(
    config: &SshConfig,
    password: Option<&str>,
    command: Option<&str>,
) -> Result<String, String> {
    invoke_in(config, password, command, &config.remote_directory).await
}

async fn invoke_in(
    config: &SshConfig,
    password: Option<&str>,
    command: Option<&str>,
    remote_directory: &str,
) -> Result<String, String> {
    let mut checked = config.clone();
    checked.remote_directory = remote_directory.to_owned();
    validate(&checked)?;
    if let Some(password) = password {
        let result = crate::ssh_password::execute(
            &config.host,
            config.port,
            &config.username,
            password,
            &remote_command(command, remote_directory),
            None,
            |_| {},
        )
        .await?;
        return Ok(format_password_result(result));
    }
    let mut ssh = Command::new("ssh");
    ssh.arg("-p")
        .arg(config.port.to_string())
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("StrictHostKeyChecking=yes")
        .arg("-o")
        .arg("ConnectTimeout=15")
        .arg("-o")
        .arg("RequestTTY=no");
    if !config.key_path.is_empty() {
        ssh.arg("-i")
            .arg(&config.key_path)
            .arg("-o")
            .arg("IdentitiesOnly=yes");
    }
    ssh.arg("-l").arg(&config.username).arg(&config.host);
    if let Some(command) = command {
        let directory = if remote_directory == "~" {
            "\"$HOME\"".to_string()
        } else if let Some(relative) = remote_directory.strip_prefix("~/") {
            format!("\"$HOME\"/{}", shell_quote(relative))
        } else {
            shell_quote(remote_directory)
        };
        let remote = format!("cd {directory} && {command}");
        ssh.arg(remote);
    } else {
        ssh.arg("true");
    }
    ssh.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = ssh
        .spawn()
        .map_err(|e| format!("无法启动系统 OpenSSH（请确认 ssh 已安装并在 PATH 中）：{e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取 SSH 标准输出。".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "无法读取 SSH 错误输出。".to_string())?;
    let out_task = tokio::spawn(read_limited(stdout));
    let err_task = tokio::spawn(read_limited(stderr));
    let wait_duration = if command.is_some() {
        Duration::from_secs(180)
    } else {
        Duration::from_secs(25)
    };
    let status = match timeout(wait_duration, child.wait()).await {
        Ok(result) => result.map_err(|e| format!("SSH 进程失败：{e}"))?,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err("SSH 操作超时，已终止连接。".into());
        }
    };
    let (stdout, out_truncated) = out_task.await.map_err(|e| e.to_string())??;
    let (stderr, err_truncated) = err_task.await.map_err(|e| e.to_string())??;
    let mut result = String::new();
    if !stdout.is_empty() {
        result.push_str(&String::from_utf8_lossy(&stdout));
    }
    if !stderr.is_empty() {
        if !result.is_empty() && !result.ends_with('\n') {
            result.push('\n');
        }
        result.push_str(&String::from_utf8_lossy(&stderr));
    }
    if out_truncated || err_truncated {
        result.push_str("\n[输出已截断：stdout/stderr 每路上限 512 KiB]");
    }
    if !status.success() {
        result.push_str(&format!(
            "\n[SSH 退出码：{}]",
            status
                .code()
                .map_or_else(|| "unknown".into(), |code| code.to_string())
        ));
    }
    if result.is_empty() {
        result = if status.success() {
            "操作成功。".into()
        } else {
            format!("SSH 进程退出：{status}")
        };
    }
    Ok(result)
}

async fn invoke_in_stream<F>(
    config: &SshConfig,
    password: Option<&str>,
    command: &str,
    remote_directory: &str,
    mut on_chunk: F,
) -> Result<String, String>
where
    F: FnMut(String),
{
    let mut checked = config.clone();
    checked.remote_directory = remote_directory.to_owned();
    validate(&checked)?;
    if let Some(password) = password {
        let result = crate::ssh_password::execute(
            &config.host,
            config.port,
            &config.username,
            password,
            &remote_command(Some(command), remote_directory),
            None,
            on_chunk,
        )
        .await?;
        return Ok(format_password_result(result));
    }
    let mut ssh = Command::new("ssh");
    ssh.arg("-p")
        .arg(config.port.to_string())
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("StrictHostKeyChecking=yes")
        .arg("-o")
        .arg("ConnectTimeout=15")
        .arg("-o")
        .arg("RequestTTY=no");
    if !config.key_path.is_empty() {
        ssh.arg("-i")
            .arg(&config.key_path)
            .arg("-o")
            .arg("IdentitiesOnly=yes");
    }
    ssh.arg("-l").arg(&config.username).arg(&config.host);
    let directory = if remote_directory == "~" {
        "\"$HOME\"".to_owned()
    } else if let Some(relative) = remote_directory.strip_prefix("~/") {
        format!("\"$HOME\"/{}", shell_quote(relative))
    } else {
        shell_quote(remote_directory)
    };
    ssh.arg(format!("cd {directory} && {command}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = ssh
        .spawn()
        .map_err(|e| format!("无法启动系统 OpenSSH：{e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取 SSH 标准输出。".to_owned())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "无法读取 SSH 错误输出。".to_owned())?;
    let (tx, mut rx) = mpsc::channel::<(bool, Vec<u8>)>(32);
    let out_task = tokio::spawn(read_stream_limited(stdout, tx.clone(), true));
    let err_task = tokio::spawn(read_stream_limited(stderr, tx, false));
    let mut output_closed = false;
    let status_result = {
        let wait = timeout(Duration::from_secs(180), child.wait());
        tokio::pin!(wait);
        loop {
            tokio::select! {
                result = &mut wait => break Some(result),
                chunk = rx.recv(), if !output_closed => match chunk { Some((_is_stdout, bytes)) => on_chunk(String::from_utf8_lossy(&bytes).to_string()), None => output_closed = true },
            }
        }
    };
    let status = match status_result {
        Some(Ok(Ok(status))) => status,
        Some(Ok(Err(error))) => return Err(format!("SSH 进程失败：{error}")),
        Some(Err(_)) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err("SSH 操作超时，已终止连接。".into());
        }
        None => unreachable!(),
    };
    while let Some((_is_stdout, bytes)) = rx.recv().await {
        on_chunk(String::from_utf8_lossy(&bytes).to_string());
    }
    let (stdout, out_truncated) = out_task.await.map_err(|e| e.to_string())??;
    let (stderr, err_truncated) = err_task.await.map_err(|e| e.to_string())??;
    let mut result = String::from_utf8_lossy(&stdout).to_string();
    if !stderr.is_empty() {
        if !result.is_empty() && !result.ends_with('\n') {
            result.push('\n');
        }
        result.push_str(&String::from_utf8_lossy(&stderr));
    }
    if out_truncated || err_truncated {
        result.push_str("\n[输出已截断：stdout/stderr 每路上限 512 KiB]");
    }
    if !status.success() {
        result.push_str(&format!(
            "\n[SSH 退出码：{}]",
            status
                .code()
                .map_or_else(|| "unknown".into(), |code| code.to_string())
        ));
    }
    if result.is_empty() {
        result = if status.success() {
            "操作成功。".into()
        } else {
            format!("SSH 进程退出：{status}")
        };
    }
    Ok(result)
}

fn remote_command(command: Option<&str>, remote_directory: &str) -> String {
    let directory = if remote_directory == "~" {
        "\"$HOME\"".to_string()
    } else if let Some(relative) = remote_directory.strip_prefix("~/") {
        format!("\"$HOME\"/{}", shell_quote(relative))
    } else {
        shell_quote(remote_directory)
    };
    let command = command.unwrap_or("true");
    format!("cd {directory} && {command}")
}

fn format_password_result(result: crate::ssh_password::ExecResult) -> String {
    let mut output = result.output;
    if result.exit_status != 0 {
        if !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        output.push_str(&format!("[SSH 退出码：{}]", result.exit_status));
    }
    if output.is_empty() {
        if result.exit_status == 0 {
            "操作成功。".into()
        } else {
            format!("SSH 命令退出：{}", result.exit_status)
        }
    } else {
        output
    }
}

async fn read_stream_limited<R: tokio::io::AsyncRead + Unpin>(
    mut reader: R,
    tx: mpsc::Sender<(bool, Vec<u8>)>,
    is_stdout: bool,
) -> Result<(Vec<u8>, bool), String> {
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut chunk = [0u8; 8192];
    loop {
        let count = reader
            .read(&mut chunk)
            .await
            .map_err(|e| format!("读取 SSH 输出失败：{e}"))?;
        if count == 0 {
            break;
        }
        let remaining = OUTPUT_LIMIT.saturating_sub(kept.len());
        let copy = remaining.min(count);
        if copy > 0 {
            let bytes = chunk[..copy].to_vec();
            kept.extend_from_slice(&bytes);
            if tx.send((is_stdout, bytes)).await.is_err() {
                break;
            }
        }
        truncated |= copy < count;
    }
    Ok((kept, truncated))
}

#[tauri::command]
pub async fn ssh_check_connection(state: State<'_, SshGateway>) -> Result<String, String> {
    let config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    let result = invoke(&config, password.as_deref().map(String::as_str), None).await?;
    if result.starts_with("操作成功。") {
        Ok("SSH 连接成功；主机密钥已通过本机 known_hosts 校验。".into())
    } else {
        Err(format!("连接检查失败：{result}"))
    }
}

#[tauri::command]
pub async fn ssh_run_command(
    command: String,
    state: State<'_, SshGateway>,
) -> Result<String, String> {
    ssh_run_command_inner(&command, &state).await
}

pub(crate) async fn ssh_run_command_inner(
    command: &str,
    state: &SshGateway,
) -> Result<String, String> {
    if command.trim().is_empty() || command.len() > 16_384 {
        return Err("命令不能为空，且长度不能超过 16 KiB。".into());
    }
    let config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    invoke(
        &config,
        password.as_deref().map(String::as_str),
        Some(command),
    )
    .await
}

#[tauri::command]
pub async fn ssh_preview_start(
    remote_port: u16,
    state: State<'_, SshGateway>,
) -> Result<String, String> {
    if !(1024..=65535).contains(&remote_port) {
        return Err("预览端口需在 1024 到 65535 之间。".into());
    }
    let config = state.config.lock().await.clone();
    validate(&config)?;
    if let Some(password) = runtime_password(&state).await {
        if let Some(tunnel) = state.tunnel.lock().await.take() {
            stop_tunnel(tunnel).await;
        }
        let (local_port, tunnel) = crate::ssh_password::start_tunnel(
            &config.host,
            config.port,
            &config.username,
            password.as_str(),
            remote_port,
        )
        .await?;
        *state.tunnel.lock().await = Some(SshTunnel::Password(tunnel));
        return Ok(format!("http://127.0.0.1:{local_port}/"));
    }
    if let Some(tunnel) = state.tunnel.lock().await.take() {
        stop_tunnel(tunnel).await;
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("无法分配本地预览端口：{e}"))?;
    let local_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    drop(listener);
    let mut ssh = Command::new("ssh");
    ssh.arg("-N")
        .arg("-p")
        .arg(config.port.to_string())
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("StrictHostKeyChecking=yes")
        .arg("-o")
        .arg("ConnectTimeout=15")
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("ServerAliveInterval=30")
        .arg("-o")
        .arg("ServerAliveCountMax=3")
        .arg("-L")
        .arg(format!("127.0.0.1:{local_port}:127.0.0.1:{remote_port}"));
    if !config.key_path.is_empty() {
        ssh.arg("-i")
            .arg(&config.key_path)
            .arg("-o")
            .arg("IdentitiesOnly=yes");
    }
    ssh.arg("-l")
        .arg(&config.username)
        .arg(&config.host)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = ssh
        .spawn()
        .map_err(|e| format!("无法启动 OpenSSH 本地端口转发：{e}"))?;
    tokio::time::sleep(Duration::from_millis(350)).await;
    if let Some(status) = child
        .try_wait()
        .map_err(|e| format!("无法检查 SSH 转发进程：{e}"))?
    {
        return Err(format!("SSH 转发启动失败，退出状态：{status}"));
    }
    *state.tunnel.lock().await = Some(SshTunnel::OpenSsh(child));
    Ok(format!("http://127.0.0.1:{local_port}/"))
}

#[tauri::command]
pub async fn ssh_preview_stop(state: State<'_, SshGateway>) -> Result<(), String> {
    if let Some(tunnel) = state.tunnel.lock().await.take() {
        stop_tunnel(tunnel).await;
    }
    Ok(())
}

#[tauri::command]
pub fn ssh_preview_transfer(workspace: String) -> Result<crate::transfer::TransferPreview, String> {
    crate::transfer::scan(&workspace)
}

fn remote_base(config: &SshConfig) -> String {
    if config.remote_directory == "~" {
        "\"$HOME\"".into()
    } else if let Some(relative) = config.remote_directory.strip_prefix("~/") {
        format!(
            "\"$HOME\"{}",
            relative
                .split('/')
                .filter(|part| !part.is_empty())
                .map(|part| format!("/{}", shell_quote(part)))
                .collect::<String>()
        )
    } else {
        shell_quote(&config.remote_directory)
    }
}

async fn send_file(
    config: &SshConfig,
    password: Option<&str>,
    relative: &str,
    contents: &[u8],
) -> Result<(), String> {
    validate(config)?;
    let path = PathBuf::from(relative);
    if relative.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        || relative.contains('\\')
    {
        return Err("传输清单包含无效路径。".into());
    }
    let parts = relative.split('/').collect::<Vec<_>>();
    let base = remote_base(config);
    let parent = parts[..parts.len() - 1]
        .iter()
        .fold(base.clone(), |value, part| {
            format!("{value}/{}", shell_quote(part))
        });
    let target = format!("{parent}/{}", shell_quote(parts[parts.len() - 1]));
    if let Some(password) = password {
        let command = format!("mkdir -p {parent} && cat > {target}");
        let result = crate::ssh_password::execute(
            &config.host,
            config.port,
            &config.username,
            password,
            &command,
            Some(contents.to_vec()),
            |_| {},
        )
        .await?;
        if result.exit_status != 0 {
            return Err(format!("远端写入 {relative} 失败：{}", result.output));
        }
        return Ok(());
    }
    let mut ssh = Command::new("ssh");
    ssh.arg("-p")
        .arg(config.port.to_string())
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("StrictHostKeyChecking=yes")
        .arg("-o")
        .arg("ConnectTimeout=15")
        .arg("-o")
        .arg("RequestTTY=no");
    if !config.key_path.is_empty() {
        ssh.arg("-i")
            .arg(&config.key_path)
            .arg("-o")
            .arg("IdentitiesOnly=yes");
    }
    ssh.arg("-l")
        .arg(&config.username)
        .arg(&config.host)
        .arg(format!("mkdir -p {parent} && cat > {target}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = ssh
        .spawn()
        .map_err(|e| format!("无法启动系统 OpenSSH：{e}"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "无法读取 SSH 错误输出。".to_string())?;
    let err_task = tokio::spawn(read_limited(stderr));
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法打开 SSH 文件传输通道。".to_string())?;
    stdin
        .write_all(contents)
        .await
        .map_err(|e| format!("发送 {relative} 失败：{e}"))?;
    drop(stdin);
    let status = match timeout(Duration::from_secs(180), child.wait()).await {
        Ok(result) => result.map_err(|e| format!("SSH 传输进程失败：{e}"))?,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(format!("传输 {relative} 超时，连接已终止。"));
        }
    };
    let (stderr, _) = err_task.await.map_err(|e| e.to_string())??;
    if !status.success() {
        return Err(format!(
            "传输 {relative} 失败：{}",
            String::from_utf8_lossy(&stderr)
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn ssh_upload_transfer(
    workspace: String,
    selected: Vec<String>,
    state: State<'_, SshGateway>,
) -> Result<String, String> {
    let config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    upload_transfer_with_config(
        &config,
        password.as_deref().map(String::as_str),
        &workspace,
        &selected,
    )
    .await
}

#[tauri::command]
pub async fn ssh_preview_download(
    remote_directory: String,
    state: State<'_, SshGateway>,
) -> Result<crate::transfer::TransferPreview, String> {
    let config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    let output = invoke_in(
        &config,
        password.as_deref().map(String::as_str),
        Some(&format!(
            "find . -maxdepth 8 -type f -printf '%P\\t%s\\n' | head -n 300"
        )),
        &remote_directory,
    )
    .await?;
    parse_remote_manifest(&output)
}

#[tauri::command]
pub async fn ssh_download_transfer(
    remote_directory: String,
    selected: Vec<String>,
    state: State<'_, SshGateway>,
) -> Result<Vec<crate::transfer::RemoteFileContent>, String> {
    if selected.is_empty() || selected.len() > 20 {
        return Err("请选择 1 到 20 个远端文件。".into());
    }
    let config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    let mut files = Vec::new();
    let mut total = 0usize;
    for relative in selected {
        if !crate::transfer::remote_path_allowed(&relative) {
            return Err(format!("远端路径 {relative} 不允许下载。"));
        }
        let quoted = shell_quote(&relative);
        let command = format!("p=$(realpath -e -- {quoted}) && root=$(realpath -e .) && case \"$p\" in \"$root\"/*) ;; *) exit 2 ;; esac && test -f \"$p\" && test ! -L \"$p\" && test \"$(wc -c < \"$p\")\" -le 131072 && base64 -w0 -- \"$p\"");
        let encoded = invoke_in(
            &config,
            password.as_deref().map(String::as_str),
            Some(&command),
            &remote_directory,
        )
        .await?;
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .map_err(|_| "远端文件编码无效，下载已停止。".to_owned())?;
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

fn parse_remote_manifest(output: &str) -> Result<crate::transfer::TransferPreview, String> {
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
    Ok(crate::transfer::TransferPreview {
        files,
        skipped_count,
        skipped_bytes,
    })
}

async fn upload_transfer_with_config(
    config: &SshConfig,
    password: Option<&str>,
    workspace: &str,
    selected: &[String],
) -> Result<String, String> {
    validate(config)?;
    let files = crate::transfer::validate_selection(workspace, selected)?;
    let mut sent = 0usize;
    for (relative, contents) in files {
        send_file(config, password, &relative, &contents).await?;
        sent += 1;
    }
    Ok(format!(
        "已向 {}@{}:{} 传输 {sent} 个文件。",
        config.username, config.host, config.remote_directory
    ))
}

pub(crate) async fn agent_upload_transfer(
    app: &tauri::AppHandle,
    workspace: String,
    remote_directory: String,
    selected: Vec<String>,
) -> Result<String, String> {
    let state = app.state::<SshGateway>();
    let mut config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    config.remote_directory = remote_directory;
    upload_transfer_with_config(
        &config,
        password.as_deref().map(String::as_str),
        &workspace,
        &selected,
    )
    .await
}

pub(crate) async fn agent_check_ready(app: &tauri::AppHandle) -> Result<(), String> {
    let config = app.state::<SshGateway>().config.lock().await.clone();
    validate(&config)
}

pub(crate) async fn agent_run_command(
    app: &tauri::AppHandle,
    command: String,
    remote_directory: String,
) -> Result<String, String> {
    let config = app.state::<SshGateway>().config.lock().await.clone();
    let state = app.state::<SshGateway>();
    let password = runtime_password(&state).await;
    invoke_in(
        &config,
        password.as_deref().map(String::as_str),
        Some(&command),
        &remote_directory,
    )
    .await
}

pub(crate) async fn agent_run_command_stream<F>(
    app: &tauri::AppHandle,
    command: String,
    remote_directory: String,
    on_chunk: F,
) -> Result<String, String>
where
    F: FnMut(String),
{
    let state = app.state::<SshGateway>();
    let config = state.config.lock().await.clone();
    let password = runtime_password(&state).await;
    invoke_in_stream(
        &config,
        password.as_deref().map(String::as_str),
        &command,
        &remote_directory,
        on_chunk,
    )
    .await
}
