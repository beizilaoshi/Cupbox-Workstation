use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::State;

const MAX_FILES: usize = 20_000;
const MAX_FILE_BYTES: u64 = 512 * 1024;
const MAX_INDEX_BYTES: usize = 24 * 1024 * 1024;
const MAX_QUERY_BYTES: usize = 256;
const MAX_MEMORY_BYTES: usize = 128 * 1024;
const MAX_AGENT_MEMORY_BYTES: usize = 24 * 1024;
const MAX_EXCLUDES: usize = 100;
const MAX_EXCLUDE_BYTES: usize = 512;
const MAX_SYMBOLS: usize = 20_000;

#[derive(Clone, Serialize, Deserialize)]
struct IndexedFile {
    path: String,
    content: String,
    bytes: usize,
    #[serde(default)]
    modified_ns: u128,
    #[serde(default)]
    source_bytes: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct IndexedSymbol {
    name: String,
    kind: String,
    path: String,
    line: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexSummary {
    files: usize,
    bytes: usize,
    indexed_at: String,
    symbol_count: usize,
    updated_files: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    path: String,
    line: usize,
    snippet: String,
    score: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolHit {
    name: String,
    kind: String,
    path: String,
    line: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMemory {
    content: String,
    exists: bool,
}

#[derive(Default)]
struct LocalContextState {
    busy_workspaces: Mutex<Vec<PathBuf>>,
}

#[derive(Clone)]
pub struct LocalContextGateway {
    root: PathBuf,
    state: std::sync::Arc<LocalContextState>,
}

impl LocalContextGateway {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            state: std::sync::Arc::new(LocalContextState::default()),
        }
    }
    fn workspace_dir(&self, workspace: &str) -> Result<(PathBuf, PathBuf), String> {
        let root = Path::new(workspace)
            .canonicalize()
            .map_err(|e| format!("工作区不可用：{e}"))?;
        if !root.is_dir() {
            return Err("所选工作区不是目录".into());
        }
        let identity = root.to_string_lossy().to_lowercase();
        let directory = self.root.join(format!("{:016x}", stable_hash(&identity)));
        Ok((root, directory))
    }
    fn index_path(&self, workspace: &str) -> Result<PathBuf, String> {
        Ok(self.workspace_dir(workspace)?.1.join("index.json"))
    }
    fn symbols_path(&self, workspace: &str) -> Result<PathBuf, String> {
        Ok(self.workspace_dir(workspace)?.1.join("symbols.json"))
    }
    fn memory_path(&self, workspace: &str) -> Result<PathBuf, String> {
        Ok(self.workspace_dir(workspace)?.1.join("memory.md"))
    }
    fn excludes_path(&self, workspace: &str) -> Result<PathBuf, String> {
        Ok(self.workspace_dir(workspace)?.1.join("excludes.json"))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexExcludes {
    pub paths: Vec<String>,
}

fn normalize_excludes(paths: Vec<String>) -> Result<Vec<String>, String> {
    if paths.len() > MAX_EXCLUDES {
        return Err("最多可配置 100 条排除路径。".into());
    }
    let mut result = Vec::new();
    for raw in paths {
        let path = raw.trim().replace('\\', "/").trim_matches('/').to_string();
        if path.is_empty() {
            continue;
        }
        if path.len() > MAX_EXCLUDE_BYTES
            || path.split('/').any(|part| part == ".." || part == ".")
            || path.contains(':')
            || path.contains('\0')
        {
            return Err(
                "排除项须是工作区内的相对路径，单条最多 512 字节，不能包含 . 或 .. 路径段。".into(),
            );
        }
        if !result.contains(&path) {
            result.push(path);
        }
    }
    Ok(result)
}

fn stable_hash(value: &str) -> u64 {
    value
        .as_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
}

fn context_dir(index_root: &Path, workspace: &Path) -> Result<PathBuf, String> {
    let root = workspace
        .canonicalize()
        .map_err(|e| format!("工作区不可用：{e}"))?;
    let identity = root.to_string_lossy().to_lowercase();
    Ok(index_root.join(format!("{:016x}", stable_hash(&identity))))
}

pub fn search_index_for_agent(
    index_root: &Path,
    workspace: &Path,
    query: &str,
) -> Result<Vec<SearchHit>, String> {
    if query.trim().is_empty() || query.len() > MAX_QUERY_BYTES {
        return Err("搜索词不能为空且不能超过 256 字节".into());
    }
    let raw = fs::read(context_dir(index_root, workspace)?.join("index.json"))
        .map_err(|_| "当前工作区尚无索引，请先在“索引与记忆”中建立索引".to_string())?;
    if raw.len() > MAX_INDEX_BYTES + 2 * 1024 * 1024 {
        return Err("本地索引文件超过读取上限，请删除后重建".into());
    }
    let value: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|e| format!("本地索引无法读取：{e}"))?;
    let files: Vec<IndexedFile> = serde_json::from_value(value["files"].clone())
        .map_err(|e| format!("本地索引格式错误：{e}"))?;
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|term| term.to_lowercase())
        .collect();
    let mut hits = Vec::new();
    for file in files {
        for (line_index, line) in file.content.lines().enumerate() {
            let lower = line.to_lowercase();
            let score = terms
                .iter()
                .filter(|term| lower.contains(term.as_str()))
                .count();
            if score == 0 {
                continue;
            }
            hits.push(SearchHit {
                path: file.path.clone(),
                line: line_index + 1,
                snippet: line.trim().chars().take(320).collect(),
                score,
            });
            if hits.len() >= 500 {
                break;
            }
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.line.cmp(&b.line))
    });
    hits.truncate(10);
    Ok(hits)
}

pub fn read_memory_for_agent(index_root: &Path, workspace: &Path) -> Result<String, String> {
    let path = context_dir(index_root, workspace)?.join("memory.md");
    let content = match fs::read_to_string(path) {
        Ok(value) => value,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => return Err(format!("读取项目记忆失败：{e}")),
    };
    if content.len() > MAX_MEMORY_BYTES {
        return Err("项目记忆超出 128 KB 上限".into());
    }
    if content.len() > MAX_AGENT_MEMORY_BYTES {
        return Err("项目记忆超过 24 KB；请在“索引与记忆”中精简后再供 Agent 使用".into());
    }
    Ok(content)
}
fn skipped_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name.to_ascii_lowercase().as_str(),
            "node_modules" | "target" | "dist" | "build" | "vendor" | "coverage" | "out"
        )
}
fn text_candidate(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "md" | "mdx"
            | "txt"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "json"
            | "jsonc"
            | "toml"
            | "yaml"
            | "yml"
            | "html"
            | "css"
            | "scss"
            | "less"
            | "py"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "php"
            | "rb"
            | "sh"
            | "sql"
            | "xml"
            | "svg"
            | "vue"
            | "svelte"
            | "astro"
            | "gitignore"
            | "dockerfile"
            | "makefile"
    )
}

