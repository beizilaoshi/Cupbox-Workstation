# 直接依赖与许可证清单

版本来自当前锁定的 `package-lock.json`/`Cargo.toml`。新增依赖前应检查具体包、上游仓库、传递依赖和商标/资源许可；本表只记录直接依赖，不替代发行前的完整 SBOM 与许可证审查。

| 依赖 | 用途 | 许可证 | 上游 |
| --- | --- | --- | --- |
| Tauri 2.12.7 | 桌面宿主与 Rust API | MIT OR Apache-2.0 | [tauri-apps/tauri](https://github.com/tauri-apps/tauri) |
| Tauri CLI 2.12.6 | 本地开发与打包命令 | Apache-2.0 OR MIT | [tauri-apps/tauri](https://github.com/tauri-apps/tauri) |
| React / React DOM 19.3.1 | UI | MIT | [facebook/react](https://github.com/facebook/react) |
| Vite 8.4.0 | 前端开发服务器与构建 | MIT | [vitejs/vite](https://github.com/vitejs/vite) |
| TypeScript 7.0.2 | 类型检查 | Apache-2.0 | [microsoft/TypeScript](https://github.com/microsoft/TypeScript) |
| @vitejs/plugin-react 6.3.0 | React 与 Vite 集成 | MIT | [vitejs/vite-plugin-react](https://github.com/vitejs/vite-plugin-react) |
| Oxlint 1.95.0 | 静态检查工具 | MIT | [oxc-project/oxc](https://github.com/oxc-project/oxc) |
| @types/node 26.6.11 | Node.js 类型 | MIT | [DefinitelyTyped](https://github.com/DefinitelyTyped/DefinitelyTyped) |
| @types/react 19.3.3 / @types/react-dom 19.3.0 | React 类型 | MIT | [DefinitelyTyped](https://github.com/DefinitelyTyped/DefinitelyTyped) |
| @tauri-apps/api 2.12.5 | 前端调用 Tauri API | Apache-2.0 OR MIT | [tauri-apps/tauri](https://github.com/tauri-apps/tauri) |
| @tauri-apps/plugin-dialog 2.8.4 | 原生目录选择器 | Apache-2.0 OR MIT | [tauri-apps/plugins-workspace](https://github.com/tauri-apps/plugins-workspace) |
| @tauri-apps/plugin-store 2.5.1 | 应用本地状态持久化 | Apache-2.0 OR MIT | [tauri-apps/plugins-workspace](https://github.com/tauri-apps/plugins-workspace) |
| rmcp 3.12.0 | 官方 Rust MCP 客户端与服务端；支持 stdio 和 Streamable HTTP Provider，启用 client/server、stdio、HTTP client/server、macros 与 which-command | Apache-2.0 | [modelcontextprotocol/rust-sdk](https://github.com/modelcontextprotocol/rust-sdk) |
| Axum 0.8.8 | 本机回环 Streamable HTTP MCP Provider 与 Bearer token 中间件 | MIT | [tokio-rs/axum](https://github.com/tokio-rs/axum) |
| schemars 1.2.1 | MCP 工具输入参数 JSON Schema 生成 | MIT | [GREsau/schemars](https://github.com/GREsau/schemars) |
| http 1.5.0 | 验证本机 MCP Provider 请求 authority | MIT OR Apache-2.0 | [hyperium/http](https://github.com/hyperium/http) |
| process-wrap 10.0.2 | MCP 与已批准 Agent 命令的子进程生命周期管理；Windows 使用 Job Object 关闭派生进程 | Apache-2.0 OR MIT | [watchexec/process-wrap](https://github.com/watchexec/process-wrap) |
| serde / serde_json | Rust MCP 配置及协议数据序列化 | MIT OR Apache-2.0 | [serde-rs/serde](https://github.com/serde-rs/serde) / [serde-rs/json](https://github.com/serde-rs/json) |
| tokio 1.54.1 | MCP 客户端异步运行、子进程/同步原语与 loopback 网络流 | MIT | [tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| reqwest 0.13.5 | Rust Agent 的 OpenAI 兼容 Chat Completions HTTPS 客户端；使用 rustls，不跟随重定向 | MIT OR Apache-2.0 | [seanmonstar/reqwest](https://github.com/seanmonstar/reqwest) |
| base64 0.23.1 | 解码 E2B Connect 命令事件里的 stdout/stderr 字节字段 | MIT OR Apache-2.0 | [rust-base64](https://github.com/marshallpierce/rust-base64) |
| tokio-util 0.7.20 | Agent 任务取消令牌 | MIT | [tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| tokio-tungstenite 0.30.0 | E2B HTTP 预览的 TLS WebSocket 上游连接与本机协议桥接；仅启用 connect、handshake 和 rustls webpki roots | MIT | [snapview/tokio-tungstenite](https://github.com/snapview/tokio-tungstenite) |
| russh 0.63.2 | SSH 密码认证、主机密钥严格核对、命令会话及密码认证端口转发；仅密码认证模式使用 | Apache-2.0 | [Eugeny/russh](https://github.com/Eugeny/russh) |
| zeroize 1.9.2 | 清除应用管理的 SSH 密码内存缓冲区 | MIT OR Apache-2.0 | [RustCrypto/utils](https://github.com/RustCrypto/utils) |
| futures-util 0.3.34 | WebSocket 消息流与 Sink 转发 | MIT OR Apache-2.0 | [rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| uuid 1.29.3 | 生成本机 E2B HTTP 预览代理的不可预测路由标识 | MIT OR Apache-2.0 | [uuid-rs/uuid](https://github.com/uuid-rs/uuid) |

Cargo 直接依赖 `tauri` 与构建依赖 `tauri-build` 都来自 [tauri-apps/tauri](https://github.com/tauri-apps/tauri)，采用 MIT 或 Apache-2.0 许可证。`tauri-plugin-dialog` 和 `tauri-plugin-store` 来自 [Tauri Plugins Workspace](https://github.com/tauri-apps/plugins-workspace)，采用 MIT 或 Apache-2.0 许可证。锁定版本以 `src-tauri/Cargo.lock` 为准。

## 当前资源

- 图标使用项目内联 SVG 绘制，未引入图标字体或图标包。
- 字体使用 Windows 系统字体回退栈，不从外部站点下载。
- MCP 核心使用官方 Rust `rmcp` SDK：客户端连接用户配置的本地 stdio 服务，Provider 供本机其他 AI 通过 stdio companion 或带 token 的 loopback Streamable HTTP 调用。
- Agent 模型请求由 Rust 侧 `reqwest` 发起；模型 API key 只保存在 Agent 状态内存中，不写入配置或任务历史。
- E2B 沙箱由 Rust 网关通过 HTTPS 控制；E2B API key、envd 沙箱访问令牌和 traffic access token 只保存在运行内存，只有模板 ID、运行时长和沙箱 ID 写入本地配置。远程命令逐次确认，沙箱默认禁用出网和公开流量。端口预览把 traffic token 注入到本地 loopback HTTP 代理请求中。
- Windows 上已批准的 Agent 命令使用 Job Object 管理进程树；这用于取消/退出清理，不提供文件、网络或资源隔离。
- Tauri capabilities 仅开放目录选择与配置存储所需插件命令；MCP 服务由 Rust 命令层按显式定义启动，没有开放 shell 或通用文件系统插件权限。
