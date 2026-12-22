export function mcpConfig(client: string, command: string, home: string | null, token: string) {
  const env = { ZMAIL_TOKEN: token, ...(home ? { ZMAIL_HOME: home } : {}) }
  if (client === "codex") {
    return [
      "[mcp_servers.zmail]",
      `command = ${JSON.stringify(command)}`,
      "",
      "[mcp_servers.zmail.env]",
      ...Object.entries(env).map(([key, value]) => `${key} = ${JSON.stringify(value)}`),
    ].join("\n")
  }
  return JSON.stringify({ mcpServers: { zmail: { command, args: [], env } } }, null, 2)
}