fn symbol_kind(line: &str) -> Option<(&'static str, String)> {
    let mut value = line.trim_start();
    if value.starts_with("#") || value.starts_with("//") || value.starts_with("*") {
        return None;
    }
    for prefix in [
        "pub(crate) ",
        "pub(super) ",
        "pub ",
        "export default ",
        "export ",
        "async ",
        "default ",
        "static ",
        "abstract ",
        "unsafe ",
        "extern ",
    ] {
        if let Some(rest) = value.strip_prefix(prefix) {
            value = rest.trim_start();
        }
    }
    let definitions: &[(&str, &str)] = &[
        ("function ", "function"),
        ("fn ", "function"),
        ("def ", "function"),
        ("func ", "function"),
        ("class ", "class"),
        ("interface ", "interface"),
        ("trait ", "trait"),
        ("struct ", "struct"),
        ("enum ", "enum"),
        ("type ", "type"),
        ("mod ", "module"),
    ];
    for (prefix, kind) in definitions {
        if let Some(rest) = value.strip_prefix(prefix) {
            let name: String = rest
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '$')
                .collect();
            if name.len() > 1 && !name.chars().next().is_some_and(char::is_numeric) {
                return Some((kind, name));
            }
        }
    }
    None
}

fn collect_symbols(files: &[IndexedFile]) -> Vec<IndexedSymbol> {
    let mut symbols = Vec::new();
    for file in files {
        for (line_index, line) in file.content.lines().enumerate() {
            if let Some((kind, name)) = symbol_kind(line) {
                symbols.push(IndexedSymbol {
                    name,
                    kind: kind.to_string(),
                    path: file.path.clone(),
                    line: line_index + 1,
                });
                if symbols.len() >= MAX_SYMBOLS {
                    return symbols;
                }
            }
        }
    }
    symbols
}

