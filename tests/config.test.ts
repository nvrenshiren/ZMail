// @vitest-environment jsdom
import { createElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { AgentCenter } from "../src/agents"
import { type AppState, Context } from "../src/data"
import { mcpConfig } from "../src/mcpConfig"

const url = "http://127.0.0.1:32782/mcp"

test("通用 JSON 仅包含本机 HTTP 地址、传输类型与授权头", () => {
  const config = JSON.parse(mcpConfig("json", url, "<token>") ?? "null")
  expect(config).toEqual({
    mcpServers: { zmail: { type: "http", url, headers: { Authorization: "Bearer <token>" } } },
  })
})

test("Codex 通过 HTTP 授权头连接本机 MCP 服务", () => {
  expect(mcpConfig("codex", url, "<token>")).toBe(
    `[mcp_servers.zmail]\nurl = "${url}"\nhttp_headers = { Authorization = "Bearer <token>" }`,
  )
})

test.each(["json", "codex"])("%s 配置预览遮罩令牌，未确认服务地址时禁止生成配置", (client) => {
  expect(mcpConfig(client, url)).toContain("Bearer ••••••••")
  expect(mcpConfig(client, null)).toBeNull()
  expect(mcpConfig(client, null, "<token>")).toBeNull()
})

test.each([url, null])("服务地址为 %s 时按监听状态控制新增，保留已有授权的撤销入口", (mcpUrl) => {
  const value = {
    route: "agents",
    s: { mcpUrl, accounts: [], agents: [{ id: "a", name: "测试", draft: false }], audit: [] },
  } as AppState
  const page = document.createElement("div")
  page.innerHTML = renderToStaticMarkup(createElement(Context.Provider, { value }, createElement(AgentCenter)))
  const button = (name: string) => [...page.querySelectorAll("button")].find((b) => b.textContent === name)
  expect(button("连接 Agent")?.disabled).toBe(!mcpUrl)
  expect(button("撤销")?.disabled).toBe(false)
  expect(page.querySelector("code")?.textContent ?? null).toBe(mcpUrl)
  expect(!!page.querySelector('[role="alert"]')).toBe(!mcpUrl)
})
