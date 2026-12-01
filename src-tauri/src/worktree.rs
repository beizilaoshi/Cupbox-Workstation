use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Mutex,
};
use tauri::State;

const MAX_DIFF_BYTES: usize = 1_000_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeRecord {
    pub id: String,
    pub workspace: String,
    pub path: String,
    pub branch: String,
    pub base_commit: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Registry {
    records: BTreeMap<String, WorktreeRecord>,
}

pub struct WorktreeGateway {
    root: PathBuf,
    registry_path: PathBuf,
    registry: Mutex<Registry>,
}

impl WorktreeGateway {
    pub fn new(root: PathBuf) -> Self {
        let registry_path = root.join("worktrees.json");
        let registry = fs::read(&registry_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            root,
            registry_path,
            registry: Mutex::new(registry),
        }
    }
    fn persist(&self, registry: &Registry) -> Result<(), String> {
        if let Some(parent) = self.registry_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("无法创建工作树登记目录：{e}"))?;
        }
        let bytes = serde_json::to_vec_pretty(registry).map_err(|e| e.to_string())?;
        fs::write(&self.registry_path, bytes).map_err(|e| format!("保存工作树登记失败：{e}"))
    }
    fn get(&self, id: &str) -> Result<WorktreeRecord, String> {
        validate_id(id)?;
        let record = self
            .registry
            .lock()
            .map_err(|_| "工作树状态暂不可用".to_string())?
            .records
            .get(id)
            .cloned()
            .ok_or_else(|| "找不到由 Cupbox 登记的工作树。".to_string())?;
        let repo = Path::new(&record.workspace)
            .canonicalize()
            .map_err(|_| "工作树所属仓库不可用。".to_string())?;
        let key = format!("{:016x}", stable_hash(&record.workspace.to_lowercase()));
        let expected_path = self.root.join("worktrees").join(key).join(id);
        if Path::new(&record.path) != expected_path
            || record.branch
                != format!(
                    "cupbox/{}",
                    id.chars()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .take(32)
                        .collect::<String>()
                )
            || record.base_commit.is_empty()
            || !record.base_commit.chars().all(|c| c.is_ascii_hexdigit())
            || !(40..=64).contains(&record.base_commit.len())
        {
            return Err("工作树登记信息与 Cupbox 管理路径不一致。".into());
        }
        let actual_repo = canonical_repo(&record.workspace)?;
        if actual_repo != repo {
            return Err("工作树仓库路径校验失败。".into());
        }
        Ok(record)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeReview {
    pub record: WorktreeRecord,
    pub status: String,
    pub diff: String,
    pub diff_truncated: bool,
    pub has_staged: bool,
    pub has_unstaged: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeMergeResult {
    pub merged: bool,
    pub conflicted: bool,
    pub message: String,
    pub status: String,
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err("工作树任务 ID 格式无效。".into());
    }
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<Output, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("无法启动 Git：{e}"))?;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .take(1600)
            .collect::<String>();
        return Err(if details.is_empty() {
            format!("Git 命令失败：{}", output.status)
        } else {
            details
        });
    }
    Ok(output)
}

fn canonical_repo(workspace: &str) -> Result<PathBuf, String> {
    let root = Path::new(workspace)
        .canonicalize()
        .map_err(|e| format!("工作区路径不可用：{e}"))?;
    if !root.is_dir() {
        return Err("工作区必须是目录。".into());
    }
    let output = git(&root, &["rev-parse", "--show-toplevel"])?;
    let repo = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    repo.canonicalize()
        .map_err(|e| format!("无法解析 Git 仓库根目录：{e}"))
}

fn stable_hash(value: &str) -> u64 {
    value
        .as_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
}