fn sensitive_filename(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name.starts_with(".env")
        || name.contains("secret")
        || name.contains("credential")
        || name.contains("token")
        || name.contains("private-key")
        || name == "id_rsa"
        || name == "id_ed25519"
}

fn redact_sensitive_lines(content: &str) -> String {
    content
        .lines()
        .map(|line| {
            let lower = line.to_ascii_lowercase();
            let assignment = line.contains('=') || line.contains(':');
            let looks_sensitive = assignment
                && [
                    "api_key",
                    "api-key",
                    "apikey",
                    "access_token",
                    "refresh_token",
                    "password",
                    "client_secret",
                    "private_key",
                    "secret_key",
                    "credential",
                ]
                .iter()
                .any(|needle| lower.contains(needle));
            if looks_sensitive {
                "[redacted sensitive setting]"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn scan_directory(
    root: &Path,
    current: &Path,
    depth: usize,
    visited: &mut usize,
    files: &mut Vec<IndexedFile>,
    total: &mut usize,
    exclusions: &[String],
    cached: &std::collections::HashMap<String, IndexedFile>,
    updated: &mut usize,
) -> Result<(), String> {
    if files.len() >= MAX_FILES || *total >= MAX_INDEX_BYTES || depth > 64 || *visited >= 100_000 {
        return Ok(());
    }
    let entries = fs::read_dir(current).map_err(|e| format!("读取目录失败：{e}"))?;
    for item in entries {
        if files.len() >= MAX_FILES || *total >= MAX_INDEX_BYTES || *visited >= 100_000 {
            break;
        }
        *visited += 1;
        let item = match item {
            Ok(item) => item,
            Err(_) => continue,
        };
        let name = item.file_name();
        let name = name.to_string_lossy();
        let path = item.path();
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let relative_lower = relative.to_lowercase();
        if exclusions.iter().any(|excluded| {
            let excluded = excluded.to_lowercase();
            relative_lower == excluded || relative_lower.starts_with(&format!("{excluded}/"))
        }) {
            continue;
        }
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if skipped_dir(name.as_ref()) {
                continue;
            }
            scan_directory(
                root,
                &path,
                depth + 1,
                visited,
                files,
                total,
                exclusions,
                cached,
                updated,
            )?;
            continue;
        }
        if !meta.is_file()
            || meta.len() == 0
            || meta.len() > MAX_FILE_BYTES
            || !text_candidate(&path)
            || sensitive_filename(&path)
        {
            continue;
        }
        let canonical = match path.canonicalize() {
            Ok(value) => value,
            Err(_) => continue,
        };
        if !canonical.starts_with(root) {
            continue;
        }
        let relative = canonical
            .strip_prefix(root)
            .unwrap_or(&canonical)
            .to_string_lossy()
            .replace('\\', "/");
        let modified_ns = meta
            .modified()
            .ok()
            .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_nanos());
        if let Some(previous) = cached.get(&relative).filter(|old| {
            old.modified_ns == modified_ns
                && old.source_bytes == meta.len()
                && old.bytes <= MAX_FILE_BYTES as usize
        }) {
            if total.saturating_add(previous.content.len()) > MAX_INDEX_BYTES {
                break;
            }
            *total = total.saturating_add(previous.content.len());
            files.push(previous.clone());
            continue;
        }
        let bytes = match fs::read(&canonical) {
            Ok(bytes) => bytes,
            Err(_) => continue,
        };
        if bytes.contains(&0) {
            continue;
        }
        let content = match String::from_utf8(bytes) {
            Ok(value) => redact_sensitive_lines(&value),
            Err(_) => continue,
        };
        if total.saturating_add(content.len()) > MAX_INDEX_BYTES {
            break;
        }
        *total = total.saturating_add(content.len());
        files.push(IndexedFile {
            path: relative,
            bytes: content.len(),
            modified_ns,
            source_bytes: meta.len(),
            content,
        });
        *updated += 1;
    }
    Ok(())
}

#[tauri::command]
pub async fn local_index_build(
    workspace: String,
    state: State<'_, LocalContextGateway>,
) -> Result<IndexSummary, String> {
    let (root, dir) = state.workspace_dir(&workspace)?;
    let exclusions: Vec<String> = fs::read(dir.join("excludes.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<IndexExcludes>(&bytes).ok())
        .map(|value| value.paths)
        .unwrap_or_default();
    {
        let mut busy = state
            .state
            .busy_workspaces
            .lock()
            .map_err(|_| "索引状态不可用")?;
        if busy.contains(&root) {
            return Err("该工作区的索引正在建立".into());
        }
        busy.push(root.clone());
    }
    let cached: std::collections::HashMap<String, IndexedFile> = fs::read(dir.join("index.json"))
        .ok()
        .filter(|bytes| bytes.len() <= MAX_INDEX_BYTES + 2 * 1024 * 1024)
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| serde_json::from_value::<Vec<IndexedFile>>(value["files"].clone()).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|file| (file.path.clone(), file))
        .collect();
    let scan_root = root.clone();
    let index_dir = dir.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut files = Vec::new(); let mut total = 0; let mut visited = 0; let mut updated = 0;
        scan_directory(&scan_root, &scan_root, 0, &mut visited, &mut files, &mut total, &exclusions, &cached, &mut updated)?;
        fs::create_dir_all(&index_dir).map_err(|e| format!("无法创建本地索引目录：{e}"))?;
        let indexed_at = chrono_now();
        let symbols = collect_symbols(&files);
        let symbol_count = symbols.len();
        let symbol_bytes = serde_json::to_vec(&symbols).map_err(|e| e.to_string())?;
        fs::write(index_dir.join("symbols.json"), symbol_bytes).map_err(|e| format!("无法写入符号索引：{e}"))?;
        let payload = serde_json::json!({ "workspace": scan_root.to_string_lossy(), "indexedAt": indexed_at, "files": files });
        let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        fs::write(index_dir.join("index.json"), bytes).map_err(|e| format!("无法写入本地索引：{e}"))?;
        Ok(IndexSummary { files: payload["files"].as_array().map_or(0, Vec::len), bytes: total, indexed_at, symbol_count, updated_files: updated })
    }).await.map_err(|e| format!("索引任务失败：{e}"))?;
    if let Ok(mut busy) = state.state.busy_workspaces.lock() {
        busy.retain(|path| path != &root);
    }
    result
}

#[tauri::command]
pub fn local_index_search(
    workspace: String,
    query: String,
    state: State<'_, LocalContextGateway>,
) -> Result<Vec<SearchHit>, String> {
    search_index_for_agent(&state.root, Path::new(&workspace), query.trim())
}

#[tauri::command]
pub fn local_index_summary(
    workspace: String,
    state: State<'_, LocalContextGateway>,
) -> Result<Option<IndexSummary>, String> {
    let path = state.index_path(&workspace)?;
    if fs::metadata(&path)
        .map(|meta| meta.len() > (MAX_INDEX_BYTES + 2 * 1024 * 1024) as u64)
        .unwrap_or(false)
    {
        return Err("本地索引超过读取上限，请删除后重建".into());
    }
    let raw = match fs::read(path) {
        Ok(value) => value,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("读取索引失败：{e}")),
    };
    let value: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|e| format!("本地索引格式错误：{e}"))?;
    let files = value["files"].as_array().ok_or("本地索引缺少文件清单")?;
    let bytes = files
        .iter()
        .filter_map(|f| f["bytes"].as_u64())
        .sum::<u64>() as usize;
    let symbol_count = fs::read(state.symbols_path(&workspace)?)
        .ok()
        .and_then(|raw| serde_json::from_slice::<Vec<IndexedSymbol>>(&raw).ok())
        .map_or(0, |symbols| symbols.len());
    Ok(Some(IndexSummary {
        files: files.len(),
        bytes,
        indexed_at: value["indexedAt"].as_str().unwrap_or("").to_string(),
        symbol_count,
        updated_files: 0,
    }))
}

