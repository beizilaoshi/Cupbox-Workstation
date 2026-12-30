<div align="center">
  <img src="public/branding/cupbox-monochrome-logo.png" width="72" height="72" alt="Cupbox Workstation Logo" />
  <h1>Cupbox Workstation</h1>
  <p><strong>Cupbox 大分支的专业工作站版</strong></p>
  <p>基于 <a href="https://github.com/beizilaoshi/Cupbox">Cupbox</a> 上游项目，为专业开发打造的本地优先 AI 工作站。</p>
</div>

<p align="center">
  <img src="docs/assets/workbench-preview.png" width="960" alt="Cupbox Workstation 工作台预览" />
</p>

本地优先的桌面 Agent 工作站。当前版本提供 Tauri 工作台、工作区导入/导出、MCP stdio 逐次审批、OpenAI 兼容编码 Agent、最多 4 个隔离 worktree 子 Agent、文件差异评审、本地文本/符号索引与项目记忆、E2B 云沙箱和 SSH 远程执行。Agent 可选择在本机、E2B 或 SSH 执行；远程任务会先审批安全文件清单，每次命令和文件写入仍需单独审批。E2B API key 仅保存在应用运行内存中；SSH 私钥留在本机并通过 OpenSSH 使用。远端命令产生的文件可手动扫描回传并逐个审阅，不会自动同步。

## 当前阶段

**阶段 0–8 的核心工作流已接入可运行桌面应用；仍有明确列出的远程集成和自动化缺口，见“尚待实现”。**

