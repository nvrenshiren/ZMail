# Code signing policy

[Releases](https://github.com/nvrenshiren/ZMail/releases) · [Build workflow](../.github/workflows/release.yml) · [Privacy policy](../PRIVACY.md) · [Security reports](../SECURITY.md)

## Project and responsibilities

ZMail is an MIT-licensed Windows desktop email client. The portable archive contains the ZMail desktop application and its companion MCP server. The current public betas have version-bound Tauri project signatures and SHA-256 checksums. **They have no Windows Authenticode publisher signature. SignPath Foundation has not signed these builds.**

ZMail is seeking admission to the SignPath Foundation program. The following credit will apply only to releases that have actually been signed through the program after approval.

> Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)

| Role | Responsible maintainer | Scope |
| --- | --- | --- |
| Author and committer | [nvrenshiren](https://github.com/nvrenshiren) | Maintains application source, build scripts and workflows. |
| Reviewer | [nvrenshiren](https://github.com/nvrenshiren) | Reviews outside contributions, including dependencies and CI changes, before merging. |
| SignPath signing approver | [nvrenshiren](https://github.com/nvrenshiren) | Will manually review each signing request against the commit, build and artifact list before approval. |

Access to the source repository and SignPath requires multi-factor authentication. Only project-owned binaries from verifiable GitHub-hosted builds are in scope. For SignPath, both EXEs must carry the product name `ZMail` and the same build version. Third-party executables are excluded. If approved, Windows signatures and trusted timestamps must be verified before packaging and Tauri signing. The maintainer will investigate reported violations and cooperate with the Foundation.

Read the [privacy policy and removal instructions](../PRIVACY.md) before connecting a mailbox or an agent.

## Windows x64 测试版

从 `v0.2.4-beta.1` 起，ZMail 的 0.2.x 测试版在 GitHub Releases 标记为 **Pre-release**。目前尚未获得 SignPath Foundation 签名服务。**文件没有 Windows Authenticode 发布者签名，Windows 可能显示未知发布者或安全提示。** 请保留系统安全防护。本阶段不发布正式版，不向客户端推送更新。

ZMail 使用独立的 Tauri 项目密钥签署桌面程序、MCP 程序和整个便携 ZIP。签名覆盖最终文件、文件名和版本号。SHA-256 清单用于比对文件内容，信任来源是预先固定的项目公钥。

## 核验后运行

1. 从可信的 ZMail 源码检出版本使用[验签工具](../tools/verify/src/main.rs)与[项目公钥](zmail.pub)。先通过已有可信记录核对公钥文件的 SHA-256。不要使用下载包内提供的替代公钥。
2. 在 [Releases](https://github.com/nvrenshiren/ZMail/releases) 中选定测试版，把同一版本的 `.zip`、`.zip.sig` 和 `.sha256` 原名保存在同一目录。版本号应以你选定的受信发行记录为准。
3. 准备 PowerShell 7.4 或更新版本和 [Rust 工具链](../CONTRIBUTING.md)，在可信源码根目录运行下列命令。后续版本将示例版本号改为对应值。

```powershell
$pin = 'EBC49600F0141CF645EEEE7956DC3E7A2BCAA01A68C8F0F9234E188BE0D65A77'
if ((Get-FileHash -LiteralPath docs/zmail.pub).Hash -ne $pin) { throw 'Public key mismatch' }
.\scripts\verify-beta.ps1 -Directory "$HOME\Downloads" -Version '0.2.4-beta.1'
```

脚本先验证 ZIP，限制包内文件清单，再在独立临时目录中核对两个程序的签名、产品名称、版本和 SHA-256。全部通过后解压到新目录，保留两个程序的原名，打开主程序。升级前退出托盘和 MCP，备份数据。旧版客户端连接请[迁移到 HTTP](guide.md#agent-接入)。失败时请停用该文件并[私下报告](../SECURITY.md)。

## 构建、审批和分发

- 仓库维护者 `nvrenshiren` 管理源码、审查改动、控制签名环境和发行权限。发布工作流只接受上游仓库 `main` 的推送。PR 和手动自编译没有签名权限。
- 受限环境 `zmail-beta` 仅允许 `main` 分支。环境变量 `ZMAIL_PUBLIC_KEY_SHA256` 固定公钥摘要。加密私钥与口令分别保存在环境 Secrets `TAURI_SIGNING_PRIVATE_KEY` 和 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 中，仅签名步骤读取。
- `ZMAIL_SIGNPATH_STATE` 只在首次申请筹备期使用 `preparing`，提交申请后改为 `pending`。申请获批、被拒、撤回、终止或不再符合条件时，维护者必须立即关闭例外，将变量改为 `disabled`，停止在途发布。获批后另行接入受信任的 Windows 签名和审批，之前的测试版不转为正式版。
- [签名流水线](../.github/workflows/release.yml) 用独立工作流序号生成测试版版本。示例为 `0.2.4-beta.1`、`0.2.4-beta.2`。仅在运行器工作副本中同步版本，重跑保留原编号。构建或验签失败不得发布。已存在的标签及发行附件不覆盖。
- 只有通过验签的三个附件进入发布作业。作业核对草稿下载，再设为非最新的公开预发行，并从公开 URL 重新下载比对。若运行中断，先按提交和运行号核对草稿、标签和附件状态。出现签名问题时停止分发并通知维护者。

## 隐私和第三方

软件会根据用户配置连接邮箱服务商进行授权、收发和同步。未缓存附件可能从服务商获取。Agent 可读取所有已绑定及以后绑定邮箱的本地同步数据，数据是否进一步传输取决于所连接的客户端。使用前请核对其隐私条款。详见[本地存储、连接和撤销说明](guide.md)。代码和发行托管适用 [GitHub 隐私声明](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)，OAuth 服务另见 [Google](https://policies.google.com/privacy) 和 [Microsoft](https://privacy.microsoft.com/privacystatement)。

项目代码使用 [MIT 许可](../LICENSE)。便携包内附项目许可、shadcn/ui 许可和第三方组件说明，包含未修改 MPL 依赖的源代码下载链接。部分 Rust 包省略了上游仓库根目录的许可文件，补录来源包括 [alloc-stdlib](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE)、[imap-proto](https://github.com/djc/tokio-imap/blob/6593414bd66f93b3caa5b5f7f24241e53c3d7da4/LICENSE-MIT)、[tauri-plugin](https://github.com/tauri-apps/tauri/blob/e8a798648533627cda58889c09ec970a47e56dc8/LICENSE-MIT) 和 [webview2-com](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE)。