#[tauri::command]
pub fn worktree_create(
    workspace: String,
    id: String,
    state: State<'_, WorktreeGateway>,
) -> Result<WorktreeRecord, String> {
    validate_id(&id)?;
    let repo = canonical_repo(&workspace)?;
    let repo_text = repo.to_string_lossy().to_string();
    let main_status = git(&repo, &["status", "--porcelain", "--untracked-files=all"])?;
    if !main_status.stdout.is_empty() {
        return Err("主工作区存在未提交或未跟踪文件。请先审阅并提交/暂存这些更改；Cupbox 的任务 worktree 从当前 HEAD 创建，不会复制未提交文件。".into());
    }
    let mut registry = state
        .registry
        .lock()
        .map_err(|_| "工作树状态暂不可用".to_string())?;
    if let Some(existing) = registry.records.get(&id) {
        if existing.workspace == repo_text && Path::new(&existing.path).is_dir() {
            return Ok(existing.clone());
        }
        return Err("该任务 ID 已登记到其他工作树。".into());
    }
    let key = format!("{:016x}", stable_hash(&repo_text.to_lowercase()));
    let directory = state.root.join("worktrees").join(key);
    fs::create_dir_all(&directory).map_err(|e| format!("无法创建工作树目录：{e}"))?;
    let short_id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(32)
        .collect();
    let branch = format!("cupbox/{short_id}");
    let base_commit = String::from_utf8_lossy(&git(&repo, &["rev-parse", "HEAD"])?.stdout)
        .trim()
        .to_string();
    let path = directory.join(&id);
    let path_text = path.to_string_lossy().to_string();
    let output = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["worktree", "add", "-b", &branch])
        .arg(&path)
        .arg("HEAD")
        .output()
        .map_err(|e| format!("无法启动 Git worktree：{e}"))?;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .take(1600)
            .collect::<String>();
        return Err(if details.is_empty() {
            format!("创建工作树失败：{}", output.status)
        } else {
            details
        });
    }
    let record = WorktreeRecord {
        id: id.clone(),
        workspace: repo_text,
        path: path_text,
        branch,
        base_commit,
    };
    registry.records.insert(id.clone(), record.clone());
    if let Err(error) = state.persist(&registry) {
        let _ = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["worktree", "remove", "--force"])
            .arg(&path)
            .output();
        registry.records.remove(&id);
        return Err(error);
    }
    Ok(record)
}

#[tauri::command]
pub fn worktree_get_review(
    id: String,
    state: State<'_, WorktreeGateway>,
) -> Result<WorktreeReview, String> {
    let record = state.get(&id)?;
    let path = Path::new(&record.path);
    if !path.is_dir() {
        return Err("工作树目录已不存在。".into());
    }
    let status = git(path, &["status", "--short", "--untracked-files=all"]).map(|output| {
        String::from_utf8_lossy(&output.stdout)
            .chars()
            .take(12000)
            .collect::<String>()
    })?;
    let has_staged = !git(path, &["diff", "--cached", "--name-only"])?
        .stdout
        .is_empty();
    let has_unstaged = !git(path, &["diff", "--name-only"])?.stdout.is_empty()
        || status.lines().any(|line| line.starts_with("??"));
    let output = git(
        path,
        &[
            "diff",
            "--no-ext-diff",
            "--binary",
            &record.base_commit,
            "--",
        ],
    )?;
    let truncated = output.stdout.len() > MAX_DIFF_BYTES;
    let diff = String::from_utf8_lossy(&output.stdout[..output.stdout.len().min(MAX_DIFF_BYTES)])
        .to_string();
    Ok(WorktreeReview {
        record,
        status,
        diff,
        diff_truncated: truncated,
        has_staged,
        has_unstaged,
    })
}

fn status_paths(status: &str) -> Vec<String> {
    status
        .lines()
        .filter_map(|line| (line.len() > 3).then(|| line[3..].trim().trim_matches('"').to_string()))
        .collect()
}

fn sensitive_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    let name = Path::new(path)
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name.starts_with(".env")
        || [
            "secret",
            "credential",
            "token",
            "private-key",
            "id_rsa",
            "id_ed25519",
            ".npmrc",
            ".pypirc",
            ".netrc",
            ".pem",
            ".p12",
            ".pfx",
            ".key",
            "authorized_keys",
            "kubeconfig",
        ]
        .iter()
        .any(|part| name.contains(part))
        || normalized
            .split('/')
            .any(|part| matches!(part, ".ssh" | ".aws" | ".azure" | ".gnupg"))
}