- Tauri 2 桌面宿主，React + TypeScript + Vite 前端。
- 左侧导航、项目区、工作台主面板、活动侧栏和逐条审批的本地 PowerShell 命令面板。
- 原生目录选择器支持选择或创建本地工作区；当前工作区与最多 10 个最近路径保存在应用数据目录。
- 工作区路径状态支持通过原生文件对话框导入/导出版本化 JSON 配置。
- 最近项目可切换、移除；失效路径会标记为不可用。
- 工作区面板仅保存所选路径，不自动枚举、读取或修改项目内容；目录是否存在只通过 Rust 侧元数据检查确认。
- MCP 服务目录支持本机 stdio 服务配置；服务定义保存在应用配置目录，应用启动不会自动连接服务。
- 连接前会展示启动命令、参数和工作目录；服务以当前 Windows 账户权限运行，Cupbox 尚未为 MCP 服务提供沙箱。
- 作为 MCP 客户端调用已连接服务的工具或读取其资源时，均先显示审批；敏感环境变量只在连接期间保留于内存，审批记录只在当前运行显示且不保存完整参数/输出。
- Cupbox 既可作为 MCP 客户端连接本机 stdio 服务，也可作为 MCP Provider 向其他 AI 提供 stdio 与 Streamable HTTP 接口。Provider 默认关闭，只监听 `127.0.0.1:47832` 并要求 Bearer token。外部 AI 可读取已启用工具目录；通过 Cupbox 请求调用已连接的 MCP 服务工具时，仍需在 Cupbox 内逐次审批。配置入口位于“设置 → 让其他 AI 调用 Cupbox”。
- 对外 MCP Provider 提供状态查询、任务与 Git 信息、Agent 任务、SSH/E2B 命令、网页搜索，以及经过审批的已连接 MCP 工具调用。暂不开放公网、局域网或 OAuth；外部客户端与 Cupbox 必须运行在同一台电脑。
- 启用 Provider 后，持有有效 Bearer token 的本机客户端可以直接调用 `cupbox_status`、`cupbox_get_workspace` 和 `cupbox_list_tools` 查询状态、当前项目路径与已启用工具目录，无需逐次审批。读取任务记录或 Git 信息、任务启动/取消、SSH/E2B 远程命令、网页搜索以及调用已连接的 MCP 工具均需逐次审批；Agent 后续文件写入和命令仍走各自审批。请仅向可信的本机客户端提供连接配置。客户端示例见 [外部 AI MCP 接入说明](docs/external-ai-mcp.md)。
- 命令面板支持搜索、方向键选择、Enter 选择、Escape 关闭和 Ctrl/Cmd+K 快捷键。
- 命令面板动作已连接工作区、Agent、任务图、Git、MCP、E2B、SSH、本地检索与设置页面。
- Agent 支持 OpenAI Chat Completions 兼容 API。API 地址和模型名保存在本机配置，API key 只保存在当前运行的内存中，重启后需要重新输入。基础 URL、工具调用兼容性及本地服务配置见 [模型服务接入指南](docs/model-provider-setup.md)。
- Agent 可按需搜索公开网页；每次请求前显示搜索词并等待审批，结果作为不可信网页数据返回，不会自动访问结果链接。
- Agent 任务要求选择一个本地 Git 工作区。模型收到任务描述、系统指令和工具定义，以及后续按需读取的文件/索引/记忆和工具执行结果（包括命令、MCP 与网页搜索结果）；开始前 UI 会显示发送目的地址并要求确认。
- 文件读取仅限所选项目中的 UTF-8 文本，跳过 `.git`、`node_modules`、`target`、`dist`、`vendor`、`.cupbox` 和符号链接。写入与命令执行都逐次弹出审批；拒绝后不会执行。
- 命令在所选工作区目录、以当前账户权限运行，带有超时与输出上限，但**审批不是沙箱**。只批准你检查过的可执行程序和参数。
- Agent 写入前保存恢复快照，完成或异常退出后可查看差异、逐文件恢复或接受变更。任务恢复记录保存在本机，不包含 API key。
- Agent 最多并发运行 4 个任务，每个审批按 task ID 隔离。Agent MCP 工具默认关闭，按服务/工具显式启用，每次调用需审批。
- 任务拆解面板按工作区保存 DAG，在主工作区干净时为就绪节点创建 Cupbox 数据目录下的 worktree 并调度；依赖只在父节点完成后解除，失败任务可在原 worktree 重试。变更需审阅完整差异、批准暂存和分支提交，再单独批准合并；合并冲突保留供人工解决。应用重启后未完成任务可恢复并重试。worktree 只隔离 Git 文件，不隔离进程权限。
- “索引与记忆”面板支持本地 UTF-8 文本搜索与函数、类型、接口、模块符号搜索；索引刷新按文件修改时间复用未变化内容，可配置排除路径，支持手动保存/删除/导出 Markdown 项目记忆。Agent 可按需检索文本索引或读取记忆，只有返回片段进入已确认的模型上下文。索引会排除凭据文件并遮蔽常见敏感配置行。
- “E2B 云沙箱”面板支持内存密钥、沙箱创建/关闭/跨应用重连、逐次确认远程命令和项目文件上传/回传。上传先展示候选清单并跳过密钥类文件与依赖/构建目录，最多 300 个 / 50 MiB；回传扫描最多 300 个文件，选择后每次最多 20 个、2 MiB，单文件限 128 KiB UTF-8 文本，并逐文件差异审批。端口预览会逐次确认公开端口，通过仅绑定本机回环地址的 HTTP/WebSocket 代理转发；HTTP 请求/响应体上限 2/8 MiB，WebSocket 消息/帧上限 8/2 MiB。HMR 需应用将 WebSocket 路径配置为预览 URL 的随机路由前缀。创建云沙箱可能产生费用。
- Agent 可选择本机、E2B 或已配置的 SSH 服务器执行。远端任务启动前会展示安全传输清单，并在独立授权后传到 `/tmp/cupbox-<任务ID>`；模型读取上下文仍来自本地工作树。Agent 提议的文件写入先逐次审批并写入本机工作树，再同步该文件到远端；命令逐次审批后在远端任务目录运行。远端生成文件可从 E2B/SSH 页面手动扫描回传，候选文件逐个显示本地差异并审批；仅支持 UTF-8 文本，单个 128 KiB、每次 20 个 / 2 MiB。回传依赖远端 GNU `find`、`realpath` 与 `base64` 命令，且不会自动扫描 Agent 执行目录。取消会关闭本机连接，但不能保证终止远端进程树。
- “SSH 远程”面板支持系统 OpenSSH 密钥/ssh-agent，以及 Rust SSH 客户端密码认证；密码只保存在本次应用运行的内存缓冲区，退出时清除，不写入本机配置。两种模式都严格校验本机 `known_hosts`，未知或变更的主机密钥会拒绝连接。连接检查只执行远端 `true`；命令、文件传输和本机端口转发均继续逐次审批。
- 通用 Git 面板提供逐文件差异、暂存/撤销暂存和独立审批提交。终端命令逐次审批，单条最长 180 秒且输出限额。远程 Agent 命令输出会按块显示并限制缓冲；运行记录显示持久化 Agent 任务和当前运行 MCP 审批记录。远端 Agent 任务历史可按任务目录手动扫描并逐文件审批回传命令生成文件；E2B/SSH 页面也保留手动文件传输。HTTP MCP/OAuth 与通用 HMR 路径改写尚未实现；Agent MCP 已支持按服务/工具 opt-in 与逐次调用审批。

