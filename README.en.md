# ZMail

[简体中文](README.md) · [Windows x64 build](https://github.com/nvrenshiren/ZMail/actions/workflows/release.yml) · [Security](SECURITY.md)

ZMail is a Windows desktop mail client built with Rust, Tauri 2, React and the Zhuke design system. Search multiple accounts in one inbox, sync mail over IMAP, send via SMTP and give trusted agents access through a local MCP server. The user interface is in Simplified Chinese.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/inbox-dark.png">
  <img src="docs/inbox-light.png" alt="Unified inbox with a message preview and attachments, using simulated mail">
</picture>

## Windows x64 pre-releases

ZMail is seeking SignPath Foundation code signing. The current betas are signed only with the project's Tauri key. See the [Code signing policy](docs/signing.md) and [privacy policy, setup and removal instructions](PRIVACY.md).

Each upstream push to `main` builds a numbered beta. Download the ZIP, detached signature and checksums from [Releases](https://github.com/nvrenshiren/ZMail/releases). Follow the [Code signing policy](docs/signing.md) before extracting. The ZIP and both programs have version-bound Tauri signatures. **There is no Windows Authenticode publisher signature yet. Windows may report an unknown publisher.** These builds are for testing only.

## Build the Windows x64 preview

Install Git, PowerShell 7, [the Windows prerequisites for Tauri](https://v2.tauri.app/start/prerequisites/), Rust with the MSVC toolchain, Node.js 24 or 26 and pnpm 11.25.0. CI uses Rust 1.100.0.

```powershell
git clone https://github.com/nvrenshiren/ZMail.git
cd ZMail
rustup component add rustfmt clippy
.\scripts\local-preview.ps1
```

The script installs locked dependencies, checks the frontend and Rust workspace, builds both executables and tests the MCP binary with a temporary database. Keep `zmail-v0.2.4-beta.1.exe` and `zmail-mcp-v0.2.4-beta.1.exe` together in the reported release directory. Start the first one. Choose **先体验示例邮箱** to explore a simulated mailbox offline.

The [workflow](.github/workflows/windows.yml) runs on pull requests to `main` and via **Run workflow**. Public runs report SHA-256 checksums. A manual run in a private repository copy also keeps the two executables and checksum file for three days. These self-builds are unsigned. No release or automatic update is published.

## Connect your accounts

Under **设置 → 邮箱账户 → 添加邮箱**, choose QQ, NetEase 163 or 126, Tencent Enterprise, Alibaba Mail, Gmail, Outlook, iCloud or a custom IMAP/SMTP server. Each preset links to setup instructions. You can add multiple addresses per provider. Browser-based OAuth requires your own desktop client registration.

Configure sync folders, intervals and attachment caching per account. Select Inbox, Archive and Trash together to sync moves and restores. Server capabilities vary. Keep the app running in the tray for scheduled delivery. See the [user guide](docs/guide.md) and [tested scenarios](docs/verification.md) in Chinese.

## Connect an agent

ZMail starts a local MCP server at `http://127.0.0.1:32782/mcp`. Keep the desktop app running in the tray for Codex and other Streamable HTTP clients. Quitting ZMail stops the built-in server. Migrate existing stdio connections to HTTP. You can keep the same URL and token across future upgrades.

Create a separate read-only connection for each client under **Agent → Agent 连接 → 连接 Agent**. Copy the generated configuration into your client, reload it and try `list_accounts`, then `search_mail`. The [user guide](docs/guide.md#agent-接入) includes configuration examples and instructions for running the HTTP server separately.

**Each connection can read synchronized data from every current and future account**, including drafts, trash and attachments. Agents can submit proposed drafts with an additional grant. The user approves sending in ZMail. Revoke unwanted connections and protect the token, which is available to copy only when you create the connection.

Windows stores mail under `%LOCALAPPDATA%\com.whzhuke.zmail` by default. The system credential store holds mailbox credentials. SQLite message bodies and cached attachments have no additional encryption.

## Development

Run `pnpm install --frozen-lockfile` and `pnpm desktop` for development. The [contributor guide](CONTRIBUTING.md) covers isolated test data and individual checks. The Rust workspace contains the shared mail engine in [mail](mail), the desktop host in [src-tauri](src-tauri) and the local MCP HTTP server in [mcp](mcp). The frontend lives in [src](src).

ZMail is distributed under the [MIT license](LICENSE). See the [shadcn/ui license](src/shadcn/LICENSE.md) and [component provenance](src/shadcn/sources.json) for third-party files.
