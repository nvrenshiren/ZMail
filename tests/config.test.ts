import { expect, test } from "vitest"
import { mcpConfig } from "../src/mcpConfig"

test("MCP 连接沿用桌面端的版本和自定义邮箱目录", () => {
  const command = "D:\\应用程序\\zmail-mcp-v0.1.0.exe"
  const home = "D:\\邮件 数据\\个人"
  for (const client of ["json", "claude"]) {
    const config = JSON.parse(mcpConfig(client, command, home, "<token>"))
    expect(config.mcpServers.zmail).toEqual({
      command,
      args: [],
      env: { ZMAIL_TOKEN: "<token>", ZMAIL_HOME: home },
    })
  }
  expect(mcpConfig("codex", command, home, "<token>")).toContain(`ZMAIL_HOME = ${JSON.stringify(home)}`)
  expect(mcpConfig("codex", command, null, "<token>")).not.toContain("ZMAIL_HOME")
})