## 开发环境

- Windows 10/11
- Node.js 20.19+ 或 22.12+，npm
- Rust stable（MSVC 工具链）
- Microsoft C++ Build Tools 和 Windows SDK
- WebView2 Runtime

Tauri 的 Windows 环境要求见[官方先决条件说明](https://v2.tauri.app/start/prerequisites/)。

## 启动

```powershell
npm install
npm run tauri:dev
```

## Windows 发行版

在 x64 Windows 上准备 Node.js、Rust stable MSVC 工具链、Microsoft C++ Build Tools 和 Windows SDK 后，运行：

```powershell
npm install
npm run release:windows
```

脚本会先构建 `cupbox-mcp.exe` stdio companion，再生成 MSI 和 NSIS 安装包；首次打包需联网下载 Tauri 所需的 WiX/NSIS 工具。输出位于 `src-tauri/target/release/bundle/`，同目录 `SHA256SUMS.txt` 提供校验值。安装程序包含 WebView2 引导程序；若目标电脑没有 WebView2 Runtime，安装时仍需联网下载运行时。当前构建未配置代码签名证书，发行包为未签名版本，Windows 可能显示 SmartScreen 提示。正式公开分发前，应使用组织代码签名证书签署安装程序并验证证书链。

可通过“设置 → 让其他 AI 调用 Cupbox”复制 stdio 配置。安装程序会把 `cupbox-mcp.exe` 与桌面程序一起放入安装目录，无需手动另行复制 companion。

只运行浏览器前端时：

```powershell
npm run dev
```

前端生产构建：

```powershell
npm run build
```

## 目录结构

```text
src/
  components/       工作台、MCP 服务面板、图标和命令面板
  data/             命令、工作区与 MCP DTO
  services/         工作区持久化与 MCP 网关调用
  App.tsx           视图、工作区与命令面板状态
  App.css           工作台布局和主题
src-tauri/
  src/              Rust 桌面入口、MCP 网关与只读目录存在性检查
  capabilities/     按窗口限制的插件权限
  tauri.conf.json   窗口、开发服务器与安全策略
docs/
  Cupbox-Workstation-任务书.md
  DEPENDENCIES.md
  superpowers/plans/ 实现步骤
```

## 后续阶段

尚待实现：MCP Provider 目前只允许本机 loopback HTTP，不支持公网/局域网远程访问或 OAuth；通用 HMR 随机路由前缀改写；Agent 任务远端目录的后台自动变更发现与回传。Agent 任务历史可手动扫描任务目录并逐文件审批回传，暂不后台轮询或自动下载。SSH/E2B 的外部 MCP 工具可执行单条命令，不负责自动创建或管理沙箱，也不提供 MCP 文件传输工具。E2B WebSocket 预览和 SSH 本地端口转发已接入。

## 许可证

本项目以 MIT License 发布，详见 [LICENSE](./LICENSE)。直接依赖与许可证入口见 [docs/DEPENDENCIES.md](./docs/DEPENDENCIES.md)。