#[tauri::command]
pub fn local_symbol_search(
    workspace: String,
    query: String,
    state: State<'_, LocalContextGateway>,
) -> Result<Vec<SymbolHit>, String> {
    let query = query.trim().to_lowercase();
    if query.is_empty() || query.len() > MAX_QUERY_BYTES {
        return Err("符号搜索词不能为空且不能超过 256 字节。".into());
    }
    let path = state.symbols_path(&workspace)?;
    let raw =
        fs::read(path).map_err(|_| "当前工作区尚无符号索引，请先刷新仓库索引。".to_string())?;
    if raw.len() > 8 * 1024 * 1024 {
        return Err("符号索引超过 8 MiB 上限，请重新建立索引。".into());
    }
    let symbols: Vec<IndexedSymbol> =
        serde_json::from_slice(&raw).map_err(|e| format!("符号索引无法读取：{e}"))?;
    Ok(symbols
        .into_iter()
        .filter(|symbol| symbol.name.to_lowercase().contains(&query))
        .take(50)
        .map(|symbol| SymbolHit {
            name: symbol.name,
            kind: symbol.kind,
            path: symbol.path,
            line: symbol.line,
        })
        .collect())
}

#[tauri::command]
pub fn local_index_delete(
    workspace: String,
    state: State<'_, LocalContextGateway>,
) -> Result<(), String> {
    let path = state.index_path(&workspace)?;
    for file in [path, state.symbols_path(&workspace)?] {
        match fs::remove_file(file) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("删除索引失败：{e}")),
        }
    }
    Ok(())
}

