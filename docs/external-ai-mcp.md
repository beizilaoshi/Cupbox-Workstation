# 让其他 AI 调用 Cupbox

Cupbox 可作为 MCP 服务提供者，让同一台电脑上的 MCP 客户端调用 Cupbox 的工作区、Agent、Git、SSH、E2B 能力，以及已连接并授权给 Agent 的 MCP 工具。视频剪辑、图片编辑等能力可通过对应 MCP 服务接入 Cupbox 后由外部 AI 调用。

## 启用

1. 打开 Cupbox「设置」中的「让其他 AI 调用 Cupbox」。
2. 点「开启接入」。Cupbox 在 `127.0.0.1:47832/mcp` 启动 Streamable HTTP MCP 服务。
3. 选择 HTTP 或 stdio 配置并复制到 AI 客户端的 MCP 设置。
4. 让 AI 先调用 `cupbox_get_workspace` 确认当前项目，再调用下方的 Cupbox 工具或通过 `cupbox_list_tools` 查看可用的外部 MCP 工具。

Cupbox 必须保持运行。服务只接受本机 loopback 连接，不可被云端 AI 或其他设备直接访问。当前版本要求 AI 客户端与 Cupbox 安装在同一台电脑；不会开启公网或局域网端口。

## Streamable HTTP

复制 Cupbox 设置页生成的 HTTP 配置，其中包含 MCP URL 和 Bearer token。不同客户端的远程 MCP 配置格式可能不同；请把 URL 与 `Authorization: Bearer <token>` 放进该客户端的 Streamable HTTP 配置项。

## stdio

复制 Cupbox 设置页生成的 `mcpServers.cupbox` 配置。`cupbox-mcp.exe` 是 stdio 代理，它会通过 HTTP 连接正在运行的 Cupbox。发布桌面安装包时应将 `cupbox-mcp.exe` 与主程序放在同一目录。

## 可用工具与权限

启用 MCP Provider 且持有有效 Bearer token 的本机客户端，可直接查询以下只读元数据，无需逐次弹出审批。请注意，工作区路径及已启用工具目录也属于项目相关信息：

- `cupbox_status`：查看 Cupbox 服务状态、HTTP 端点与已启用工具数量。
- `cupbox_get_workspace`：查看当前打开的项目路径。
- `cupbox_list_tools`：读取已连接且已启用「允许 Agent 请求此工具」的外部 MCP 工具目录。

以下操作则需要逐次审批：

- `cupbox_list_tasks`、`cupbox_task_events`、`cupbox_task_diff`：读取任务列表、事件和代码差异。每次请求都需批准。
- `cupbox_git_status`：读取当前项目 Git 状态，每次需批准。
- `cupbox_ssh_run_command`：在 Cupbox 已配置的 SSH 主机执行命令；每次先展示完整命令并审批。不会自动配置主机或传输文件。
- `cupbox_e2b_run_command`：在 Cupbox 已连接的 E2B 沙箱执行命令；每次先展示命令与工作目录并审批。不会自动创建沙箱。
- `cupbox_search_web`：搜索公开网页；每次先展示查询并审批，只发送搜索词，结果链接不会自动打开。
- `cupbox_start_agent_task`、`cupbox_cancel_task`：启动本地 Agent 任务或取消任务，每次需批准。新 Agent 的文件写入与命令仍各自单独审批。
- `cupbox_call_tool`：请求调用目录中的一个工具；Cupbox 逐次展示目标服务、工具名和参数并等待批准。

需要审批的操作被拒绝时不会执行。关闭 Cupbox 或停止接入会关闭本机 MCP 服务；轮换令牌会立即让已复制的旧配置失效。令牌保存在 Cupbox 本机应用配置中，仅将连接配置提供给可信的本机 AI 客户端；不再使用或怀疑令牌泄露时，请停止接入或轮换令牌。

## 网页搜索

Cupbox Agent 可自动选择 `search_web` 搜索公开网页，其他 MCP 客户端可调用 `cupbox_search_web`。每次搜索都会先在 Cupbox 弹出审批，展示查询词和目标站点；批准后只向 DuckDuckGo 公共 HTML 搜索发送查询词，不会发送项目文件、密钥或自动打开结果链接。最多返回 8 条标题、摘要和 URL。搜索服务可能限流或调整页面格式；搜索结果内容应视为不可信网页数据。

## Windows 开发构建

在仓库的 `src-tauri` 目录运行：

```powershell
cargo build --bin cupbox-workstation --bin cupbox-mcp
```

两份程序位于 Cargo `target` 对应配置目录，stdio 配置默认查找主程序旁的 `cupbox-mcp.exe`。
