# Cupbox 外部 AI MCP 调用设计

**状态：按用户选择实现 stdio + 本机 Streamable HTTP**

## 目标

让 Claude、Cursor、Cline 等外部 MCP 客户端可直接调用正在运行的 Cupbox 桌面功能。用户仍在 Cupbox 里配置一次连接并保留对敏感操作的控制，不需要在外部 AI 中重复接入 Cupbox 管理的 SSH、云沙箱或 MCP 服务凭据。

## 约束与边界

- stdio 适配本机桌面 AI 客户端；Streamable HTTP 提供可配置 URL 的本机入口。
- HTTP 仅绑定 `127.0.0.1`，使用独立随机 Bearer token；首版不监听局域网或公网。
- 外部调用不会绕过现有工作区、MCP 服务启用项、Agent 文件/命令审批、SSH/E2B 独立确认或 Git 合并审阅。
- 只暴露明确设计的 Cupbox 工具，绝不把 Tauri 任意命令、任意 IPC 或全部外部 MCP 工具直接转发。
- 外部客户端连接需要 Cupbox 正在运行；关闭 Cupbox 时 MCP 服务停止。
- 连接配置可以复制；token 可在 Cupbox 中轮换或禁用。

## 目标工具

- 读取 Cupbox 状态和当前工作区信息。
- 列出 Agent 任务、读取任务事件和差异。
- 在用户授权后启动本地编码任务；远程执行需要在 Cupbox 内另行启用并确认。
- 取消 Agent 任务。
- 访问已连接且已启用 Agent 访问的外部 MCP 工具，并在每次操作前通过 Cupbox 弹窗逐次审批。
- 逐步加入 Git、SSH、E2B 和媒体编辑工具；写入、命令、文件传输和合并仍遵循其已有审批。

## 方案比较与选择

1. 仅 stdio：兼容常见桌面客户端最好，但不能给支持 URL 的应用提供简便接入，且无法供其他本机服务共享端点。
2. 仅 Streamable HTTP：入口和多客户端共享更简单，但会遗漏只接受本机子进程 stdio 的 AI 客户端。
3. stdio + 本机 Streamable HTTP（选定）：以一个共享工具目录和权限层提供两种 MCP transport；实现面更广，连接配置需说明两种客户端路径。

## 交互与安全

- Cupbox 的“外部 AI 接入”设置卡负责启停、状态、地址、token 轮换和复制客户端配置。
- 服务默认关闭。用户开启时显示访问边界与当前工具权限。
- stdio 子进程仅作为到 Cupbox MCP host 的本机代理；不得把 token 放在命令行参数中。
- 对会产生副作用的工具，MCP 请求等待 Cupbox 的逐次审批；拒绝、超时或 Cupbox 退出均返回失败。
- 请求来源、工具名、结果状态和审批决策写入本地运行记录；不记录 Bearer token 或敏感字段。

## 验收

- 至少一个 stdio 客户端和一个 Streamable HTTP 客户端能够完成 MCP initialize、tools/list 和安全工具调用。
- 未授权 HTTP 请求被拒绝，非 loopback 监听不可配置。
- 外部 AI 能读取任务和调用经授权的 MCP 工具；未批准操作不会执行。
- Cupbox 停止时 HTTP 监听与待处理请求被干净关闭。
- 设置页可复制可用的客户端配置，无需手写 JSON。
