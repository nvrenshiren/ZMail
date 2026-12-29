# ZMail privacy policy

[中文说明](#中文说明) · [Code signing policy](docs/signing.md) · [Security reports](SECURITY.md)

ZMail is a portable Windows desktop mail client maintained by [nvrenshiren](https://github.com/nvrenshiren). The current application has no developer-operated mail relay, analytics endpoint or built-in cloud AI service. The offline demo uses synthetic messages. You choose which accounts and clients to connect.

## Where your data goes

| Activity | Data and destination |
| --- | --- |
| Set up a mailbox | ZMail connects to the IMAP and SMTP services you select. For browser authorization, Google or Microsoft handles sign-in. ZMail receives the authorization response on a temporary loopback port and exchanges it for tokens with the provider. |
| Sync and send | Your provider processes mail, folders, flags, drafts, attachments, sender and recipient details. Sending delivers the message to the recipients you choose. With draft synchronization enabled, autosaved drafts can be uploaded. Sync and scheduled delivery can continue while the app runs in the tray. |
| Use an agent | You grant a local MCP client access to synchronized data across **all current and future accounts**, including deleted mail, drafts and attachments. The client may forward data to its own service. An uncached attachment can trigger a download from your provider. A proposed draft requires desktop approval before sending. |
| Other interactions | System notifications may show message details. Opening a provider guide opens its website in your browser. Downloads and reports on GitHub are subject to GitHub's policies. |

Review the policies of the providers and agent clients you choose. These may include [Google](https://policies.google.com/privacy), [Microsoft](https://privacy.microsoft.com/privacystatement), [Apple](https://www.apple.com/legal/privacy/), [Tencent](https://privacy.qq.com/), [NetEase](https://reg.163.com/agreement_mobile_ysbh_wap.shtml), [Alibaba Cloud](https://www.alibabacloud.com/help/en/legal/latest/privacy-policy), [GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement), [OpenAI](https://openai.com/policies/privacy-policy/) or [Anthropic](https://www.anthropic.com/legal/privacy). An employer or a custom mail operator can have its own policy.

## Local agent connections

Starting ZMail opens a local MCP endpoint at `http://127.0.0.1:32782/mcp`. It stays available in the tray and closes when you quit ZMail. The standalone server can also run over loopback HTTP on a separate port. Each HTTP request requires a bearer token. Cross-origin browser access is disabled. Keep the endpoint on this computer and do not expose it through a proxy or port forwarding.

## Storage, retention and control

- By default, ZMail keeps its SQLite database in `%LOCALAPPDATA%\com.whzhuke.zmail`. A custom `ZMAIL_HOME` changes that location. It stores synchronized mail, cached attachments, contacts, local preferences, tasks, calendar items, agent conversations and audit records. The database has no additional application-level encryption. Protect your Windows account, device and backups.
- Mailbox credentials and saved OAuth client settings use the system credential store. Process environment variables can supply OAuth client configuration. ZMail stores a digest of each MCP token. The client receives the token, so protect its configuration and the clipboard.
- Local records can persist until you remove them. Use the storage settings to manage eligible attachment caches. You can limit the sync scope or disable automatic synchronization. Review pending sends separately. Revoke an agent to stop further calls. Revocation cannot recall data a client has already received.
- Removing a mailbox deletes its local mail, drafts, cached files, scheduled jobs and related access records. It does not remove mail from the provider. Exported files, third-party copies and backups need separate handling.

## Portable setup and removal

Verify the [release](https://github.com/nvrenshiren/ZMail/releases) using the [signing guide](docs/signing.md), extract the ZIP to a new folder and keep both EXE files together. Start the desktop application.

1. Back up any local-only data you want to keep. Review unsent drafts, scheduled sends and pending sync changes before removing an account.
2. Revoke agent connections in ZMail and remove the matching client configuration. If you want local mailbox data erased, remove the accounts in **设置 → 邮箱账户 → 管理**. Revoke app passwords or OAuth access at the provider separately.
3. Exit with **退出 ZMail** in the tray. Stop connected MCP clients and any standalone HTTP server. Remove the extracted program folder. No system-wide installer is required.
4. For a complete local cleanup, inspect the location above or your custom data directory. Remove only ZMail data you intend to discard. Check Windows Credential Manager for remaining entries belonging to `com.whzhuke.zmail`. Do not delete shared folders or unrelated credentials. Backups and exported files are separate.

For privacy or security concerns, [contact the maintainer privately](https://github.com/nvrenshiren/ZMail/security/advisories/new) with a minimal description. Do not include passwords, tokens or actual messages.

## 中文说明

ZMail 在本机管理邮件，没有开发者运营的邮件中转服务、统计上报端点或内置云端模型。示例邮箱使用模拟数据。绑定后，ZMail 会按你的配置访问邮件服务商，收取邮件、同步状态、上传草稿并发信。启用草稿同步时，自动保存也可能上传。托盘运行时可以继续同步和定时发送。通知可能包含邮件信息。

启动 ZMail 会在本机 `http://127.0.0.1:32782/mcp` 提供服务，托盘运行时保持可用，完全退出后关闭。独立程序也可用其他本机端口运行。HTTP 服务逐请求验证令牌，禁止跨域访问。请勿通过代理或端口转发对外开放。

授权的 MCP 客户端能访问当前和将来绑定的全部邮箱，包括已同步的草稿、已删除邮件和附件。客户端可能把数据转交给其模型服务。授权前请查看相应服务的隐私政策。撤销连接可阻止后续调用，无法收回已读取的数据。

本地数据库和缓存没有额外加密。邮件凭据由系统凭据库保管。请保护用户目录、备份和客户端配置。更多设置见[使用指南](docs/guide.md)。

**安装与卸载**　核验后解压 ZIP，保留两个程序的原名。卸载前先备份本地资料，检查待发送、待同步项目，撤销 Agent 连接并删除客户端配置。如需删除本地邮件，请先在设置中移除对应邮箱，再从托盘退出 ZMail、关闭 MCP 客户端和独立运行的 HTTP 服务，删除解压目录。移除账户不会删除服务器邮件。需要彻底清理时，逐项核对 ZMail 数据目录、系统凭据库、导出文件和备份，并在服务商处撤销授权。