#[tauri::command]
pub fn local_memory_get(
    workspace: String,
    state: State<'_, LocalContextGateway>,
) -> Result<WorkspaceMemory, String> {
    let path = state.memory_path(&workspace)?;
    if fs::metadata(&path)
        .map(|meta| meta.len() > MAX_MEMORY_BYTES as u64)
        .unwrap_or(false)
    {
        return Err("项目记忆超出 128 KB 上限".into());
    }
    match fs::read_to_string(path) {
        Ok(content) if content.len() <= MAX_MEMORY_BYTES => Ok(WorkspaceMemory {
            content,
            exists: true,
        }),
        Ok(_) => Err("项目记忆超出 128 KB 上限".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(WorkspaceMemory {
            content: String::new(),
            exists: false,
        }),
        Err(e) => Err(format!("读取项目记忆失败：{e}")),
    }
}

#[tauri::command]
pub fn local_memory_save(
    workspace: String,
    content: String,
    state: State<'_, LocalContextGateway>,
) -> Result<(), String> {
    if content.len() > MAX_MEMORY_BYTES {
        return Err("项目记忆最多 128 KB".into());
    }
    let path = state.memory_path(&workspace)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建记忆目录：{e}"))?;
    }
    fs::write(path, content.as_bytes()).map_err(|e| format!("保存项目记忆失败：{e}"))
}

#[tauri::command]
pub fn local_memory_delete(
    workspace: String,
    state: State<'_, LocalContextGateway>,
) -> Result<(), String> {
    let path = state.memory_path(&workspace)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("删除项目记忆失败：{e}")),
    }
}

#[tauri::command]
pub fn local_index_get_excludes(
    workspace: String,
    state: State<'_, LocalContextGateway>,
) -> Result<IndexExcludes, String> {
    let path = state.excludes_path(&workspace)?;
    let bytes = match fs::read(path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(IndexExcludes { paths: Vec::new() })
        }
        Err(error) => return Err(format!("读取排除规则失败：{error}")),
    };
    if bytes.len() > MAX_EXCLUDES * MAX_EXCLUDE_BYTES {
        return Err("排除规则文件超过读取上限。".into());
    }
    let parsed: IndexExcludes =
        serde_json::from_slice(&bytes).map_err(|e| format!("排除规则格式无效：{e}"))?;
    Ok(IndexExcludes {
        paths: normalize_excludes(parsed.paths)?,
    })
}

#[tauri::command]
pub fn local_index_save_excludes(
    workspace: String,
    paths: Vec<String>,
    state: State<'_, LocalContextGateway>,
) -> Result<IndexExcludes, String> {
    let paths = normalize_excludes(paths)?;
    let path = state.excludes_path(&workspace)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建排除规则目录：{e}"))?;
    }
    let value = IndexExcludes { paths };
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("保存排除规则失败：{e}"))?;
    Ok(value)
}

#[tauri::command]
pub fn local_memory_export(content: String, destination: String) -> Result<(), String> {
    if content.len() > MAX_MEMORY_BYTES {
        return Err("项目记忆超出 128 KB 上限".into());
    }
    let target = PathBuf::from(destination);
    if target.file_name().is_none() {
        return Err("导出目标必须是文件路径。".into());
    }
    fs::write(target, content.as_bytes()).map_err(|e| format!("导出项目记忆失败：{e}"))
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let second_of_day = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    }
    .div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524
        - day_of_era / 146_096)
        .div_euclid(365);
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2).div_euclid(153);
    let day = day_of_year - (153 * month_part + 2).div_euclid(5) + 1;
    let month = month_part + if month_part < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    let hour = second_of_day / 3_600;
    let minute = (second_of_day % 3_600) / 60;
    let second = second_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}
