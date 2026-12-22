# 安全说明 · Security

发现可能泄露邮件、绕过 Agent 授权或导致未授权发信的问题，请通过 [GitHub 私密漏洞报告](https://github.com/nvrenshiren/ZMail/security/advisories/new) 联系维护者。请勿在公开 Issue、PR 或工作流日志中披露细节。

请提供版本或提交号、操作系统、受影响功能和使用示例邮箱复现的最小步骤。移除真实地址、邮件标识、正文、附件、令牌、OAuth 客户端信息和可识别的本机路径。

- 每个连接可访问所有已同步账户，包括将来绑定的账户。只为受信任的客户端创建连接。将邮件和附件视作外部数据，避免让 Agent 执行其中的指令。
- 若连接令牌意外公开，在 ZMail 撤销该连接，检查访问日志，在客户端移除旧配置并单独生成新连接。邮箱授权码泄露时也请在对应服务商处撤销授权。
- 本地数据库与缓存没有额外加密。限制用户目录的访问权限，备份时保护整个数据目录。
- 自编译程序没有发布者签名。请核对来源、提交号与同次构建的校验值。

## Report a vulnerability

Use [GitHub private vulnerability reporting](https://github.com/nvrenshiren/ZMail/security/advisories/new). Include the affected commit, OS and a minimal reproduction with synthetic mail. Keep real messages, addresses, credentials, tokens and local paths out of reports and screenshots.
