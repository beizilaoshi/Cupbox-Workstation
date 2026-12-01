use std::{process::Stdio, time::Duration};
use tauri::State;
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

const OUTPUT_LIMIT: usize = 512 * 1024;
pub struct TerminalState;

async fn read_output<R: tokio::io::AsyncRead + Unpin>(
    mut stream: R,
) -> Result<(Vec<u8>, bool), String> {
    let mut bytes = Vec::new();
    let mut truncated = false;
    let mut chunk = [0; 8192];
    loop {
        let count = stream
            .read(&mut chunk)
            .await
            .map_err(|e| format!("读取终端输出失败：{e}"))?;
        if count == 0 {
            break;
        }
        let remaining = OUTPUT_LIMIT.saturating_sub(bytes.len());
        bytes.extend_from_slice(&chunk[..remaining.min(count)]);
        truncated |= count > remaining;
    }
    Ok((bytes, truncated))
}

#[tauri::command]
pub async fn terminal_run_local(
    workspace: String,
    command: String,
    _state: State<'_, TerminalState>,
) -> Result<String, String> {
    let cwd = std::fs::canonicalize(&workspace).map_err(|e| format!("工作区不可用：{e}"))?;
    if !cwd.is_dir()
        || command.trim().is_empty()
        || command.len() > 16_384
        || command.contains('\0')
    {
        return Err("请选择有效工作区，并输入不超过 16 KiB 的命令。".into());
    }
    let mut child = Command::new("powershell.exe")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &command,
        ])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("无法启动 Windows PowerShell：{e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取终端输出。".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "无法读取终端错误输出。".to_string())?;
    let out_task = tokio::spawn(read_output(stdout));
    let err_task = tokio::spawn(read_output(stderr));
    let status = match timeout(Duration::from_secs(180), child.wait()).await {
        Ok(result) => result.map_err(|e| format!("终端进程失败：{e}"))?,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err("命令超过 180 秒，已终止。".into());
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
    result.push_str(&format!(
        "\n[退出码：{}]",
        status
            .code()
            .map_or_else(|| "unknown".into(), |value| value.to_string())
    ));
    if out_truncated || err_truncated {
        result.push_str("\n[输出已截断：每路 512 KiB]");
    }
    Ok(result)
}
