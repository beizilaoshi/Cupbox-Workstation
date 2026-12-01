# Cupbox Workstation 功能自查

日期：2026-12-01（发行包复核）

## 自查范围

按工作台入口、命令面板、前端服务、Tauri 命令注册及本机状态保存检查。自查重点是控件是否连接真实操作，以及展示状态是否来自真实数据。

## 已确认的实际功能

- 本地目录选择、最近项目状态保存，以及配置导入/导出。
- 本机 MCP stdio 服务配置、启动/断开、能力发现、逐次工具与资源审批。
- OpenAI 兼容 Agent 的本地任务、文件差异审阅、逐次写入/命令审批和恢复。
- DAG 依赖调度、最多 4 个 worktree 子 Agent、变更审阅、提交/合并审批和失败重试。
- 本地文本/符号索引、排除规则和手动项目记忆。
- E2B 创建/重连、远端命令、文件传输和 HTTP/WebSocket 预览；SSH 命令、传输和端口转发。
- Git 差异、暂存、撤销暂存和提交审批；独立的本机命令审批入口。
- 快捷命令的 13 个条目均映射到真实页面或工作区配置操作；33 个前端 Tauri 调用均在 Rust 命令处理器注册。

## 本轮直接修正

- 右侧“当前任务”原先是固定文案，现显示真实 DAG 任务总数、运行中、待审阅、可开始和失败数量，并可点击打开任务拆解。
- 切换工作区时清空旧任务摘要，避免加载新任务图期间展示上一项目的数据。
- 侧栏原先固定显示“当前阶段”和 10% 装饰进度条，现改为显示当前工作区模块名称，移除误导性的进度展示。
- Windows 发布配置已开启 MSI / NSIS，并确认两种安装清单均包含 `cupbox-mcp.exe`。
- MCP Provider 文档区分本机 loopback HTTP 与尚未支持的公网/局域网接入。
- Release 包包含 MIT license 元数据与项目 LICENSE 文件。

## 尚未实现或存在边界的功能

- MCP Provider 可用 stdio 和本机 loopback Streamable HTTP/Bearer token；公网/局域网访问和 OAuth 未实现。MCP 进程按当前 Windows 账户权限运行，不是沙箱。
- worktree 只隔离 Git 文件，不隔离子 Agent 的进程权限；本地命令和 Agent 执行也按当前账户权限运行。逐次审批不构成操作系统级沙箱。
- E2B/SSH 远端 Agent 目录不会自动监控并回传新文件；需手动扫描、选择并逐个审批。远端 HMR 需要应用配合随机代理路径，通用路径改写未实现。
- E2B 云资源可能产生费用，目前没有自动费用预算/告警。
- 目前没有自动化端到端桌面交互验证；需要模型/MCP/E2B/SSH 凭据的真实外部链路需由用户配置后运行确认。
- 当前提供的 `E:\Cupbox-Workstation` 目录没有 `.git` 元数据，因此无法用 Git 工作区差异确认本轮文件变更；这不影响对已选项目使用工作站的 Git 功能。
- SSH 密码认证已新增：口令仅在应用运行期内存保存；密码模式复用 known_hosts 拒绝未知/变更主机密钥，并覆盖连接检查、命令、传输、Agent 与预览。
- 已用用户提供的测试服务器完成 SSH 面板连接检查，显示连接成功且主机密钥通过 known_hosts 校验；检查只运行远端 `true`，未读写项目文件。服务端仍可能记录登录/认证日志。

## 验证结果

- `npm run build`：通过（TypeScript 检查及 Vite 生产构建）。
- `npm run lint`：通过，0 errors；有 9 条 React 风格警告。
- `cargo check --manifest-path src-tauri/Cargo.toml --bins`：通过。
- `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`：通过。
- `npm run release:windows`：通过；生成 MSI（15.48 MiB）和 NSIS（11.04 MiB），自动生成 SHA-256 清单。两种安装器清单均含 MCP companion。
- 安装器未签名，且本轮未执行安装/启动验收；尚未完成自动化端到端桌面验证。
- 未运行测试套件。
