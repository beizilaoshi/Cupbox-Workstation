# DeepSeek Harness 与相关 Agent 项目适配记录

调研日期：2026-11-29

## 适配原则

DeepSeek Harness 当前仓库使用 MIT 许可，但产品主体以 TypeScript、Cordis 插件树和 Node/Electron 为运行基础；Cupbox 使用 Tauri、Rust 和 React。整仓并入会引入第二套桌面壳、运行时和插件生命周期，无法作为 Cupbox 的直接依赖。本次不复制源文件，采用其可验证的架构做法，保持 Cupbox 的原生网关和逐项审批。

## 已落地

- Agent 事件改为追加式 JSONL，保存在本机对应任务目录。应用重启后可从最近的运行中、待审阅、中断或失败任务恢复最多 500 条事件。
- 每条持久化事件最多 64 KiB、文本最多 16,000 字符；每个任务日志上限 4 MiB，超限时保留最近一半日志。事件仍实时发给当前窗口。
- 事件日志随 Agent 任务恢复目录保留；用户接受任务并清理任务记录后，一并删除。

## 与 DeepSeek Harness 的功能对照

| DeepSeek Harness 能力 | Cupbox 现状 / 适配 | 处理方式 |
| --- | --- | --- |
| 追加式会话事件、运行后恢复 | 原先只实时发送 Agent 事件 | 已新增本机 JSONL 事件日志和重启恢复 |
| 插件式工具注册与拦截流水线 | 已有 Tauri Agent 工具、MCP 工具目录和逐项审批 | 保持强类型 Rust 命令与现有审批边界；后续如引入扩展，先做权限隔离和签名/来源展示 |
| Profile / Bundle 配置层叠 | Cupbox 配置分散在模型、MCP、SSH、E2B、工作区本地设置 | 暂不引入另一套 YAML 配置合成；现有设置需先统一版本化和迁移策略 |
| SDK、Headless、ACP 多启动模式 | 当前是本地 Tauri 工作站，Agent 直接由 Rust 管理 | 先不复制 Node CLI/桌面 Host；ACP 可作为后续外部 Agent 适配协议评估 |
| 沙箱和审批策略插件 | Cupbox 已有本机命令逐次审批、远程执行确认、worktree 隔离 | 保留各执行后端的原生审批；Git worktree 仅是隔离目录，不当作进程安全沙箱 |

## 更适合继续借鉴的项目

| 项目 | 许可证 / 技术栈 | Cupbox 可借鉴内容 | 适配判断 |
| --- | --- | --- | --- |
| [Goose](https://github.com/aaif-goose/goose) | Apache-2.0；Rust + MCP，另有桌面端 | Rust Agent 核心、MCP 原生工具/扩展、recipes、远程/桌面边界 | 最适合下一步做定点代码审阅；整体依赖规模大，不建议整个 workspace 并入 |
| [OpenAI Codex CLI](https://github.com/openai/codex) | Apache-2.0；Rust | 沙箱/审批设计、执行状态协议、编码 Agent 的边界处理 | 适合作为外部 Agent 接入；优先研究 ACP 或 JSON-RPC 适配，不复制整套 CLI |
| [OpenCode](https://github.com/anomalyco/opencode) | MIT；TypeScript/Bun | 权限决策顺序、动态工具快照、插件工具注册、会话事件模型 | 适合借鉴权限与工具流水线；运行时不同，直接复用核心层成本高 |
| [Pi](https://github.com/earendil-works/pi) | MIT；TypeScript/Node | 小型 Agent 循环、可扩展工具和事件钩子、会话追加记录 | 适合评估独立 Agent Adapter；不直接嵌入 Tauri/Rust 核心 |
| [OpenHands SDK](https://github.com/OpenHands/software-agent-sdk) | MIT；Python | 长任务运行时、执行环境抽象、事件/状态回传 | 适合远程服务或外部执行后端；本机打包会额外引入 Python 服务 |

## 许可证与来源

DeepSeek Harness 仓库标注 MIT；Goose 与 OpenAI Codex CLI 标注 Apache-2.0；OpenCode、Pi 和 OpenHands SDK 标注 MIT。当前只实现了兼容的行为设计，没有复制上述仓库的源代码，因此没有把这些项目的代码或依赖带入 Cupbox。若后续复制文件或函数，必须保留对应版权、许可证及 Apache-2.0 修改声明，并重新检查第三方依赖许可证。
