use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path},
};

pub const MAX_FILES: usize = 300;
pub const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 50 * 1024 * 1024;
const MAX_SCAN_ENTRIES: usize = 100_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferFile {
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferPreview {
    pub files: Vec<TransferFile>,
    pub skipped_count: usize,
    pub skipped_bytes: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteFileContent {
    pub path: String,
    pub content: String,
    pub size: u64,
}

pub fn remote_path_allowed(relative: &str) -> bool {
    let path = Path::new(relative);
    if relative.is_empty()
        || relative.len() > 1024
        || path.is_absolute()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        || relative.contains('\\')
        || relative.chars().any(char::is_control)
    {
        return false;
    }
    let mut components = relative.split('/').peekable();
    while let Some(part) = components.next() {
        if secret_file(part) || (components.peek().is_some() && ignored_dir(part)) {
            return false;
        }
    }
    true
}

fn ignored_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        ".git"
            | ".ssh"
            | ".aws"
            | ".azure"
            | ".gnupg"
            | ".config"
            | "secrets"
            | "credentials"
            | "private"
            | "certs"
            | "node_modules"
            | "target"
            | "dist"
            | "build"
            | ".next"
            | ".venv"
            | "venv"
            | "vendor"
            | "coverage"
    )
}

fn secret_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == ".env"
        || lower.starts_with(".env.")
        || lower.ends_with(".pem")
        || lower.ends_with(".key")
        || lower.ends_with(".p12")
        || lower.ends_with(".pfx")
        || lower.ends_with(".p8")
        || lower.ends_with(".der")
        || lower.ends_with(".crt")
        || lower.ends_with(".jks")
        || lower == ".npmrc"
        || lower == ".pypirc"
        || lower == ".netrc"
        || lower == "authorized_keys"
        || lower == "kubeconfig"
        || lower.contains("credential")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("id_rsa")
        || lower.contains("id_ed25519")
        || lower.contains("id_ecdsa")
}

pub fn scan(root: &str) -> Result<TransferPreview, String> {
    let root = fs::canonicalize(root).map_err(|e| format!("无法读取工作区：{e}"))?;
    if !root.is_dir() {
        return Err("工作区必须是文件夹。".into());
    }
    let mut pending = vec![root.clone()];
    let mut files = Vec::new();
    let mut total = 0u64;
    let mut skipped_count = 0usize;
    let mut skipped_bytes = 0u64;
    let mut visited = 0usize;
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir)
            .map_err(|e| format!("无法扫描工作区目录：{e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("无法读取工作区条目：{e}"))?;
        let mut entries = entries;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            visited += 1;
            if visited > MAX_SCAN_ENTRIES {
                return Err("工作区条目超过 100,000 个；请先排除生成目录后重试。".into());
            }
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("无法检查工作区条目：{e}"))?;
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if !ignored_dir(&entry.file_name().to_string_lossy()) {
                    pending.push(path);
                }
                continue;
            }
            if !kind.is_file() || secret_file(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let size = entry
                .metadata()
                .map_err(|e| format!("无法读取文件信息：{e}"))?
                .len();
            if size > MAX_FILE_BYTES {
                skipped_count += 1;
                skipped_bytes = skipped_bytes.saturating_add(size);
                continue;
            }
            if files.len() >= MAX_FILES || total.saturating_add(size) > MAX_TOTAL_BYTES {
                skipped_count += 1;
                skipped_bytes = skipped_bytes.saturating_add(size);
                continue;
            }
            total = total.saturating_add(size);
            let relative = path.strip_prefix(&root).map_err(|_| "工作区路径越界")?;
            let path_text = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            files.push(TransferFile {
                path: path_text,
                size,
            });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(TransferPreview {
        files,
        skipped_count,
        skipped_bytes,
    })
}

pub fn read_file(root: &str, relative: &str) -> Result<Vec<u8>, String> {
    let root = fs::canonicalize(root).map_err(|e| format!("无法读取工作区：{e}"))?;
    let rel = Path::new(relative);
    if relative.is_empty()
        || rel.is_absolute()
        || rel.components().any(|c| !matches!(c, Component::Normal(_)))
        || relative.contains('\\')
    {
        return Err("传输清单包含无效路径。".into());
    }
    let path = root.join(rel);
    let meta = fs::symlink_metadata(&path).map_err(|e| format!("无法读取 {relative}：{e}"))?;
    if !meta.is_file()
        || meta.file_type().is_symlink()
        || secret_file(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
        )
        || meta.len() > MAX_FILE_BYTES
    {
        return Err(format!("文件 {relative} 已变化或不允许传输。"));
    }
    let canonical = fs::canonicalize(&path).map_err(|e| format!("无法确认文件路径：{e}"))?;
    if !canonical.starts_with(&root) {
        return Err("文件路径超出工作区。".into());
    }
    fs::read(canonical).map_err(|e| format!("无法读取 {relative}：{e}"))
}

pub fn validate_selection(
    root: &str,
    selected: &[String],
) -> Result<Vec<(String, Vec<u8>)>, String> {
    if selected.is_empty() || selected.len() > MAX_FILES {
        return Err("请选择 1 到 300 个文件。".into());
    }
    let candidates = scan(root)?;
    let allowed: std::collections::HashSet<&str> = candidates
        .files
        .iter()
        .map(|item| item.path.as_str())
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut total = 0usize;
    let mut files = Vec::with_capacity(selected.len());
    for path in selected {
        if !allowed.contains(path.as_str()) || !seen.insert(path.as_str()) {
            return Err(format!("{path} 不在当前安全传输清单中。"));
        }
        let bytes = read_file(root, path)?;
        total = total.saturating_add(bytes.len());
        if total > MAX_TOTAL_BYTES as usize {
            return Err("选中文件总计超过 50 MiB。".into());
        }
        files.push((path.clone(), bytes));
    }
    Ok(files)
}
