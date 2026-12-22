import { invoke } from "@tauri-apps/api/core"
import { createContext, useContext, useEffect, useState } from "react"
import { toast } from "sonner"
import vendors from "./providers.json"
export const DEMO = "demo@zmail.example"
export const providers = vendors
export type Policy = {
  serverSent?: boolean
  mapping?: Record<string, string>
  mode: string
  period: number
  days: number
  files: string
  folders: string[]
}
export type Account = {
  email: string
  name: string
  provider: string
  imap: string
  imapPort: number
  smtp: string
  smtpPort: number
  imapStartTls: boolean
  startTls: boolean
  signature: string
  sync: Policy
  oauth: boolean
  synced: number
  nextAt: number
  error: string
  retries: number
}
export type FileData = { name: string; size: number; data: string }
export type Metadata = { messageId: string; references: string[]; replyTo: string; html: string }
export type Draft = {
  meta?: Metadata
  id: string
  account: string
  to: string
  cc: string
  bcc: string
  subject: string
  body: string
  files: FileData[]
  when: number
}
export type Mail = Omit<Draft, "when"> & {
  pendingSync: boolean
  remote: boolean
  folder: string
  sender: string
  address: string
  time: number
  unread: boolean
  starred: boolean
  todo: boolean
  label: string
  agent: string
  count: number
}
export type Attachment = {
  id: string
  pos: number
  name: string
  size: number
  sender: string
  address: string
  time: number
  account: string
  kind: string
  format: string
}
export type Agent = { name: string; id: string; draft: boolean }
export type Log = { time: number; account: string; actor: string; action: string; target: string }
export type Rule = {
  account?: string
  condition?: string
  name?: string
  stop?: boolean
  field: string
  keyword: string
  action: string
  enabled: boolean
  label: string
}
export type Contact = {
  company?: string
  notes?: string
  name: string
  email: string
  phone: string
  group: string
}
export type Note = {
  account?: string
  time?: string
  end?: string
  location?: string
  remind?: number
  id: string
  name: string
  date: string
  body: string
  state: string
  mail?: string
}
export type Options = {
  theme?: string
  closeToTray?: boolean
  compact?: boolean
  font?: string
  read?: boolean
  sender?: string
  reply?: boolean
  sign?: boolean
  replySign?: boolean
  reduce?: boolean
  notify?: boolean
  preview?: boolean
  notifyError?: boolean
  notifyAgent?: boolean
  notifyTasks?: boolean
  sound?: boolean
  quiet?: boolean
  retention?: number
  plain?: boolean
  hideNotice?: boolean
  autoDraft?: boolean
  signatures?: Record<string, string>
  contacts?: Contact[]
  tasks?: Note[]
  events?: Note[]
  templates?: { name: string; body: string }[]
}
export type Prefs = {
  enabled: boolean
  period: number
  startup: boolean
  tray: boolean
  reconnect: boolean
  retry: number
  rules: Rule[]
  labels: string[]
  options: Options
}
export type Settings = {
  accounts: Account[]
  agents: Agent[]
  prefs: Prefs
  audit: Log[]
  storage: number[]
  oauth: string[]
  executable: string
  home: string | null
  changes: { id: string; account: string; subject: string; issue: string }[]
  conversations: {
    id: string
    agent: string
    question: string
    answer?: string
    sources: string[]
    time: number
  }[]
}
export type Query = Partial<{
  account: string
  folder: string
  filter: string
  text: string
  offset: number
  sender: string
  recipient: string
  after: number
  before: number
  label: string
  unread: boolean
  starred: boolean
  files: boolean
  kind: string
  format: string
  thread: string
}>
export type Page<T> = { items: T[]; total: number; counts: Record<string, number> }
export type Composer = { draft: Draft; mode: string }
export const folders: Record<string, string> = {
  inbox: "收件箱",
  stars: "星标邮件",
  drafts: "草稿箱",
  sent: "已发送",
  later: "定时发送",
  archive: "已归档",
  spam: "垃圾邮件",
  trash: "已删除",
  failed: "发送异常",
  pending: "待审批",
  rejected: "已拒绝",
  sending: "正在发送",
}
export const syncFolders = ["inbox", "sent", "drafts", "archive", "spam", "trash"]
export const newAccount = (id: string): Account => {
  const v = providers.find((x) => x.id === id) ?? providers[providers.length - 1]
  return {
    name: "",
    email: "",
    provider: id,
    imap: v.imap,
    smtp: v.smtp,
    imapPort: 993,
    smtpPort: v.port,
    imapStartTls: false,
    startTls: v.port === 587,
    oauth: id === "gmail" || id === "outlook",
    synced: 0,
    nextAt: 0,
    retries: 0,
    error: "",
    signature: "",
    sync: {
      serverSent: id === "gmail" || id === "outlook",
      mode: "default",
      days: 90,
      period: 5,
      files: "demand",
      folders: syncFolders.filter((folder) => folder !== "spam"),
    },
  }
}
export const call = <T = void>(op: string, args: object = {}) =>
  invoke<T>("request", { input: { op, ...args } })
