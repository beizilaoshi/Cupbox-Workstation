# Cupbox 阶段 4：任务 DAG 与隔离工作树实施计划

## 阶段 A：图模型

- [x] 新建版本化 TaskGraph DTO 与本地 Tauri store 持久化。
- [x] 校验依赖节点存在、无自依赖、无环；支持本地手动状态记录。
- [x] 增加前端服务 DTO 和图编辑页面，可新增/编辑/删除节点及边。
- [x] 将导航活动面板连接到真实图状态。

## 阶段 B：worktree 执行

- [x] 通过显式 `git worktree add` 在 Cupbox 数据目录创建专用工作树和分支，并登记生命周期。
- [x] Agent gateway 支持最多 4 个并行 per-task runtime，每个任务单独取消、事件和审批。
- [x] 按拓扑依赖调度可运行节点；失败任务可在保留的 worktree 中重试。
- [x] 取消时停止子任务进程；应用退出后保留工作树并将任务标为可恢复的中断状态。
- [x] 展示每个 worktree 的完整分支差异；暂存、提交、合并和清理均需显式确认，冲突保留供人工解决。

## 阶段 C：核对

- [x] `cargo check --manifest-path src-tauri/Cargo.toml`。
- [x] `npm run build`。
- [ ] 核查依赖安全、取消清理、图恢复、worktree 生命周期与无自动推送行为。

## 安全约束

- worktree 任务仍使用当前用户权限；所有命令和文件写入逐次审批。
- 不删除用户工作树或分支；只允许删除 Cupbox 明确创建且已记录的专属 worktree，并在 UI 提示中说明。
- 合并或清理均不自动发生；用户可以保留工作树并在外部 Git 工具中继续处理。
