export function mcpConfig(client: string, url: string | null, token = "••••••••") {
  // Only the desktop host knows whether it successfully bound the listener.
  if (!url) return null
  const authorization = `Bearer ${token}`
  if (client === "codex") {
    return [
      "[mcp_servers.zmail]",
      `url = ${JSON.stringify(url)}`,
      `http_headers = { Authorization = ${JSON.stringify(authorization)} }`,
    ].join("\n")
  }
  const zmail = { type: "http", url, headers: { Authorization: authorization } }
  return JSON.stringify({ mcpServers: { zmail } }, null, 2)
}
