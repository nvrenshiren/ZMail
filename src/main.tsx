import { notify, useNotices } from "./notify"
import { useEffect, useState, useRef, useCallback, type ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { isTauri } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { listen } from "@tauri-apps/api/event"
import { toast } from "sonner"
import { Toaster } from "@/components/ui/sonner"
import { TooltipProvider } from "@/components/ui/tooltip"
import { Theme } from "@/scope"
import {
  Mail as Envelope,
  CalendarDays,
  ListChecks,
  Contact,
  Bot,
  Search,
  SlidersHorizontal,
  RefreshCw,
  Moon,
  Sun,
  Settings as Gear,
  Minus,
  Square,
  X,
  Inbox,
  Star,
  FilePenLine,
  Send,
  Clock3,
  Archive,
  ShieldAlert,
  Trash2,
  Paperclip,
  ListFilter,
  SquarePen,
  Layers,
  ChevronsUpDown,
  Plus,
  ArrowLeft,
  Activity,
  PenLine,
  Bell,
  ShieldCheck,
  HardDrive,
  Keyboard,
  Info,
  KeyRound,
  History,
  MessageSquare,
  BookOpen,
  TriangleAlert,
} from "lucide-react"
import {
  Button,
  Icon,
  Face,
  Menu,
  Trigger,
  Items,
  Item,
  Divider,
  Ghost,
  Link,
  Field,
  Pick,
  Check,
  Line,
  Modal,
  AddressText,
} from "./ui"
import {
  Context,
  call,
  useApp,
  report,
  useLoad,
  acctName,
  blank,
  defaultSender,
  folders,
  accountOptions,
  type Account,
  type Prefs,
  type Query,
  type AppState,
  type Page,
  type Mail,
  type Settings,
  type Composer,
} from "./data"
import { Mailbox, ComposerView, Labels } from "./mail"
import { Attachments, Preview } from "./attachments"
import { SettingsView, Binding, SyncEdit } from "./settings"
import { AgentCenter } from "./agents"
import { Organizer, TaskEdit } from "./organize"
import "./theme.css"
import "./app.css"
import "./mail.css"
import "./pages.css"

const top = [
  ["inbox", "邮件", Envelope],
  ["calendar", "日历", CalendarDays],
  ["tasks", "待办", ListChecks],
  ["contacts", "通讯录", Contact],
  ["agents", "Agent", Bot],
] as const
const settings = [
  ["accounts", "邮箱账户", Envelope],
  ["signature", "邮件签名", PenLine],
  ["autosync", "自动同步", RefreshCw],
  ["sync", "同步状态", Activity],
  ["general", "通用", SlidersHorizontal],
  ["notify", "通知", Bell],
  ["privacy", "隐私与安全", ShieldCheck],
  ["storage", "存储管理", HardDrive],
  ["keys", "快捷键", Keyboard],
  ["about", "关于 ZMail", Info],
] as const
const agents = [
  ["agents", "Agent 连接", Bot],
  ["tools", "能力与数据范围", KeyRound],
  ["log", "访问日志", BookOpen],
  ["assistant", "邮件助手", MessageSquare],
  ["pending", "待审批", ListChecks],
  ["history", "审批记录", History],
] as const
const icons = {
  inbox: Inbox,
  stars: Star,
  drafts: FilePenLine,
  sent: Send,
  later: Clock3,
  archive: Archive,
  spam: ShieldAlert,
  trash: Trash2,
  failed: TriangleAlert,
}
function section(route: string) {
  if (settings.some(([r]) => r === route) || route === "syncAccounts" || route === "guide") return "settings"
  if (agents.some(([r]) => r === route)) return "agents"
  return ["calendar", "tasks", "contacts"].includes(route) ? route : "inbox"
}
function Header({ writing }: { writing: boolean }) {
  const { s, route, go, scope, search, query, advanced, options, sync, active } = useApp()
  const [text, setText] = useState("")
  useEffect(() => setText(route === "search" ? (query.text ?? "") : ""), [route, query.text])
  const area = section(route),
    dark = document.documentElement.dataset.shadcnTheme === "dark"
  const win = isTauri() ? getCurrentWindow() : null
  return (
    <header className="bar">
      <div className="brand" data-tauri-drag-region>
        <i className="mark" />
        ZMail
      </div>
      {!writing && s.accounts.length > 0 && (
        <nav className="modules">
          {top.map(([id, t, I]) => (
            <Ghost key={id} className={area === id ? "on" : ""} aria-label={t} onClick={() => go(id)}>
              <I />
              <span>{t}</span>
            </Ghost>
          ))}
        </nav>
      )}
      <div className="grow drag" data-tauri-drag-region />
      {!writing && s.accounts.length > 0 && (
        <>
          <div className="searchBox">
            <Search size={17} />
            <SearchField value={text} set={setText} submit={() => search({ text, account: scope })} />
            <kbd>Ctrl K</kbd>
            <Icon label="高级搜索" onClick={advanced}>
              <SlidersHorizontal />
            </Icon>
          </div>
          <Icon label="同步邮件" disabled={!!active.length} onClick={() => sync()}>
            <RefreshCw className={active.length ? "spin" : ""} />
          </Icon>
        </>
      )}
      <Icon
        className="toolsExtra"
        label={dark ? "浅色模式" : "深色模式"}
        onClick={() => options({ theme: dark ? "light" : "dark" })}
      >
        {dark ? <Sun /> : <Moon />}
      </Icon>
      {!writing && (
        <Icon label="设置" className={area === "settings" ? "on" : ""} onClick={() => go("accounts")}>
          <Gear />
        </Icon>
      )}
      {!writing && s.accounts.length > 0 && (
        <Ghost className="userButton" aria-label="账户管理" onClick={() => go("accounts")}>
          <Face name={s.accounts[0].name} />
        </Ghost>
      )}
      <div className="win">
        <Icon label="最小化" onClick={() => win?.minimize()}>
          <Minus />
        </Icon>
        <Icon label="最大化或还原" onClick={() => win?.toggleMaximize()}>
          <Square />
        </Icon>
        <Icon label="关闭" onClick={() => win?.close()}>
          <X />
        </Icon>
      </div>
    </header>
  )
}
import { Input } from "./ui"
function SearchField({
  value,
  set,
  submit,
}: {
  value: string
  set: (v: string) => void
  submit: () => void
}) {
  return (
    <Input
      id="globalSearch"
      placeholder="搜索邮件"
      aria-label="搜索邮件"
      value={value}
      onChange={(e) => set(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter" && !e.nativeEvent.isComposing) submit()
      }}
    />
  )
}
function Side() {
  const { s, scope, setScope, route, go, compose, bind, revision, search, query } = useApp()
  const [labels, set] = useState(false)
  const counts =
    useLoad<Page<Mail>>("list", { query: { account: scope, folder: "inbox" } }, revision)?.counts ?? {}
  const area = section(route)
  if (area === "agents" || area === "settings") {
    const items = area === "agents" ? agents : settings
    return (
      <aside>
        <h2>{area === "agents" ? "Agent 中心" : "设置"}</h2>
        {items.map(([id, t, I], i) => (
          <div key={id}>
            {i === (area === "agents" ? 3 : 4) && <h3>{area === "agents" ? "邮件协作" : "偏好设置"}</h3>}
            <Ghost
              className={
                (route === "syncAccounts" ? "autosync" : route === "guide" ? "accounts" : route) === id
                  ? "on"
                  : ""
              }
              onClick={() => go(id)}
            >
              <I />
              {t}
              {id === "pending" && <em>{counts.pending || ""}</em>}
            </Ghost>
          </div>
        ))}
        <div className="grow" />
        <Ghost onClick={() => go("inbox")}>
          <ArrowLeft />
          返回收件箱
        </Ghost>
      </aside>
    )
  }
  const pick = (email: string) => {
    setScope(email)
    go("inbox")
  }
  return (
    <aside>
      <Button className="write" onClick={() => compose()}>
        <SquarePen />
        写邮件
      </Button>
      <Menu>
        <Trigger asChild>
          <Ghost>
            <Layers />
            <span className="grow truncate left">{scope ? acctName(s, scope) : "全部账户"}</span>
            <ChevronsUpDown />
          </Ghost>
        </Trigger>
        <Items align="start" className="accountMenu">
          <Item onSelect={() => pick("")}>
            <Layers />
            全部账户
          </Item>
          {s.accounts.map((a, i) => (
            <Item key={a.email} onSelect={() => pick(a.email)}>
              <Face name={a.name} idx={i} />
              <div>
                {a.name}
                <small>
                  <AddressText text={a.email} />
                </small>
              </div>
            </Item>
          ))}
          <Divider />
          <Item onSelect={() => bind()}>
            <Plus />
            添加邮箱
          </Item>
          <Item onSelect={() => go("accounts")}>
            <Gear />
            管理账户
          </Item>
        </Items>
      </Menu>
      {Object.entries(icons).map(([id, I]) =>
        id !== "failed" || counts.failed ? (
          <Ghost key={id} className={route === id ? "on" : ""} onClick={() => go(id)}>
            <I />
            {folders[id]}
            <em>{counts[id] || ""}</em>
          </Ghost>
        ) : null,
      )}
      <h3 className="row">
        我的标签
        <span className="grow" />
        <Icon label="管理标签" onClick={() => set(true)}>
          <Plus />
        </Icon>
      </h3>
      {s.prefs.labels.map((name, i) => (
        <Ghost
          key={name}
          className={route === "search" && query.label === name ? "on" : ""}
          onClick={() => search({ label: name, account: scope })}
        >
          <i className="dot" style={{ background: ["#649bea", "#ed9d44", "#139669", "#e4829a"][i % 4] }} />
          <span className="truncate" title={name}>
            {name}
          </span>
        </Ghost>
      ))}
      <div className="bottom">
        <Ghost className={route === "files" ? "on" : ""} onClick={() => go("files")}>
          <Paperclip />
          附件中心
        </Ghost>
        <Ghost className={route === "rules" ? "on" : ""} onClick={() => go("rules")}>
          <ListFilter />
          收信规则
        </Ghost>
        <Ghost onClick={() => go("pending")}>
          <Bot />
          Agent 待审批<em>{counts.pending || ""}</em>
        </Ghost>
      </div>
      {labels && <Labels close={() => set(false)} />}
    </aside>
  )
}
function Advanced({ close }: { close: () => void }) {
  const { scope, s, search, query } = useApp()
  const [v, edit] = useState<Query>({ ...query, account: query.account ?? scope })
  const [from, start] = useState(""),
    [to, end] = useState("")
  const save = () => {
    const after = from ? Date.parse(from + "T00:00:00") / 1000 : 0
    const before = to ? Date.parse(to + "T23:59:59") / 1000 + 1 : 0
    if (!Number.isFinite(after + before) || (before && after >= before)) {
      toast.error("请检查起止日期")
      return
    }
    search({ ...v, after, before })
    close()
  }
  return (
    <Modal
      title="高级搜索"
      width={620}
      close={close}
      footer={
        <>
          <Line
            onClick={() => {
              edit({})
              start("")
              end("")
            }}
          >
            清空
          </Line>
          <Button onClick={save}>
            <Search />
            搜索邮件
          </Button>
        </>
      }
    >
      <Field name="包含关键词" value={v.text || ""} set={(text) => edit({ ...v, text })} />
      <div className="cols">
        <Pick
          name="邮箱账户"
          value={v.account || ""}
          set={(account) => edit({ ...v, account })}
          items={[["", "全部账户"], ...accountOptions(s)]}
        />
        <Pick
          name="文件夹"
          value={v.folder || ""}
          set={(folder) => edit({ ...v, folder })}
          items={[["", "全部文件夹"], ...Object.entries(folders)]}
        />
        <Field name="发件人" value={v.sender || ""} set={(sender) => edit({ ...v, sender })} />
        <Field name="收件人" value={v.recipient || ""} set={(recipient) => edit({ ...v, recipient })} />
        <Field name="起始日期" placeholder="YYYY-MM-DD" value={from} set={start} />
        <Field name="结束日期" placeholder="YYYY-MM-DD" value={to} set={end} />
      </div>
      <div className="row">
        <Check name="包含附件" on={!!v.files} set={(files) => edit({ ...v, files })} />
        <Check name="仅未读" on={!!v.unread} set={(unread) => edit({ ...v, unread })} />
        <Check name="仅星标" on={!!v.starred} set={(starred) => edit({ ...v, starred })} />
      </div>
    </Modal>
  )
}
function App() {
  const [s, set] = useState<Settings>(),
    [err, error] = useState(""),
    [revision, bump] = useState(0),
    [scope, setScope] = useState(""),
    [route, to] = useState("inbox"),
    [query, filter] = useState<Query>({}),
    [focus, select] = useState("")
  const [modal, show] = useState<ReactNode>(),
    [writer, write] = useState<Composer>(),
    [active, running] = useState<string[]>([])
  const seq = useRef(0)
  const refresh = useCallback(async () => {
    const n = ++seq.current
    try {
      const data = await call<Settings>("settings")
      if (seq.current !== n) return
      set(data)
      error("")
      bump((v) => v + 1)
      setScope((v) => (data.accounts.some((a) => a.email === v) ? v : ""))
    } catch (e) {
      error(String(e))
      report(e)
    }
  }, [])
  useEffect(() => {
    void refresh()
  }, [refresh])
  useNotices(s)
  const opts = s?.prefs.options
  const [dark, setDark] = useState(matchMedia("(prefers-color-scheme: dark)").matches)
  const theme = opts?.theme === "dark" || (opts?.theme === "system" && dark) ? "dark" : "light"
  document.documentElement.dataset.shadcnTheme = theme
  document.body.classList.toggle("reduced", !!opts?.reduce)
  useEffect(() => {
    const adapt = (e: MediaQueryListEvent) => setDark(e.matches)
    const media = matchMedia("(prefers-color-scheme: dark)")
    media.addEventListener("change", adapt)
    const online = () => void call("online").catch(report)
    window.addEventListener("online", online)
    const unsubs = isTauri()
      ? [
          listen("mail-changed", refresh),
          listen<{ email: string; added: number; error?: string; issues: number }>(
            "sync-done",
            ({ payload: p }) => {
              void refresh()
              const o = opts || {}
              const label = o.preview === false || o.hideNotice !== false ? "邮箱" : p.email
              if (p.error && o.notifyError !== false) notify(o, label + " · " + p.error, true)
              else if (p.issues && o.notifyError !== false)
                notify(o, label + " 有 " + p.issues + " 项同步待处理", true)
              if (p.added && o.notify !== false) notify(o, label + " 新增 " + p.added + " 封未读邮件")
            },
          ),
        ]
      : []
    return () => {
      window.removeEventListener("online", online)
      media.removeEventListener("change", adapt)
      for (const off of unsubs) void off.then((fn) => fn())
    }
  }, [refresh, opts])
  useEffect(() => {
    if (!s?.agents.length) return
    const id = setInterval(() => {
      void refresh()
    }, 10000)
    return () => clearInterval(id)
  }, [refresh, s?.agents.length])
  function close() {
    show(null)
  }
  function go(page: string) {
    close()
    to(page)
    filter({})
    select("")
    write(undefined)
  }
  function search(q: Query, id = "") {
    go("search")
    filter(q)
    select(id)
  }
  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return
      const el = e.target as HTMLElement
      if (
        (e.ctrlKey || e.metaKey) &&
        e.key.toLowerCase() === "a" &&
        !el.closest("input,textarea,article,.copy,pre,code,[contenteditable]")
      )
        e.preventDefault()
      if (document.querySelector("[role=dialog],[role=listbox],[role=menu]")) return
      if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault()
        document.getElementById("globalSearch")?.focus()
      }
      if (e.ctrlKey && e.key.toLowerCase() === "n" && !writer && s?.accounts.length) {
        e.preventDefault()
        compose()
      }
      if (e.key === "Escape" && !writer) go("inbox")
    }
    window.addEventListener("keydown", handle)
    return () => window.removeEventListener("keydown", handle)
  })
  if (!s)
    return (
      <div className="welcome">
        <i className="mark" />
        <h2>ZMail</h2>
        {err ? (
          <>
            <p>{err}</p>
            <Button onClick={refresh}>重试</Button>
          </>
        ) : (
          "正在打开本地邮件库…"
        )}
      </div>
    )
  async function act(op: string, args: object = {}, msg?: string) {
    try {
      await call(op, args)
      if (msg) toast.success(msg)
      await refresh()
      return true
    } catch (e) {
      report(e)
      return false
    }
  }
  const save = (prefs: Prefs) => act("savePrefs", { prefs })
  function compose(mode = "写邮件", draft?: Composer["draft"]) {
    if (!s?.accounts.length) return
    const account = defaultSender(s, scope)
    write({ mode, draft: draft ?? blank(account) })
    close()
  }
  const sync = (email?: string) => {
    for (const a of s.accounts.filter((a) => !email || a.email === email)) {
      if (active.includes(a.email)) continue
      running((xs) => [...xs, a.email])
      void call<{ added: number; skipped: number; errors: number; more: boolean }>("sync", { email: a.email })
        .then((r) => {
          if (r.errors) toast.warning(a.name + " 有项目待处理，请查看同步状态")
          else if (!r.added) toast.success(a.name + (r.more ? " 已同步一批，仍有待处理邮件" : " 已同步"))
          if (r.skipped) toast.warning("跳过 " + r.skipped + " 封过大或无法解析的邮件")
        })
        .catch(report)
        .finally(() => running((xs) => xs.filter((x) => x !== a.email)))
    }
  }
  const bind = (id?: string, renew?: Account) => show(<Binding initial={id} renew={renew} close={close} />)
  const ctx: AppState = {
    s,
    scope,
    setScope,
    route,
    go,
    revision,
    query,
    search,
    focus,
    refresh,
    act,
    save,
    options: (patch) => save({ ...s.prefs, options: { ...s.prefs.options, ...patch } }),
    compose,
    change: (ids, action, value) => act("change", { ids, action, value }),
    bind,
    sync,
    active,
    editSync: (account) => show(<SyncEdit account={account} close={close} />),
    advanced: () => show(<Advanced close={close} />),
    viewFile: (id, pos, name) => show(<Preview id={id} pos={pos} name={name} close={close} />),
    openMail: (id) => search({}, id),
    newTask: (mail, event) => show(<TaskEdit event={!!event} mail={mail} close={close} />),
  }
  const area = section(route)
  return (
    <Theme.Provider value={theme}>
      <Context.Provider value={ctx}>
        <TooltipProvider delayDuration={400}>
          <Header writing={!!writer} />
          {!s.accounts.length && area !== "settings" ? (
            <div className="welcome">
              <i className="mark" />
              <h1>欢迎使用 ZMail</h1>
              <p className="dim">在一个收件箱里处理工作和个人邮件。</p>
              <Button size="lg" onClick={() => bind()}>
                <Plus />
                添加第一个邮箱
              </Button>
              <Link onClick={() => act("demo")}>先体验示例邮箱</Link>
              <small>逐科 / whzhuke</small>
            </div>
          ) : (
            <div className="layout">
              {writer ? (
                <ComposerView item={writer} close={() => write(undefined)} />
              ) : (
                <>
                  {["inbox", "settings", "agents"].includes(area) && <Side />}
                  {area === "inbox" && route !== "rules" && route !== "files" ? (
                    <Mailbox key={route + scope + JSON.stringify(query) + focus} />
                  ) : (
                    <main className="page" key={route}>
                      <div className="paper">
                        {route === "files" ? (
                          <Attachments />
                        ) : area === "settings" ? (
                          <SettingsView />
                        ) : area === "agents" ? (
                          <AgentCenter />
                        ) : (
                          <Organizer />
                        )}
                      </div>
                    </main>
                  )}
                </>
              )}
            </div>
          )}
          {modal}
          <Toaster position="bottom-right" richColors />
        </TooltipProvider>
      </Context.Provider>
    </Theme.Provider>
  )
}
document.addEventListener("contextmenu", (e) => e.preventDefault())
const root = document.getElementById("root")
if (root) createRoot(root).render(<App />)
