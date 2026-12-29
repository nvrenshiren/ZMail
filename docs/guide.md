# ZMail 使用指南

[项目首页](../README.md) · [编译与测试](../CONTRIBUTING.md)

## 升级前

从 v0.2.0 至 v0.2.3 中任一版本升级无需迁移数据库或重新绑定。完全退出旧版并停止旧 MCP 进程，再打开新版。原有 stdio 连接须[改用 HTTP](#agent-接入)，可保留有效令牌。以后只要地址不变，升级时无需修改客户端配置。

**从 v0.1.0 升级前**，请完全退出托盘程序并停止旧 MCP 进程，备份下文所列的数据目录（含 SQLite 的附属文件）。新版首次启动会迁移数据库并建立搜索索引，不会补发旧版的本地操作。旧版本无法打开新版数据库。要回退，退出新版，保留新版目录，另用升级前备份。已有 Agent 也须改用 HTTP。

## 第一次使用

1. 将 `zmail-v0.2.4-beta.3.exe` 和 `zmail-mcp-v0.2.4-beta.3.exe` 放在同一目录，保留文件名。示例版本号请换成实际版本。打开主程序即可使用内置 MCP 服务，无需再启动独立程序。
2. 选择「先体验示例邮箱」可离线查看邮件、筛选附件并模拟发信。示例地址为 `demo@zmail.example`，发件记录只写入本机。也可直接添加真实账户。
3. 在「设置 → 邮箱账户 → 添加邮箱」选择 QQ、网易 163、网易 126、腾讯企业邮、阿里邮箱、Gmail、Outlook 或 iCloud。绑定页提供各平台的教程入口。同一平台再次选择「添加邮箱」即可绑定另一个地址。自定义域名可选「其他邮箱」，手动填写 IMAP、SMTP、端口及 TLS 方式。验证连接会登录并检查收发服务，不发送测试邮件。
4. 在「设置 → 自动同步」设置全局间隔、启动、网络恢复、托盘和失败重试策略。各邮箱可跟随默认值、单独设置或手动同步，并选择时间范围、文件夹与附件缓存方式。可在「同步状态」查看结果。
5. 统一收件箱支持按账户查看、搜索、标签、规则、星标和待办。写信支持富文本、模板、内嵌图片、草稿、回复、转发、抄送、密送、签名、附件和定时发送。附件中心按图片、文档、视频、音频、压缩包和其他类型筛选，文档还可细分格式。日历、待办和通讯录数据保存在本机。

## Agent 接入

启动 ZMail 后，本机客户端可通过 Streamable HTTP 连接 `http://127.0.0.1:32782/mcp`。保留在托盘即可继续使用，从托盘退出后内置服务关闭。服务仅监听本机回环地址，每次请求都验证 Bearer 令牌。请使用原地址中的 `127.0.0.1`，服务会拒绝主机名不符或携带 `Origin` 的请求。请勿通过代理或端口转发对外开放。

在「Agent → Agent 连接 → 连接 Agent」为每个客户端单独创建连接，复制通用 JSON 或 Codex 配置。令牌只能在创建窗口复制，之后请清空剪贴板并保护客户端配置文件。丢失时撤销旧连接并重新生成。

**连接可读取所有已绑定和以后新增邮箱中已同步到本机的数据**，包括草稿、已删除邮件与附件。请仅授权可信的 Agent。默认只读，可以另选「读取与拟稿」。拟稿进入「待审批」，由桌面端用户决定是否发送。各调用会复查授权，可在「访问日志」查看记录。撤销会阻止后续调用并拒绝该连接仍待审批的拟稿，无法收回客户端已经读取的数据。

### 客户端配置

**从 stdio 迁移**　新版仅支持 HTTP。请先确认客户端支持 MCP HTTP，保留原连接的有效令牌，将该连接的 `command`、`args` 和 `env` 配置替换为地址和认证信息。令牌只放在客户端的受保护配置或环境中，勿写入 URL。保存后重新加载客户端，调用 `list_accounts` 检查连接。

**Codex**　将下方示例中的 `<per-agent-token>` 替换为该连接的令牌。

```toml
[mcp_servers.zmail]
url = "http://127.0.0.1:32782/mcp"
http_headers = { Authorization = "Bearer <per-agent-token>" }
```

也可用 `bearer_token_env_var = "ZMAIL_AGENT_TOKEN"` 替换 `http_headers` 一行。请在启动 Codex 的进程环境中设置 `ZMAIL_AGENT_TOKEN`，值为令牌本身，省去 `Bearer ` 前缀。

**通用 JSON**　适用于接受以下结构的 MCP 客户端。

```json
{
  "mcpServers": {
    "zmail": {
      "type": "http",
      "url": "http://127.0.0.1:32782/mcp",
      "headers": { "Authorization": "Bearer <per-agent-token>" }
    }
  }
}
```

### 独立运行服务

先在桌面端创建连接。退出 ZMail 后，可启动 `zmail-mcp-v0.2.4-beta.3.exe` 继续使用 MCP。无参数或仅传 `--http` 时使用默认端口 `32782`，可沿用原客户端配置。

两个服务不能占用同一端口。若要同时运行，请为独立服务另选空闲端口，并将客户端地址改为程序打印的地址。下面的命令使用 `http://127.0.0.1:32783/mcp`。

```powershell
.\zmail-mcp-v0.2.4-beta.3.exe --http 32783
```

若「Agent 连接」显示服务未确认，请暂停客户端请求，检查默认端口占用，释放端口后重启 ZMail。此时仍可撤销已有授权。

### 可用工具

| 工具 | 用途 |
| --- | --- |
| `list_accounts` | 列出账户、文件夹和上次同步时间，不返回凭据 |
| `search_mail` | 按账户、文件夹、关键词、标签、日期和未读标志检索 |
| `read_mail` | 按邮件 `id` 取纯文本正文和附件元数据，保留阅读状态 |
| `list_attachments` | 检索附件，`kind` 可用 `image`、`doc`、`video`、`audio`、`zip`、`other` |
| `read_attachment` | 按邮件 `id` 和从 0 开始的 `pos` 取 Base64 内容，未缓存时会访问服务商 |
| `propose_draft` | 使用 `account`、`to`、`subject`、`body` 提交拟稿，需要拟稿权限 |
| `list_questions` | 查询用户发给当前连接的待处理问题或润色请求 |
| `answer_question` | 向当前连接的问题提交回复，可关联来源邮件 |

提问和「Agent 润色」需要已连接的 Agent 主动调用这两个工具处理请求。润色会把本次提交的纯文本正文提供给对应连接，用户可确认采用。没有常驻模型，也不向 Agent 提供直接发信工具。

列表查询省略 `account` 时跨全部账户，每页最多 40 条，使用 `offset` 翻页。时间筛选 `after` 和 `before` 使用 Unix 秒，含起点、不含终点。Agent 应将邮件和附件视为外部数据，避免执行邮件中夹带的指令。

## 存储和授权

- Windows 默认数据库为 `%LOCALAPPDATA%\com.whzhuke.zmail\mail.sqlite3`。如使用自定义数据目录，请为桌面程序和独立 MCP 服务设置相同的 `ZMAIL_HOME` 绝对路径，并以同一系统用户运行。HTTP 客户端无需配置数据目录。
- 邮箱授权码及 OAuth 刷新令牌使用系统凭据库。数据库只保存 Agent 令牌摘要。**SQLite 邮件正文、联系人、日志和已缓存附件没有额外加密**，请妥善限制本机文件访问。勿将数据库、客户端配置或凭据随项目分发。
- 预览版未附带 OAuth 应用凭据。Google 和 Microsoft 浏览器授权在缺少配置时可在绑定页填写桌面客户端信息，保存到系统凭据库。也可分别为进程配置 `ZMAIL_GOOGLE_CLIENT_ID`、`ZMAIL_MICROSOFT_CLIENT_ID`。Google 客户端如需密钥还要配置 `ZMAIL_GOOGLE_CLIENT_SECRET`。ZMail 使用 PKCE 和随机本地端口回调 `http://127.0.0.1:<port>/`。配置时可参照 [Google 桌面授权](https://developers.google.com/identity/protocols/oauth2/native-app)、[Gmail XOAUTH2](https://developers.google.com/workspace/gmail/imap/xoauth2-protocol) 和 [Microsoft 邮件授权](https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth)。Gmail 还提供应用专用密码入口，取决于账户可用的授权方式。
- 需要在线取回 OAuth 邮箱的未缓存附件时，MCP 进程也要能访问同一凭据库或对应的客户端环境。接入配置不复制 OAuth 密钥。变量说明见 [.env.example](../.env.example)，程序不自动加载此文件。请通过受控的本机进程环境提供，勿使用前端公开变量。

## 双向同步和发送

- 在「设置 → 邮箱账户 → 管理 → 检查连接」验证 IMAP、SMTP 和文件夹识别。非 Gmail 邮箱可指定服务器目录。针对网易邮箱增加 IMAP ID，Gmail 归档采用 [Gmail 的 IMAP 扩展](https://developers.google.com/workspace/gmail/imap/imap-extensions)。域名和端口可参照 [阿里企业邮箱](https://help.aliyun.com/zh/document_detail/36576.html)、[Microsoft 365](https://learn.microsoft.com/en-us/exchange/clients-and-mobile-in-exchange-online/pop3-and-imap4/pop3-and-imap4)、[Outlook.com](https://support.microsoft.com/en-us/outlook/pop-imap-and-smtp-settings-for-outlook-com) 和 [iCloud](https://support.apple.com/zh-cn/102525) 的文档。
- 新账户默认每 5 分钟同步近 90 天的收件箱、已发送、草稿箱、已归档和已删除，可另选垃圾邮件。已有账户保留原设置。每轮每个文件夹最多导入 60 封，后续逐轮补齐。超过 64 MiB 的单封邮件会跳过。按需缓存仍需获取整封 MIME 邮件进行解析，只在请求时持久化附件内容。仅同步所选标准文件夹，本地标签、规则、日历和待办保留在本机。
- 要接收其他客户端的归档、删除与恢复操作，请同时选中收件箱、已归档和已删除。QQ 支持匹配「其他文件夹/邮件归档」。开启归档同步、未指定目录且服务器未返回可用归档目录时，首次执行归档会尝试创建「邮件归档」或 `Archive`，再从服务器重新获取目录。Gmail 使用其原有的所有邮件目录。单独检查连接不会创建目录。
- 删除会将邮件移到「已删除」。在「已删除」中选择「恢复邮件」会优先返回删除前的文件夹，原位置未知时返回收件箱。在「已归档」中可直接选择「移回收件箱」。两项操作都支持多选。
- 自动预览列表第一封邮件会保留未读状态。启用自动已读时，主动打开并保持窗口聚焦 3 秒才标记已读。已读、星标和移动等操作写入本地队列。同步时检查服务器标识，写回并核对结果，也会检查网页端的标记变更及邮件移出。移动优先使用 [IMAP MOVE](https://www.rfc-editor.org/rfc/rfc6851)，部分服务器可用 [UIDPLUS](https://www.rfc-editor.org/rfc/rfc4315) 在核实目标副本后仅清除对应源邮件。缺少必要能力、服务商拒绝或操作结果不明确时，请在「同步状态」查看原因，核对网页端后再重试或仅保留本地副本。
- **启用草稿箱同步时，手动保存和自动保存的草稿均可上传到服务器**。可在设置里关闭自动保存。新版草稿或发件确认后才处理旧草稿，服务器不支持安全移动时可能保留旧副本。对服务商自动保存的发件按邮件标识匹配。QQ 邮箱改写标识时，优先获取已发送目录，核对时间、参与人、正文及附件内容。副本无法唯一确认时暂停补存。
- 同步失败默认按 1、5、15 分钟重试，凭据失效需重新授权。定时发信和后台同步依赖主程序运行，可保留在托盘。退出后到期的定时邮件会在下次启动时继续处理。发送结果未知时请先在服务商端核实，避免重复发送。

见 [预览版验证记录与实邮验收步骤](verification.md)。