#[tauri::command]
pub fn worktree_stage_all(
    id: String,
    approved: bool,
    state: State<'_, WorktreeGateway>,
) -> Result<WorktreeReview, String> {
    if !approved {
        return Err("暂存操作尚未获批准。".into());
    }
    let record = state.get(&id)?;
    let root = Path::new(&record.path);
    let status = git(root, &["status", "--short", "--untracked-files=all"])
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())?;
    let sensitive: Vec<String> = status_paths(&status)
        .into_iter()
        .filter(|path| sensitive_path(path))
        .collect();
    if !sensitive.is_empty() {
        return Err(format!(
            "发现疑似凭据文件，已阻止暂存：{}",
            sensitive.join("、")
        ));
    }
    git(root, &["add", "-A"])?;
    worktree_get_review(id, state)
}

#[tauri::command]
pub fn worktree_unstage_all(
    id: String,
    approved: bool,
    state: State<'_, WorktreeGateway>,
) -> Result<WorktreeReview, String> {
    if !approved {
        return Err("取消暂存操作尚未获批准。".into());
    }
    let record = state.get(&id)?;
    git(Path::new(&record.path), &["reset", "--mixed", "HEAD"])?;
    worktree_get_review(id, state)
}

#[tauri::command]
pub fn worktree_commit(
    id: String,
    message: String,
    approved: bool,
    state: State<'_, WorktreeGateway>,
) -> Result<String, String> {
    if !approved {
        return Err("提交操作尚未获批准。".into());
    }
    if message.trim().is_empty() || message.len() > 160 {
        return Err("提交说明不能为空且最多 160 字节。".into());
    }
    let record = state.get(&id)?;
    let root = Path::new(&record.path);
    let staged = git(root, &["diff", "--cached", "--name-only"])?;
    if staged.stdout.is_empty() {
        return Err("没有已暂存的变更；请先审阅并暂存。".into());
    }
    let msg = message.trim();
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["commit", "-m", msg])
        .output()
        .map_err(|e| format!("无法启动 Git commit：{e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .take(1600)
            .collect());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .chars()
        .take(2000)
        .collect())
}

#[tauri::command]
pub fn worktree_merge(
    id: String,
    approved: bool,
    state: State<'_, WorktreeGateway>,
) -> Result<WorktreeMergeResult, String> {
    if !approved {
        return Err("合并操作尚未获批准。".into());
    }
    let record = state.get(&id)?;
    let workspace = Path::new(&record.workspace);
    let dirty = git(
        workspace,
        &["status", "--porcelain", "--untracked-files=all"],
    )?;
    if !dirty.stdout.is_empty() {
        return Err(
            "主工作区有未提交或未跟踪文件。为避免覆盖用户更改，请先清理或提交后再合并。".into(),
        );
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(["merge", "--no-ff", "--no-edit"])
        .arg(&record.branch)
        .output()
        .map_err(|e| format!("无法启动 Git merge：{e}"))?;
    let status_output = git(workspace, &["status", "--short", "--untracked-files=all"])
        .map(|result| String::from_utf8_lossy(&result.stdout).to_string())
        .unwrap_or_default();
    let text = if output.status.success() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        String::from_utf8_lossy(&output.stdout).to_string()
            + &String::from_utf8_lossy(&output.stderr)
    };
    Ok(WorktreeMergeResult {
        merged: output.status.success(),
        conflicted: !output.status.success(),
        message: text.chars().take(2000).collect(),
        status: status_output,
    })
}

#[tauri::command]
pub fn worktree_remove(
    id: String,
    approved: bool,
    state: State<'_, WorktreeGateway>,
) -> Result<(), String> {
    if !approved {
        return Err("移除工作树操作尚未获批准。".into());
    }
    let record = state.get(&id)?;
    let path = Path::new(&record.path);
    let status = git(path, &["status", "--porcelain", "--untracked-files=all"])?;
    if !status.stdout.is_empty() {
        return Err(
            "工作树仍有未提交变更；请先审阅、提交或手动保留，Cupbox 不会删除这些文件。".into(),
        );
    }
    git(
        Path::new(&record.workspace),
        &["worktree", "remove", &record.path],
    )?;
    let mut registry = state
        .registry
        .lock()
        .map_err(|_| "工作树状态暂不可用".to_string())?;
    registry.records.remove(&id);
    state.persist(&registry)
}
