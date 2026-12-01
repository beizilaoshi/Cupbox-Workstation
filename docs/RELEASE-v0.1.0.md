# Cupbox Workstation v0.1.0 Preview 1

首个 Windows x64 预览版，面向评估和早期使用。尚未配置代码签名证书。

本版本属于 **Cupbox 大分支的专业工作站版**，基于 [beizilaoshi/Cupbox](https://github.com/beizilaoshi/Cupbox) 上游项目发展，独立维护桌面工作站能力。

## 安装包

- `Cupbox Workstation_0.1.0_x64-setup.exe`：NSIS 安装程序。
- `Cupbox Workstation_0.1.0_x64_en-US.msi`：Windows Installer 包。
- `SHA256SUMS.txt`：安装包 SHA-256 校验值。

安装程序会同时部署桌面应用和 `cupbox-mcp.exe`，供其他本机 AI 客户端通过 MCP stdio 启动。

## 安装要求

- Windows 10 或 Windows 11，x64。
- WebView2 Runtime。安装器包含 WebView2 引导程序；若系统没有运行时，首次安装需要联网下载。

## 发布状态

- MIT License，安装包及应用元数据包含许可证信息。
- 当前构建未使用代码签名证书，Windows SmartScreen 可能显示未知发布者提示。
- 该版本并非安全沙箱：本机命令、Agent 和 MCP 服务按当前 Windows 用户权限执行；worktree 只隔离 Git 文件。
- MCP Provider 的 HTTP 端点只监听本机 loopback；无公网/局域网服务和 OAuth。
- SSH/E2B Agent 任务远端文件仍需手动扫描并逐个审批回传；HMR 路径需要开发服务器适配随机代理前缀。
- E2B 云资源可能产生费用。配置 E2B API key 前请确认账户计费策略。

## 从源码构建

在 x64 Windows 开发环境安装 Node.js、Rust stable MSVC、Microsoft C++ Build Tools 和 Windows SDK 后运行：

```powershell
npm install
npm run release:windows
```

首次构建需要联网下载 WiX/NSIS 打包工具。安装包输出到 `src-tauri/target/release/bundle/`。