export const report = (e: unknown) => toast.error(String(e))
export const stamp = (t: number) =>
  t
    ? new Date(t * 1000).toLocaleString("zh-CN", {
        month: "2-digit",
        day: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
        hour12: false,
      })
    : "尚未同步"
export const day = (d = new Date()) =>
  [d.getFullYear(), String(d.getMonth() + 1).padStart(2, "0"), String(d.getDate()).padStart(2, "0")].join("-")
export const size = (n: number) =>
  n > 1048575 ? (n / 1048576).toFixed(1) + " MB" : n > 1023 ? Math.ceil(n / 1024) + " KB" : n + " B"
export const acctName = (s: Settings, email: string) =>
  s.accounts.find((a) => a.email === email)?.name || email
export function blank(account: string, to = ""): Draft {
  return { id: "", account, to, cc: "", bcc: "", subject: "", body: "", files: [], when: 0 }
}
export function defaultSender(s: Settings, scope: string) {
  return (
    scope ||
    s.accounts.find((a) => a.email === s.prefs.options.sender)?.email ||
    s.accounts.find((a) => a.email !== DEMO)?.email ||
    s.accounts[0]?.email ||
    ""
  )
}
export type AppState = {
  s: Settings
  revision: number
  route: string
  go: (page: string) => void
  scope: string
  setScope: (value: string) => void
  query: Query
  search: (query: Query, id?: string) => void
  focus: string
  refresh: () => Promise<void>
  act: (op: string, args?: object, msg?: string) => Promise<boolean>
  save: (prefs: Prefs) => Promise<boolean>
  options: (opts: Options) => Promise<boolean>
  compose: (mode?: string, draft?: Draft) => void
  change: (ids: string[], action: string, value: string) => Promise<boolean>
  bind: (id?: string, renew?: Account) => void
  sync: (email?: string) => void
  active: string[]
  editSync: (a: Account) => void
  advanced: () => void
  viewFile: (id: string, pos: number, name: string) => void
  openMail: (id: string) => void
  newTask: (mail: Mail, event?: boolean) => void
}
export const Context = createContext<AppState | null>(null)
export function useApp() {
  const ctx = useContext(Context)
  if (!ctx) throw Error("ZMail 未初始化")
  return ctx
}
export function useLoad<T>(op: string, args: object, version: number, enabled = true) {
  const key = JSON.stringify(args)
  const [state, set] = useState<{ key: string; value: T; version: number }>()
  useEffect(() => {
    let keep = true
    if (enabled)
      call<T>(op, JSON.parse(key))
        .then((value) => {
          if (keep) set({ key, value, version })
        })
        .catch((e) => {
          if (keep) {
            set(undefined)
            report(e)
          }
        })
    return () => {
      keep = false
    }
  }, [op, key, version, enabled])
  return enabled && state?.key === key ? state.value : undefined
}
export const download = async (id: string, pos: number) => {
  try {
    if (await call<boolean>("download", { id, pos })) toast.success("已保存附件")
  } catch (e) {
    report(e)
  }
}
export const asOptions = (v: string[]) => v.map((x) => [x, x] as [string, string])
export const accountOptions = (s: Settings): [string, string][] =>
  s.accounts.map((a) => [a.email, a.name + " · " + a.email])
export const provider = (id: string) =>
  id === "demo" ? "本机示例" : providers.find((v) => v.id === id)?.name || id

export function summarize(body: string) {
  const original = body.split(/^-+\s*原邮件\s*-+|^On .+wrote:\s*$/im)[0]
  const parts = original
    .split(/[\n。！？]/)
    .map((x) => x.trim())
    .filter((x) => x.length > 3 && !/^(>|[-_]{3}|发件人|收件人|发送时间)/.test(x))
  return (
    parts.find((x) => /请|需要|之前|截止|确认|务必|安排|deadline|please/i.test(x)) ||
    parts.find((x) => x.length > 12) ||
    parts[0] ||
    ""
  ).slice(0, 96)
}
