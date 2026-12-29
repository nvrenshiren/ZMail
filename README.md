<p align="center">
  <img src="docs/zmail-icon.png" width="80" alt="ZMail">
</p>

<h1 align="center">ZMail · 逐科邮件</h1>

<p align="center">在一个收件箱里管理多个邮箱，让你信任的 Agent 帮你查邮件、找附件、起草回复。</p>

<p align="center">
  <a href="https://github.com/nvrenshiren/ZMail/actions/workflows/release.yml"><img src="https://github.com/nvrenshiren/ZMail/actions/workflows/release.yml/badge.svg?branch=main" alt="Windows x64 构建状态"></a>
  <a href="README.en.md">English</a> ·
  <a href="PRIVACY.md">隐私与卸载</a> ·
  <a href="docs/guide.md">使用指南</a> ·
  <a href="CONTRIBUTING.md">编译与测试</a> ·
  <a href="docs/verification.md">验证记录</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/inbox-dark.png">
  <img src="docs/inbox-light.png" alt="ZMail 统一收件箱，左侧为账户和文件夹，中间为邮件列表，右侧显示正文与附件。截图使用模拟数据。">
</picture>

**Windows x64 测试版**　[下载便携包](https://github.com/nvrenshiren/ZMail/releases) · [Code signing policy](docs/signing.md) · [浅色](docs/inbox-light.png) · [深色](docs/inbox-dark.png)　截图采用模拟数据。

每次推送到上游 `main` 都会编译一个新版本，通过验签后发布到 GitHub Pre-release。请下载同一版本的 ZIP、`.zip.sig` 和 `.sha256`，按[验签说明](docs/signing.md)核对后解压，运行 `zmail-v版本号.exe`。两个程序和 ZIP 均有 Tauri 项目签名。**当前没有 Windows Authenticode 发布者签名，系统可能提示未知发布者。**

## 功能一览

| 场景 | ZMail 可以做什么 |
| --- | --- |
| 多个邮箱一起收 | 统一收件箱、跨账户全文检索、按账户或标签筛选。同一服务商可以添加多个地址 |
| 在客户端和网页端接续处理 | 同步已读、星标、归档、删除和恢复。按邮箱选择同步周期、历史范围、文件夹、附件缓存和重试策略 |
| 写信和跟进 | 富文本、签名、模板、抄送、密送、草稿和定时发送。可把邮件加入本地待办或日历 |
| 从附件找回文件 | 按图片、文档、视频、音频、压缩包等分类，再按账户、时间、名称或发件人过滤 |
| 让 Agent 协助处理邮件 | 本机 MCP 服务提供 8 个工具，可跨邮箱检索、读取原文和附件、处理提问及提交待审批拟稿 |

## 自己编译

当前公开测试版使用 ZMail 的 Tauri 分离签名。项目正在申请 SignPath Foundation 免费代码签名，获批并实际启用后，会在对应发行页注明签名来源。参见 [Code signing policy](docs/signing.md)。

在 Windows x64 上准备 Git、PowerShell 7、[Tauri 所需的 MSVC、Windows SDK 和 WebView2](https://v2.tauri.app/start/prerequisites/)、Rust MSVC 工具链、Node.js 24 或 26，以及 `pnpm@11.25.0`。CI 使用 Rust 1.100.0，工作区声明的最低版本为 1.98。

```powershell
git clone https://github.com/nvrenshiren/ZMail.git
cd ZMail
rustup component add rustfmt clippy
.\scripts\local-preview.ps1
```

脚本安装锁定依赖，运行检查、测试和 Release 编译，再验证两个 x64 程序和 SHA-256 清单。打开输出目录中的 `zmail-v0.2.4-beta.1.exe`，将 `zmail-mcp-v0.2.4-beta.1.exe` 留在同一目录。默认输出位置是 `target\release`，自定义 Cargo 输出目录时以脚本打印的路径为准。

[PR 和手动自编译](https://github.com/nvrenshiren/ZMail/actions/workflows/windows.yml) 不会触发发布。私有仓库副本可手动生成限时下载包。详见[构建说明](CONTRIBUTING.md#github-actions)。

## 第一次使用

1. 选择「先体验示例邮箱」，无需登录即可试用搜索、附件筛选和模拟发信。真实账户从「设置 → 邮箱账户 → 添加邮箱」进入。
2. 选择 QQ、网易 163、网易 126、腾讯企业邮、阿里邮箱、Gmail、Outlook 或 iCloud，按绑定页的教程授权。其他邮箱可填写 IMAP 和 SMTP 参数。Google 和 Microsoft 的浏览器授权需要自行配置桌面 OAuth 客户端。
3. 在「设置 → 自动同步」调整各个邮箱的策略。要同步归档、删除和恢复，请同时选中收件箱、已归档和已删除。保持程序在托盘运行即可继续后台同步和定时发送。

各家服务器对目录、移动和已发送副本的支持不同。请先阅读[同步与升级说明](docs/guide.md)，实测范围见[验证记录](docs/verification.md)。

## 接入 Codex 等 MCP 客户端

启动 ZMail 后，Codex 和支持 Streamable HTTP 的本机客户端可连接 `http://127.0.0.1:32782/mcp`。保留在托盘即可继续使用，退出 ZMail 会关闭内置服务。旧版 stdio 连接请[迁移到 HTTP](docs/guide.md#agent-接入)，以后升级可沿用地址和令牌。

在「Agent → Agent 连接 → 连接 Agent」为每个客户端创建独立连接，优先选择只读。复制对应配置，在本机客户端保存后重新加载。先调用 `list_accounts` 检查可见账户，再尝试以下请求。

> 找出上周所有邮箱里带 PDF 附件的项目邮件，按发件人分组并列出来源。保留原有的未读状态。

**授权覆盖当前和今后绑定的全部邮箱**，包括已同步到本机的草稿、已删除邮件和附件。启用拟稿后，发送仍需在桌面端审批。可在「访问日志」核对调用或撤销连接。[工具参数、授权与存储说明](docs/guide.md#agent-接入)

## 数据与隐私

邮箱凭据通过系统凭据库管理。Windows 默认将邮件数据保存在 `%LOCALAPPDATA%\com.whzhuke.zmail`，SQLite 正文和缓存附件没有额外加密。请保护本地目录与客户端配置，提交问题时移除账号、凭据和真实邮件内容。详见[安全说明](SECURITY.md)。

## 代码结构

| 目录 | 内容 |
| --- | --- |
| [mail](mail) | Rust 邮件核心、SQLite、IMAP、SMTP、OAuth、同步和审计 |
| [src-tauri](src-tauri) | Tauri 2 桌面窗口、托盘、IPC、通知和后台调度 |
| [mcp](mcp) | 本机 MCP HTTP 服务与多客户端测试 |
| [src](src) | React、TypeScript、逐科设计系统的 shadcn/ui 组件和邮箱预设 |
| [tests](tests) | 前端行为、组件来源、邮件渲染和接入配置测试 |

ZMail 采用 [MIT 许可证](LICENSE)。第三方组件保留各自的许可声明，见 [shadcn/ui 许可](src/shadcn/LICENSE.md) 与[文件来源](src/shadcn/sources.json)。
