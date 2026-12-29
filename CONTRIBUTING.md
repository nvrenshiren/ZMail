# 参与 ZMail 开发

[项目首页](README.md) · [使用指南](docs/guide.md) · [安全报告](SECURITY.md)

## 准备环境

当前构建目标为 Windows x64。安装 Git、PowerShell 7、Visual Studio 的「使用 C++ 的桌面开发」工作负载、Windows SDK 和 WebView2。使用 [rustup](https://rustup.rs/) 安装 MSVC 工具链。前端使用 Node.js 24 或 26 和 `package.json` 锁定的 pnpm 版本。

在 PowerShell 7 中从项目根目录开始。以下变量只影响当前终端及其子进程。

```powershell
rustup toolchain install 1.100.0-x86_64-pc-windows-msvc --profile minimal --component rustfmt --component clippy
$env:RUSTUP_TOOLCHAIN = '1.100.0-x86_64-pc-windows-msvc'
pnpm --version  # 11.25.0
pnpm install --frozen-lockfile
```

开发时先退出托盘中的现有 ZMail，确认独立 MCP 服务未占用 `127.0.0.1:32782`，再将测试数据放到独立目录。使用示例邮箱，避免日常邮箱参与测试。

```powershell
$env:ZMAIL_HOME = Join-Path $env:TEMP ('zmail-dev-' + [guid]::NewGuid())
pnpm desktop
```

`pnpm start` 只启动 Vite。桌面交互依赖 Tauri IPC。`pnpm build:desktop` 生成内嵌前端的调试程序和 MCP 服务。真实 OAuth 客户端配置只通过绑定界面或进程环境提供，详见 [.env.example](.env.example)。

## 自编译和测试

运行 `.\scripts\local-preview.ps1` 执行与 CI 相同的完整流程。脚本检查前端、四个 Rust 包和 Tauri 版本是否一致，按 Cargo 元数据定位输出目录，验证 PE 架构、签名状态和版本化文件哈希，最后用临时数据库通过 HTTP 测试 MCP 成品。编译不会启动桌面程序，也不会登录真实邮箱。

需要定位问题时可以分步运行。

```powershell
pnpm install --frozen-lockfile
pnpm lint
pnpm test
node --test scripts/publish-beta.test.mjs
pnpm build:prod
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p zmail-core --tests --features live-self-check -- -D warnings
cargo test --locked --workspace
cargo check --locked --workspace
cargo build --workspace --exclude zmail-verify --locked --features custom-protocol --release
```

- `pnpm build:prod` 包含 TypeScript 类型检查。Rust workspace 覆盖 `zmail-core`、`zmail`、`zmail-mcp` 和 `zmail-verify`，均使用仓库锁文件。
- 上述分步命令到 Cargo 原始构建为止。完整脚本会创建版本化副本，再执行 `cargo test --locked -p zmail-mcp --test http versioned_windows_preview -- --exact --ignored`。手动接入步骤见[使用指南](docs/guide.md#agent-接入)。
- 公网 TLS 检测和真实邮箱测试在默认测试与 CI 中均不运行。CI 只对实邮测试代码做静态检查。手动实邮测试需要独立授权，详见[验收记录](docs/verification.md)。
- 已有同版本副本且哈希不同时，脚本会停止。请保留原文件与清单。日常开发可运行调试构建，准备新版本时统一更新工作区、锁文件、前端与 Tauri 版本。

## GitHub Actions

上游 `main` 的每次推送都会触发[签名测试版](.github/workflows/release.yml)，将运行编号写入前端、Tauri、Cargo 和锁文件，再执行构建、打包、独立验签和 GitHub Pre-release 分发。范围与签名要求见[签名政策](docs/signing.md)。分支 PR 与手动自编译使用下方的独立流程。

[Windows x64](.github/workflows/windows.yml) 在以 `main` 为目标的 PR 和手动运行时触发。手动运行时，在 **Actions → Windows x64 → Run workflow** 选择需要验证的分支。作业使用 Windows 托管运行器，只需源码读取权限，不需要邮箱、OAuth、MCP 或签名凭据。

| 运行场景 | 成功后的结果 |
| --- | --- |
| 公开仓库的自编译、私有副本的 PR | Summary 记录提交、版本及两个程序的 SHA-256，不上传二进制文件 |
| 自己的私有仓库副本手动运行 | 除摘要外，Artifacts 保留 3 天，包含两个版本化 EXE 和一份校验清单 |

若需要下载自编译包，可在自己的私有仓库中导入源码，启用 Actions 后手动运行。下载并解压后，在该目录运行以下命令并与**同一次构建**的摘要及清单核对。两个文件放在一起，启动主程序即可。自编译程序没有发布者签名，此工作流不会创建 Release 或推送更新。

```powershell
Get-FileHash -Algorithm SHA256 -Path .\zmail-v*.exe, .\zmail-mcp-v*.exe
Get-Content -Path .\zmail-v*.sha256
```

## 提交改动

- 在 PR 中说明影响的账户、服务商、同步方向或 MCP 权限，并说明复现与验证步骤。界面改动建议附浅色与深色示例截图。
- 组件上游原件保留于 [src/shadcn](src/shadcn)。更新时核对 [sources.json](src/shadcn/sources.json) 和逐文件哈希，不随意格式化上游代码。
- 不提交数据库、原始邮件、令牌、授权码、个人路径、日志或构建产物。涉及安全问题请按[安全说明](SECURITY.md)私下报告。
