use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use russh::{
    client::{self, Handle},
    keys::{known_hosts, PublicKeyOrCertificate},
    ChannelMsg, Disconnect,
};
use tokio::{
    io::{copy_bidirectional, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{oneshot, Mutex},
    task::{JoinHandle, JoinSet},
    time::timeout,
};

const OUTPUT_LIMIT: usize = 512 * 1024;

pub struct ExecResult {
    pub output: String,
    pub exit_status: u32,
}

struct HostVerifier {
    host: String,
    port: u16,
    trusted: Arc<AtomicBool>,
    checked_key: Arc<AtomicBool>,
}

impl client::Handler for HostVerifier {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        self.checked_key.store(true, Ordering::SeqCst);
        let trusted =
            known_hosts::check_known_hosts(&self.host, self.port, &server_public_key.public_key())
                .unwrap_or(false);
        self.trusted.store(trusted, Ordering::SeqCst);
        Ok(trusted)
    }
}

type PasswordHandle = Handle<HostVerifier>;

async fn connect(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
) -> Result<PasswordHandle, String> {
    let config = Arc::new(client::Config::default());
    let trusted = Arc::new(AtomicBool::new(false));
    let checked_key = Arc::new(AtomicBool::new(false));
    let handler = HostVerifier {
        host: host.to_owned(),
        port,
        trusted: trusted.clone(),
        checked_key: checked_key.clone(),
    };
    let result = timeout(
        Duration::from_secs(25),
        async {
            let mut session = client::connect(config, (host, port), handler)
                .await
                .map_err(|error| if checked_key.load(Ordering::SeqCst) && !trusted.load(Ordering::SeqCst) { format!("服务器 {host}:{port} 的主机密钥不在本机 known_hosts 中或已变更；为避免连接到冒名主机，Cupbox 已拒绝连接。") } else { format_ssh_error(&error.to_string(), host, port) })?;
            let authenticated = session
                .authenticate_password(username, password.to_owned())
                .await
                .map_err(|error| format_ssh_error(&error.to_string(), host, port))?;
            if !authenticated.success() {
                return Err("SSH 密码认证失败；请检查用户名、口令和服务器认证策略。".to_owned());
            }
            Ok(session)
        },
    )
    .await
    .map_err(|_| "SSH 连接或密码认证超时（25 秒）。".to_owned())??;
    Ok(result)
}

fn format_ssh_error(message: &str, host: &str, port: u16) -> String {
    if message.to_ascii_lowercase().contains("check_server_key")
        || message.to_ascii_lowercase().contains("server key")
    {
        format!("服务器 {host}:{port} 的主机密钥不在本机 known_hosts 中或已变更；为避免连接到冒名主机，Cupbox 已拒绝连接。")
    } else {
        format!("SSH 连接失败：{message}")
    }
}

pub async fn execute<F>(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    command: &str,
    stdin: Option<Vec<u8>>,
    mut on_chunk: F,
) -> Result<ExecResult, String>
where
    F: FnMut(String),
{
    timeout(Duration::from_secs(180), async {
        let session = connect(host, port, username, password).await?;
        let mut channel = session
            .channel_open_session()
            .await
            .map_err(|e| format!("无法打开 SSH 会话：{e}"))?;
        channel
            .exec(true, command.as_bytes())
            .await
            .map_err(|e| format!("无法请求远程命令：{e}"))?;
        if let Some(input) = stdin {
            channel
                .data_bytes(input)
                .await
                .map_err(|e| format!("无法发送 SSH 输入数据：{e}"))?;
            channel
                .eof()
                .await
                .map_err(|e| format!("无法结束 SSH 输入数据：{e}"))?;
        }

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut status = None;
        let mut stdout_truncated = false;
        let mut stderr_truncated = false;
        while let Some(message) = channel.wait().await {
            match message {
                ChannelMsg::Data { data } => {
                    append_limited(&mut stdout, &data, &mut stdout_truncated, &mut on_chunk)
                }
                ChannelMsg::ExtendedData { data, .. } => {
                    append_limited(&mut stderr, &data, &mut stderr_truncated, &mut on_chunk)
                }
                ChannelMsg::ExitStatus { exit_status } => status = Some(exit_status),
                ChannelMsg::Close => break,
                _ => {}
            }
        }
        let status = status.ok_or_else(|| "SSH 会话关闭时未返回远程命令退出状态。".to_owned())?;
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
        if stdout_truncated || stderr_truncated {
            result.push_str("\n[输出已截断：stdout/stderr 每路上限 512 KiB]");
        }
        let _ = session
            .disconnect(Disconnect::ByApplication, "", "en")
            .await;
        Ok(ExecResult {
            output: result,
            exit_status: status,
        })
    })
    .await
    .map_err(|_| "SSH 操作超时（180 秒）。".to_owned())?
}

fn append_limited<F: FnMut(String)>(
    buffer: &mut Vec<u8>,
    data: &[u8],
    truncated: &mut bool,
    on_chunk: &mut F,
) {
    let remaining = OUTPUT_LIMIT.saturating_sub(buffer.len());
    let accepted = remaining.min(data.len());
    buffer.extend_from_slice(&data[..accepted]);
    if accepted > 0 {
        on_chunk(String::from_utf8_lossy(&data[..accepted]).into_owned());
    }
    *truncated |= accepted < data.len();
}

pub struct PasswordTunnel {
    cancel: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl PasswordTunnel {
    pub async fn stop(mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = cancel.send(());
        }
        let _ = timeout(Duration::from_secs(2), &mut self.task).await;
        self.task.abort();
    }
}

pub async fn start_tunnel(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    remote_port: u16,
) -> Result<(u16, PasswordTunnel), String> {
    let session = connect(host, port, username, password).await?;
    let local = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("无法分配本地预览端口：{e}"))?;
    let local_port = local.local_addr().map_err(|e| e.to_string())?.port();
    let handle = Arc::new(Mutex::new(session));
    let (cancel, mut cancelled) = oneshot::channel();
    let task = tokio::spawn(async move {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                _ = &mut cancelled => break,
                accepted = local.accept() => {
                    let Ok((client, origin)) = accepted else { break };
                    let session = handle.clone();
                    connections.spawn(async move { forward_connection(session, client, origin, remote_port).await; });
                }
                _ = connections.join_next(), if !connections.is_empty() => {}
            }
        }
        connections.shutdown().await;
        let _ = handle
            .lock()
            .await
            .disconnect(Disconnect::ByApplication, "", "en")
            .await;
    });
    Ok((
        local_port,
        PasswordTunnel {
            cancel: Some(cancel),
            task,
        },
    ))
}

async fn forward_connection(
    session: Arc<Mutex<PasswordHandle>>,
    mut client: TcpStream,
    origin: SocketAddr,
    remote_port: u16,
) {
    let channel = {
        let handle = session.lock().await;
        handle
            .channel_open_direct_tcpip(
                "127.0.0.1",
                u32::from(remote_port),
                origin.ip().to_string(),
                u32::from(origin.port()),
            )
            .await
    };
    if let Ok(channel) = channel {
        let mut stream = channel.into_stream();
        let _ = copy_bidirectional(&mut client, &mut stream).await;
        let _ = stream.shutdown().await;
    }
}
