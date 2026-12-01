use serde::Serialize;
use std::{
    path::{Component, Path},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

const OUTPUT_LIMIT: usize = 1024 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitChange {
    path: String,
    index_status: String,
    worktree_status: String,
    untracked: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatus {
    branch: String,
    changes: Vec<GitChange>,
    clean: bool,
}

async fn run_git(root: &str, args: &[String]) -> Result<(i32, Vec<u8>), String> {
    let root_path = std::fs::canonicalize(root).map_err(|e| format!("工作区不可用：{e}"))?;
    if !root_path.is_dir() {
        return Err("工作区必须是目录。".into());
    }
    let mut command = Command::new("git");
    command
        .arg("-c")
        .arg("core.quotepath=false")
        .args(args)
        .current_dir(&root_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().map_err(|e| format!("无法启动 Git：{e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取 Git 输出。".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "无法读取 Git 错误输出。".to_string())?;
    let out_task = tokio::spawn(read_limited(stdout));
    let err_task = tokio::spawn(read_limited(stderr));
    let status = match timeout(TIME_LIMIT, child.wait()).await {
        Ok(result) => result.map_err(|e| format!("Git 进程失败：{e}"))?,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err("Git 操作超过 30 秒，已终止。".into());
        }
    };
    let (output, truncated) = out_task.await.map_err(|e| e.to_string())??;
    let (error, error_truncated) = err_task.await.map_err(|e| e.to_string())??;
    if truncated || error_truncated {
        return Err("Git 输出超过 1 MiB 上限。".into());
    }
    if !status.success() {
        return Err(String::from_utf8_lossy(&error)
            .chars()
            .take(1000)
            .collect::<String>());
    }
    Ok((status.code().unwrap_or(0), output))
}

async fn read_limited<R: tokio::io::AsyncRead + Unpin>(
    mut input: R,
) -> Result<(Vec<u8>, bool), String> {
    let mut output = Vec::new();
    let mut buffer = [0; 8192];
    let mut exceeded = false;
    loop {
        let count = input
            .read(&mut buffer)
            .await
            .map_err(|e| format!("读取 Git 输出失败：{e}"))?;
        if count == 0 {
            break;
        }
        let remaining = OUTPUT_LIMIT.saturating_sub(output.len());
        output.extend_from_slice(&buffer[..remaining.min(count)]);
        exceeded |= count > remaining;
    }
    Ok((output, exceeded))
}

async fn status_internal(workspace: &str) -> Result<GitStatus, String> {
    let (_, root_bytes) =
        run_git(workspace, &["rev-parse".into(), "--show-toplevel".into()]).await?;
    let reported =
        String::from_utf8(root_bytes).map_err(|_| "Git 根目录路径编码无效。".to_string())?;
    let expected = std::fs::canonicalize(workspace).map_err(|e| format!("工作区不可用：{e}"))?;
    let actual =
        std::fs::canonicalize(reported.trim()).map_err(|e| format!("Git 根目录不可用：{e}"))?;
    if actual != expected {
        return Err("请将工作区直接设为 Git 仓库根目录，再执行版本控制操作。".into());
    }
    let (code, output) = run_git(
        workspace,
        &[
            "status".into(),
            "--porcelain=v1".into(),
            "--branch".into(),
            "--untracked-files=all".into(),
        ],
    )
    .await?;
    let _ = code;
    let text = String::from_utf8(output)
        .map_err(|_| "Git 状态包含非 UTF-8 路径，无法显示。".to_string())?;
    let mut branch = "（未知分支）".to_string();
    let mut changes = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if index == 0 {
            branch = line.strip_prefix("## ").unwrap_or(line).to_string();
            continue;
        }
        if line.len() < 3 {
            continue;
        }
        let status = &line[..2];
        let path = line[3..].to_string();
        if !path.is_empty() {
            changes.push(GitChange {
                path,
                index_status: status[..1].to_string(),
                worktree_status: status[1..].to_string(),
                untracked: status == "??",
            });
        }
    }
    Ok(GitStatus {
        clean: changes.is_empty(),
        branch,
        changes,
    })
}

fn validate_relative(path: &str) -> Result<(), String> {
    let parsed = Path::new(path);
    if path.is_empty()
        || parsed.is_absolute()
        || parsed
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        || path.contains('\0')
        || path.contains('\\')
    {
        return Err("Git 文件路径无效。".into());
    }
    Ok(())
}

fn sensitive_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.split('/').any(|part| {
        matches!(
            part,
            ".ssh" | ".aws" | ".azure" | ".gnupg" | "secrets" | "credentials" | "private" | "certs"
        )
    }) || lower.split('/').last().is_some_and(|name| {
        name.starts_with(".env")
            || name.ends_with(".pem")
            || name.ends_with(".key")
            || name.ends_with(".p12")
            || name.ends_with(".pfx")
            || name.ends_with(".p8")
            || name.ends_with(".der")
            || name.ends_with(".crt")
            || name.ends_with(".jks")
            || name == ".npmrc"
            || name == ".pypirc"
            || name == ".netrc"
            || name == "kubeconfig"
            || name.contains("secret")
            || name.contains("credential")
            || name.contains("token")
            || name.contains("id_rsa")
            || name.contains("id_ed25519")
    })
}

async fn validate_change(workspace: &str, path: &str) -> Result<GitChange, String> {
    validate_relative(path)?;
    let status = status_internal(workspace).await?;
    status
        .changes
        .into_iter()
        .find(|change| change.path == path)
        .ok_or_else(|| "所选文件已不在当前变更清单中，请刷新状态。".into())
}

#[tauri::command]
pub async fn git_view_status(workspace: String) -> Result<GitStatus, String> {
    git_view_status_inner(&workspace).await
}

pub async fn git_view_status_inner(workspace: &str) -> Result<GitStatus, String> {
    status_internal(workspace).await
}

#[tauri::command]
pub async fn git_view_diff(
    workspace: String,
    path: String,
    staged: bool,
) -> Result<String, String> {
    let change = validate_change(&workspace, &path).await?;
    if change.untracked {
        if staged {
            return Ok("未跟踪文件没有暂存区差异。".into());
        }
        let root = std::fs::canonicalize(&workspace).map_err(|e| format!("工作区不可用：{e}"))?;
        let full = root.join(&path);
        let meta = std::fs::symlink_metadata(&full).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 512 * 1024 {
            return Err("未跟踪文件仅支持预览不超过 512 KiB 的普通文件。".into());
        }
        let data = std::fs::read(full).map_err(|e| e.to_string())?;
        if data.contains(&0) {
            return Err("二进制文件不支持文本差异预览。".into());
        }
        let content =
            String::from_utf8(data).map_err(|_| "文件不是 UTF-8 文本，无法预览。".to_string())?;
        return Ok(content
            .lines()
            .enumerate()
            .map(|(i, line)| format!("{:>5} +{line}\n", i + 1))
            .collect::<String>()
            .chars()
            .take(OUTPUT_LIMIT)
            .collect());
    }
    let pathspec = format!(":(literal){path}");
    let mut args = vec![
        "diff".to_string(),
        "--no-ext-diff".to_string(),
        "--no-color".to_string(),
    ];
    if staged {
        args.push("--cached".into());
    }
    args.push("--".into());
    args.push(pathspec);
    let (_, bytes) = run_git(&workspace, &args).await?;
    String::from_utf8(bytes).map_err(|_| "Git 差异包含非 UTF-8 内容。".into())
}

#[tauri::command]
pub async fn git_view_staged_diff(workspace: String) -> Result<String, String> {
    let (_, bytes) = run_git(
        &workspace,
        &[
            "diff".into(),
            "--cached".into(),
            "--no-ext-diff".into(),
            "--no-color".into(),
        ],
    )
    .await?;
    String::from_utf8(bytes).map_err(|_| "暂存差异包含非 UTF-8 内容。".into())
}

#[tauri::command]
pub async fn git_view_stage(workspace: String, path: String) -> Result<(), String> {
    validate_change(&workspace, &path).await?;
    if sensitive_path(&path) {
        return Err("出于凭据保护，版本控制面板拒绝暂存密钥和凭据类路径。".into());
    }
    let spec = format!(":(literal){path}");
    run_git(&workspace, &["add".into(), "--".into(), spec]).await?;
    Ok(())
}

#[tauri::command]
pub async fn git_view_unstage(workspace: String, path: String) -> Result<(), String> {
    validate_change(&workspace, &path).await?;
    let spec = format!(":(literal){path}");
    run_git(
        &workspace,
        &["restore".into(), "--staged".into(), "--".into(), spec],
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn git_view_commit(
    workspace: String,
    message: String,
    expected_staged_diff: String,
) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() || message.len() > 500 || message.chars().any(char::is_control) {
        return Err("提交说明不能为空、最多 500 字节且不能含控制字符。".into());
    }
    let status = status_internal(&workspace).await?;
    if !status
        .changes
        .iter()
        .any(|change| change.index_status != " " && change.index_status != "?")
    {
        return Err("暂存区没有可提交的变更。".into());
    }
    let (_, current_diff) = run_git(
        &workspace,
        &[
            "diff".into(),
            "--cached".into(),
            "--no-ext-diff".into(),
            "--no-color".into(),
        ],
    )
    .await?;
    if current_diff != expected_staged_diff.as_bytes() {
        return Err("暂存区在审阅后发生变化；请刷新差异并重新批准提交。".into());
    }
    let (_, staged_paths) = run_git(
        &workspace,
        &[
            "diff".into(),
            "--cached".into(),
            "--name-only".into(),
            "-z".into(),
        ],
    )
    .await?;
    for path in staged_paths
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let path = std::str::from_utf8(path).map_err(|_| "暂存文件路径不是 UTF-8。".to_string())?;
        if sensitive_path(path) {
            return Err(format!(
                "暂存区包含凭据类路径 {path}；请先撤销其暂存，再提交。"
            ));
        }
    }
    run_git(
        &workspace,
        &["commit".into(), "-m".into(), message.to_string()],
    )
    .await?;
    Ok("提交完成。Git hooks 已按仓库配置执行。".into())
}

#[tauri::command]
pub async fn git_view_root(workspace: String) -> Result<String, String> {
    let (_, bytes) = run_git(&workspace, &["rev-parse".into(), "--show-toplevel".into()]).await?;
    let root = String::from_utf8(bytes)
        .map_err(|_| "Git 根目录路径编码无效。".to_string())?
        .trim()
        .to_string();
    let expected = std::fs::canonicalize(&workspace).map_err(|e| e.to_string())?;
    let actual = std::fs::canonicalize(&root).map_err(|e| e.to_string())?;
    if expected != actual {
        return Err("请将工作区直接设为 Git 仓库根目录，再执行版本控制操作。".into());
    }
    Ok(root)
}
