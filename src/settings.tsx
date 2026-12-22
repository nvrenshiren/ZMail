import pkg from "../package.json"
import { useState } from "react"
import {
  Plus,
  Check,
  RefreshCw,
  BookOpen,
  ExternalLink,
  ArrowLeft,
  Activity,
  ShieldCheck,
  Trash2,
  Sun,
  Moon,
  Monitor,
} from "lucide-react"
import { toast } from "sonner"
import {
  Head,
  Row,
  Grid,
  Modal,
  Button,
  Line,
  Link,
  Notice,
  Pick,
  Field,
  Switch,
  Face,
  Check as Box,
  Segments,
  Textarea,
  Badge,
  AddressText,
} from "./ui"
import {
  call,
  useApp,
  report,
  newAccount,
  providers,
  provider,
  DEMO,
  acctName,
  blank,
  accountOptions,
  syncFolders,
  folders,
  size,
  stamp,
  type Account,
  type Prefs,
  type Options,
} from "./data"
const periods: [string, string][] = [1, 3, 5, 10, 15, 30, 60].map((n) => [String(n), "每 " + n + " 分钟"])
const ranges: [string, string][] = [
  ["7", "最近 7 天"],
  ["30", "最近 30 天"],
  ["90", "最近 90 天"],
  ["365", "最近一年"],
  ["0", "全部邮件"],
]
const modes: [string, string][] = [
  ["default", "跟随默认"],
  ["custom", "单独设置"],
  ["manual", "仅手动"],
]
const mode = (v: string) => modes.find(([k]) => k === v)?.[1]
const range = (v: number) => ranges.find(([k]) => k === String(v))?.[1]
const freq = (a: Account, p: Prefs) =>
  a.sync.mode === "manual"
    ? "仅手动"
    : "每 " + (a.sync.mode === "default" ? p.period : a.sync.period) + " 分钟"
const help = (provider: string) => call("help", { provider }).catch(report)
function AccountName({ a, i = 0 }: { a: Account; i?: number }) {
  return (
    <div className="row square">
      <Face name={a.name} idx={i} />
      <div>
        <b>{a.name}</b>
        <small className="copy">
          <AddressText text={a.email} />
        </small>
      </div>
    </div>
  )
}
function Toggle({
  name,
  on,
  set,
  sub,
  disabled,
}: {
  name: string
  on: boolean
  sub?: string
  set: (v: boolean) => void
  disabled?: boolean
}) {
  return (
    <Row title={name} sub={sub}>
      <Switch aria-label={name} checked={on} onCheckedChange={set} disabled={disabled} />
    </Row>
  )
}
export function Binding({ initial, renew, close }: { initial?: string; renew?: Account; close: () => void }) {
  const { s, refresh, go, sync } = useApp()
  const [a, set] = useState<Account | undefined>(renew || (initial ? newAccount(initial) : undefined)),
    [password, secret] = useState(""),
    [busy, working] = useState(false),
    [error, fail] = useState(""),
    [success, done] = useState(false)
  const [clientId, setClient] = useState(""),
    [clientSecret, setClientSecret] = useState("")
  const back = () => {
    setClient("")
    setClientSecret("")
    set(undefined)
    fail("")
    secret("")
    done(false)
  }
  const v = providers.find((v) => v.id === a?.provider)
  const info = (
    <Notice>已连接的 Agent 可读取此邮箱的邮件与附件。邮箱授权码和访问令牌不会提供给 Agent。</Notice>
  )
  if (!a || !v)
    return (
      <Modal
        title="添加邮箱"
        sub="同一平台可以添加多个账户。每个地址单独授权。"
        width={795}
        close={close}
        footer={
          <>
            <Link onClick={() => go("guide")}>查看各平台绑定教程</Link>
            <div className="grow" />
            <Line onClick={close}>取消</Line>
          </>
        }
      >
        <div className="vendorGrid">
          {providers.map((p, i) => (
            <Line key={p.id} onClick={() => set(newAccount(p.id))}>
              <Face name={p.short} idx={i} />
              <span>
                {p.name}
                <small>{p.method}</small>
              </span>
            </Line>
          ))}
        </div>
        {info}
      </Modal>
    )
  const edit = (patch: Partial<Account>) => set({ ...a, ...patch })
  const count = s.accounts.filter((x) => x.provider === v.id).length
  const save = async () => {
    if (busy) return
    const email = a.email.trim().toLowerCase()
    if (!renew && s.accounts.some((x) => x.email === email))
      return fail("此邮箱地址已绑定，仍可在该平台添加其他地址。")
    if (!email.includes("@")) return fail("请填写完整邮箱地址")
    working(true)
    fail("")
    try {
      await call("bind", {
        account: { ...a, email, name: a.name.trim() || email.split("@")[0] },
        password,
        renew: !!renew,
      })
      secret("")
      done(true)
      await refresh()
      sync(email)
    } catch (e) {
      fail(String(e))
    } finally {
      working(false)
    }
  }
  if (success)
    return (
      <Modal
        title={renew ? "重新授权成功" : "已添加邮箱"}
        close={close}
        footer={
          <>
            <Line onClick={back}>继续添加</Line>
            <Button onClick={() => go("inbox")}>进入收件箱</Button>
          </>
        }
      >
        <div className="empty">
          <ShieldCheck size={42} />
          <h2>{a.email}</h2>
          <p>
            {v.name} · 共 {count} 个账户
          </p>
        </div>
        {info}
      </Modal>
    )
  const oauthReady = !a.oauth || s.oauth.includes(a.provider)
  return (
    <Modal
      title={(renew ? "重新授权 · " : "添加") + v.name}
      sub={count ? "已绑定 " + count + " 个" + v.name + "账户。" : "邮箱凭据保存在当前系统用户的凭据库中。"}
      width={850}
      close={() => {
        if (!busy) close()
      }}
      footer={
        <>
          {!renew && (
            <Link disabled={busy} onClick={back}>
              <ArrowLeft />
              选择其他平台
            </Link>
          )}
          <div className="grow" />
          <Line disabled={busy} onClick={close}>
            取消
          </Line>
          <Button disabled={busy || !oauthReady} onClick={save}>
            {busy ? "正在验证…" : a.oauth ? "打开浏览器授权" : renew ? "验证并更新" : "验证并添加"}
          </Button>
        </>
      }
    >
      <div className="cols">
        <div className="column">
          <Field
            name="邮箱地址"
            value={a.email}
            disabled={!!renew || busy}
            set={(email) => edit({ email })}
            placeholder={v.hint.startsWith("@") ? "name" + v.hint : v.hint}
          />
          {a.provider === "outlook" && !renew && (
            <Pick
              name="账户类型"
              value={a.smtp}
              set={(smtp) => edit({ smtp })}
              items={[
                ["smtp-mail.outlook.com", "Outlook.com 个人账户"],
                ["smtp.office365.com", "Microsoft 365 工作或学校账户"],
              ]}
            />
          )}
          {a.provider === "ali" && !renew && (
            <Pick
              name="账户类型"
              value={a.imap}
              set={(imap) => edit({ imap, smtp: imap.replace("imap.", "smtp.") })}
              items={[
                ["imap.qiye.aliyun.com", "阿里企业邮箱"],
                ["imap.aliyun.com", "阿里个人邮箱"],
              ]}
            />
          )}
          {a.provider === "gmail" && !renew && (
            <Pick
              name="授权方式"
              value={a.oauth ? "oauth" : "pass"}
              set={(t) => edit({ oauth: t === "oauth" })}
              items={[
                ["oauth", "Google 授权"],
                ["pass", "应用专用密码"],
              ]}
            />
          )}
          {!a.oauth && (
            <Field
              name={
                v.id === "gmail" ? "应用专用密码" : v.method === "IMAP / SMTP" ? "授权码或专用密码" : v.method
              }
              type="password"
              autoComplete="off"
              value={password}
              disabled={busy}
              set={secret}
            />
          )}
          {a.provider === "other" &&
            (["imap", "smtp"] as const).map((k) => {
              const port = k === "imap" ? "imapPort" : "smtpPort",
                tls = k === "imap" ? "imapStartTls" : "startTls"
              return (
                <div key={k} className="server">
                  <Field
                    name={k.toUpperCase() + " 服务器"}
                    value={a[k]}
                    set={(v) => edit({ [k]: v.trim() })}
                    disabled={!!renew}
                  />
                  <Field
                    name="端口"
                    value={String(a[port] || "")}
                    set={(n) => edit({ [port]: Number(n) || 0 })}
                    disabled={!!renew}
                  />
                  <Pick
                    name="加密"
                    disabled={!!renew}
                    items={[
                      ["tls", "TLS"],
                      ["start", "STARTTLS"],
                    ]}
                    value={a[tls] ? "start" : "tls"}
                    set={(v) => edit({ [tls]: v === "start" })}
                  />
                </div>
              )
            })}
          {!renew && (
            <div className="cols">
              <Field
                name="账户名称"
                placeholder="如 工作邮箱"
                value={a.name}
                set={(name) => edit({ name })}
              />
              <Pick
                name="首次同步"
                items={ranges}
                value={String(a.sync.days)}
                set={(n) => edit({ sync: { ...a.sync, days: +n } })}
              />
            </div>
          )}
          {!oauthReady && (
            <Notice warn>
              需先配置 {a.provider === "gmail" ? "Google" : "Microsoft"} 桌面客户端 ID。
              {a.provider === "gmail" ? "也可改用应用专用密码。" : "请查看项目说明中的 OAuth 配置。"}
            </Notice>
          )}
          {error && <Notice warn>{error}</Notice>}
        </div>
        <div className="column">
          <div className="guide">
            <b className="row">
              <BookOpen size={17} />
              {v.name}绑定指南
            </b>
            <ol>
              <li>{v.step1}</li>
              <li>{v.step2}</li>
            </ol>
            {v.url && (
              <Link onClick={() => help(v.id)}>
                打开平台教程
                <ExternalLink />
              </Link>
            )}
          </div>
          {a.oauth && !oauthReady && (
            <>
              <Field name="OAuth 桌面客户端 ID" value={clientId} set={setClient} autoComplete="off" />
              {a.provider === "gmail" && (
                <Field
                  name="客户端密钥（如需）"
                  type="password"
                  value={clientSecret}
                  set={setClientSecret}
                  autoComplete="off"
                />
              )}
              <Line
                disabled={!clientId.trim() || busy}
                onClick={async () => {
                  try {
                    await call("configureClient", {
                      provider: a.provider,
                      id: clientId.trim(),
                      secret: clientSecret.trim(),
                    })
                    setClient("")
                    setClientSecret("")
                    await refresh()
                    toast.success("客户端配置已保存至系统凭据库")
                  } catch (e) {
                    fail(String(e))
                  }
                }}
              >
                保存授权配置
              </Line>
              <small>请填写自有应用的桌面授权配置。此配置由当前系统用户的同平台邮箱共享。</small>
            </>
          )}
          {info}
        </div>
      </div>
    </Modal>
  )
}
export function SyncEdit({ account: a, close }: { account: Account; close: () => void }) {
  const { s, act } = useApp()
  const [p, set] = useState(a.sync)
  const manual = p.mode === "manual"
  return (
    <Modal
      title={"同步设置 · " + a.name}
      sub={provider(a.provider) + "　·　" + a.email}
      width={645}
      close={close}
      footer={
        <>
          <Link onClick={() => set({ ...p, mode: "default" })}>恢复默认频率</Link>
          <div className="grow" />
          <Line onClick={close}>取消</Line>
          <Button
            disabled={!p.folders.length}
            onClick={async () => {
              if (await act("update", { account: { ...a, sync: p } }, "已保存邮箱同步设置")) close()
            }}
          >
            <Check />
            保存设置
          </Button>
        </>
      }
    >
      <div className="cols">
        <Pick name="同步方式" value={p.mode} items={modes} set={(mode) => set({ ...p, mode })} />
        <Pick
          name="检查频率"
          disabled={p.mode !== "custom"}
          items={manual ? [["0", "不自动检查"]] : periods}
          value={manual ? "0" : String(p.mode === "default" ? s.prefs.period : p.period)}
          set={(v) => set({ ...p, period: +v })}
        />
        <Pick
          name="历史邮件范围"
          value={String(p.days)}
          items={ranges}
          set={(v) => set({ ...p, days: +v })}
        />
        <Pick
          name="附件"
          value={p.files}
          items={[
            ["demand", "按需缓存"],
            ["small", "自动缓存 5 MB 以内"],
            ["all", "自动缓存全部"],
          ]}
          set={(files) => set({ ...p, files })}
        />
      </div>
      <Toggle
        name="由服务商保存已发送邮件"
        sub="开启时只匹配服务器的发件副本。关闭时若未找到匹配副本，ZMail 会补存一份。"
        on={!!p.serverSent}
        set={(serverSent) => set({ ...p, serverSent })}
      />
      <h3>同步文件夹</h3>
      <div className="folderPicks">
        {syncFolders.map((f) => (
          <Box
            key={f}
            on={p.folders.includes(f)}
            name={folders[f]}
            set={(v) => set({ ...p, folders: v ? [...p.folders, f] : p.folders.filter((x) => x !== f) })}
          />
        ))}
      </div>
      <Notice warn={!p.folders.length}>
        {!p.folders.length
          ? "请至少选择一个文件夹。"
          : !s.prefs.enabled
            ? "自动同步已暂停。"
            : manual
              ? "仅手动更新此邮箱。"
              : "此邮箱将" + freq({ ...a, sync: p }, s.prefs) + "检查一次新邮件。"}
        同步时会将已读、星标、移动及已启用的草稿和发件副本写回服务器。缩小范围不会清理已有邮件。
        {["inbox", "archive", "trash"].some((f) => !p.folders.includes(f)) &&
          "如需同步其他客户端的归档、删除与恢复，请同时选中收件箱、已归档和已删除。"}
      </Notice>
    </Modal>
  )
}
function Sync() {
  const { s, route, go, save, editSync, sync, active, bind, act } = useApp()
  const [keep, choose] = useState("")
  const [p, edit] = useState(s.prefs),
    [issue, show] = useState<Account>()
  const tabs = (
    <Segments
      value={route}
      onChange={go}
      items={[
        ["autosync", "全局默认"],
        ["syncAccounts", "按账户设置"],
        ["sync", "同步状态"],
      ]}
    />
  )
  if (route === "sync")
    return (
      <>
        <Head name="同步状态" sub="查看上次同步、下次检查时间和需要处理的异常。">
          <Button onClick={() => sync()} disabled={!!active.length}>
            <RefreshCw />
            全部同步
          </Button>
        </Head>
        {tabs}
        <Grid
          head={["账户", "状态", "上次同步", "下次检查", "操作", ""]}
          rows={s.accounts.map((a, i) => [
            <AccountName key={a.email} a={a} i={i} />,
            <Badge key={a.email + "-state"} className={a.error ? "tone4" : "tone0"}>
              {active.includes(a.email)
                ? "同步中"
                : a.error
                  ? "同步失败"
                  : s.changes.some((x) => x.account === a.email && x.issue)
                    ? "待处理"
                    : s.changes.some((x) => x.account === a.email)
                      ? "等待回写"
                      : a.synced
                        ? "已完成"
                        : "待同步"}
            </Badge>,
            stamp(a.synced),
            a.email === DEMO
              ? "示例"
              : !s.prefs.enabled
                ? "已暂停"
                : a.sync.mode === "manual"
                  ? "仅手动"
                  : a.nextAt
                    ? stamp(a.nextAt)
                    : a.error
                      ? "等待处理"
                      : "即将检查",
            <Link
              key={a.email + "-sync"}
              disabled={active.includes(a.email)}
              onClick={() => (a.error ? show(a) : sync(a.email))}
            >
              {a.error ? "查看并重试" : "立即同步"}
            </Link>,
            <Link key={a.email + "-configure"} onClick={() => editSync(a)}>
              设置
            </Link>,
          ])}
        />
        {!!s.changes.length && (
          <>
            <h3 className="bigTitle">待回写的邮件</h3>
            <Grid
              head={["邮箱", "邮件", "状态", "操作"]}
              rows={s.changes.map((c) => [
                acctName(s, c.account),
                c.subject || "（无主题）",
                c.issue || "等待下次同步",
                <div key={c.id} className="row">
                  <Link disabled={active.includes(c.account)} onClick={() => sync(c.account)}>
                    立即同步
                  </Link>
                  {c.issue && <Link onClick={() => choose(c.id)}>仅保留本地副本</Link>}
                </div>,
              ])}
            />
          </>
        )}
        {keep && (
          <Modal
            title="停止回写这封邮件？"
            close={() => choose("")}
            footer={
              <>
                <Line onClick={() => choose("")}>取消</Line>
                <Button
                  onClick={async () => {
                    if (await act("keepLocal", { id: keep }, "已保留本地副本")) choose("")
                  }}
                >
                  停止回写
                </Button>
              </>
            }
          >
            ZMail 将保留本机正文和已缓存的附件。未缓存的附件可能无法取回。已提交到服务器的更改不会撤销。
          </Modal>
        )}
        <h3 className="bigTitle">同步记录</h3>
        <Grid
          head={["时间", "账户", "结果"]}
          rows={s.audit
            .filter((x) => x.actor === "ZMail" && ["同步完成", "同步失败"].includes(x.action))
            .map((x) => [stamp(x.time), acctName(s, x.account), x.target])}
        />
        {issue && (
          <Modal
            title="同步失败"
            sub={issue.email}
            close={() => show(undefined)}
            footer={
              <>
                <Link
                  onClick={() => {
                    show(undefined)
                    bind(issue.provider, issue)
                  }}
                >
                  重新授权
                </Link>
                <div className="grow" />
                <Line onClick={() => show(undefined)}>稍后处理</Line>
                <Button
                  onClick={() => {
                    sync(issue.email)
                    show(undefined)
                  }}
                >
                  立即重试
                </Button>
              </>
            }
          >
            <Notice warn>{issue.error}</Notice>
            <Row title="上次成功同步">{stamp(issue.synced)}</Row>
            <Row title="下次重试">{issue.nextAt ? stamp(issue.nextAt) : "等待手动操作"}</Row>
          </Modal>
        )}
      </>
    )
  if (route === "syncAccounts")
    return (
      <>
        <Head name="自动同步" sub="同一平台的每个邮箱可以分别设置。">
          <Line onClick={() => go("sync")}>
            <Activity />
            查看同步状态
          </Line>
        </Head>
        {tabs}
        <div className="master">
          <Row
            title={s.prefs.enabled ? "默认频率　每 " + s.prefs.period + " 分钟" : "自动同步已暂停"}
            sub="新账户默认跟随全局设置。"
          >
            <Link onClick={() => go("autosync")}>修改全局设置</Link>
          </Row>
        </div>
        <Grid
          head={["邮箱账户", "平台", "同步方式", "检查频率", "历史范围", "操作"]}
          rows={s.accounts.map((a, i) => [
            <AccountName key={a.email} a={a} i={i} />,
            provider(a.provider),
            <Badge
              key={a.email + "-state"}
              className={a.sync.mode === "default" ? "tone0" : a.sync.mode === "manual" ? "tone2" : "tone1"}
            >
              {mode(a.sync.mode)}
            </Badge>,
            !s.prefs.enabled ? "已暂停" : freq(a, s.prefs),
            range(a.sync.days),
            <Link key={a.email + "-configure"} onClick={() => editSync(a)}>
              配置
            </Link>,
          ])}
        />
        <Notice>选择「仅手动」后，该邮箱不会在启动或网络恢复时自动收信。可在同步状态页手动更新。</Notice>
      </>
    )
  return (
    <>
      <Head name="自动同步" sub="新邮箱默认使用以下设置。已单独配置的邮箱保留自己的同步频率。">
        <Button
          onClick={async () => {
            if (await save(p)) toast.success("已保存全局设置")
          }}
        >
          <Check />
          保存设置
        </Button>
      </Head>
      {tabs}
      <div className="master">
        <Toggle
          name="启用自动同步"
          sub="关闭后，所有账户暂停自动收取邮件，仍可手动同步。"
          on={p.enabled}
          set={(enabled) => edit({ ...p, enabled })}
        />
      </div>
      <div className="panel">
        <Row title="默认同步频率" sub="仅应用于选择「跟随默认」的邮箱。">
          <Pick
            inline
            name="默认同步频率"
            disabled={!p.enabled}
            value={String(p.period)}
            items={periods}
            set={(v) => edit({ ...p, period: +v })}
          />
        </Row>
        <Toggle
          name="启动 ZMail 时立即同步"
          on={p.startup}
          disabled={!p.enabled}
          set={(startup) => edit({ ...p, startup })}
        />
        <Toggle
          name="最小化到托盘后继续同步"
          sub="完全退出 ZMail 后停止同步。"
          on={p.tray}
          disabled={!p.enabled}
          set={(tray) => edit({ ...p, tray })}
        />
        <Toggle
          name="网络恢复后立即同步"
          on={p.reconnect}
          disabled={!p.enabled}
          set={(reconnect) => edit({ ...p, reconnect })}
        />
        <Row title="连接失败后自动重试" sub="间隔依次为 1、5、15 分钟。授权失效时需重新授权。">
          <Pick
            inline
            name="自动重试"
            disabled={!p.enabled}
            items={[
              ["0", "不重试"],
              ["1", "最多 1 次"],
              ["2", "最多 2 次"],
              ["3", "最多 3 次"],
            ]}
            value={String(p.retry)}
            set={(v) => edit({ ...p, retry: +v })}
          />
        </Row>
      </div>
      <Row
        title={
          <small>
            当前有 {s.accounts.filter((x) => x.sync.mode === "default").length} 个账户跟随默认频率。
          </small>
        }
      >
        <Link onClick={() => go("syncAccounts")}>分别配置邮箱</Link>
      </Row>
      <Notice>
        暂停同步不会撤销 Agent 对已同步数据的读取权限。
        <Link onClick={() => go("agents")}>管理 Agent 授权</Link>
      </Notice>
    </>
  )
}
function Diagnostics({ a, edit, write }: { a: Account; edit: (a: Account) => void; write: () => void }) {
  const [result, set] = useState<{
    imap: string
    smtp: string
    folders: Record<string, string>
    names: Record<string, string>
  }>()
  const [working, busy] = useState(false)
  async function check() {
    busy(true)
    try {
      set(await call<NonNullable<typeof result>>("diagnose", { email: a.email }))
    } catch (e) {
      report(e)
    } finally {
      busy(false)
    }
  }
  return (
    <>
      <Row title="收发检查" sub="检查收发服务和服务器目录，不发信。">
        <Line disabled={working} onClick={check}>
          {working ? "检查中…" : "检查连接"}
        </Line>
        <Link disabled={working} onClick={write}>
          写一封自测邮件
        </Link>
      </Row>
      {result && (
        <>
          <Row title="IMAP">{result.imap}</Row>
          <Row title="SMTP">{result.smtp}</Row>
          {!!Object.keys(result.names).length && (
            <div className="column">
              <h3>服务器文件夹</h3>
              {syncFolders.slice(1).map((kind) => {
                const auto = result.folders[kind]
                const canCreate =
                  kind === "archive" && a.provider !== "gmail" && a.sync.folders.includes(kind)
                const name = auto ? result.names[auto] || auto : canCreate ? "首次归档时尝试创建" : "未识别"
                return a.provider === "gmail" ? (
                  <Row key={kind} title={folders[kind]}>
                    {name}
                  </Row>
                ) : (
                  <Pick
                    key={kind}
                    name={folders[kind]}
                    value={a.sync.mapping?.[kind] || ""}
                    items={[
                      ["", "自动匹配" + (a.sync.mapping?.[kind] ? "" : " · " + name)],
                      ...Object.entries(result.names).filter(([k]) => k.toUpperCase() !== "INBOX"),
                    ]}
                    set={(v) => {
                      const mapping = { ...a.sync.mapping }
                      if (v) mapping[kind] = v
                      else delete mapping[kind]
                      edit({ ...a, sync: { ...a.sync, mapping } })
                    }}
                  />
                )
              })}
              <small>请核对用途后保存。移动或清理旧草稿时会使用对应目录。</small>
            </div>
          )}
        </>
      )}
    </>
  )
}
function Accounts() {
  const { s, go, bind, options, editSync, act, compose } = useApp()
  const [a, set] = useState<Account>(),
    [remove, confirm] = useState(false)
  const close = () => {
    set(undefined)
    confirm(false)
  }
  return (
    <>
      <Head name="邮箱账户" sub={"已连接 " + s.accounts.length + " 个账户，统一收取邮件。"}>
        <Line onClick={() => go("syncAccounts")}>
          <RefreshCw />
          自动同步
        </Line>
        <Button onClick={() => bind()}>
          <Plus />
          添加邮箱
        </Button>
      </Head>
      <Grid
        head={["账户", "平台", "状态", "上次同步", ""]}
        rows={s.accounts.map((a, i) => [
          <AccountName key={a.email} a={a} i={i} />,
          provider(a.provider),
          <Badge key={a.email + "-state"} className={a.error ? "tone4" : "tone0"}>
            {a.error ? "需处理" : a.email === DEMO ? "示例" : "已连接"}
          </Badge>,
          stamp(a.synced),
          <Link key={a.email + "-edit"} onClick={() => set(a)}>
            管理
          </Link>,
        ])}
      />
      <h3 className="bigTitle">发件偏好</h3>
      <div className="panel">
        <Row title="默认发件邮箱" sub="新建邮件时优先使用此地址。">
          <Pick
            inline
            name="默认发件邮箱"
            value={
              s.accounts.some((a) => a.email === s.prefs.options.sender) ? s.prefs.options.sender || "" : ""
            }
            items={[["", "自动选择"], ...accountOptions(s)]}
            set={(sender) => options({ sender })}
          />
        </Row>
        <Toggle
          name="回复时沿用收件账户"
          sub="优先使用收到原邮件的地址回复。"
          on={s.prefs.options.reply !== false}
          set={(reply) => options({ reply })}
        />
      </div>
      <Row title="同一平台可重复添加不同地址。">
        <Link onClick={() => go("guide")}>查看各平台绑定教程</Link>
      </Row>
      <Notice>
        已连接的 Agent 可以读取所有已绑定邮箱的同步数据，包括后续新增的账户。
        <Link onClick={() => go("agents")}>前往 Agent 中心</Link>
      </Notice>
      {a &&
        (remove ? (
          <Modal
            title="移除邮箱账户"
            sub={a.email}
            close={close}
            footer={
              <>
                <Line onClick={close}>取消</Line>
                <Button
                  variant="destructive"
                  onClick={async () => {
                    if (await act("remove", { email: a.email })) close()
                  }}
                >
                  确认移除
                </Button>
              </>
            }
          >
            <Notice warn>
              将删除此账户的本地邮件、附件、草稿、定时任务和访问记录，服务器上的邮件不受影响。
            </Notice>
          </Modal>
        ) : (
          <Modal
            title="账户详情"
            sub={a.email}
            close={close}
            footer={
              <>
                <Link onClick={() => confirm(true)}>
                  <Trash2 />
                  移除账户
                </Link>
                <div className="grow" />
                <Line onClick={close}>取消</Line>
                <Button
                  onClick={async () => {
                    if (await act("update", { account: a })) close()
                  }}
                >
                  保存设置
                </Button>
              </>
            }
          >
            <Field name="账户名称" value={a.name} set={(name) => set({ ...a, name })} />
            <div className="panel">
              <Row title="邮箱平台">{provider(a.provider)}</Row>
              <Row title="自动同步" sub={freq(a, s.prefs) + "　/　" + range(a.sync.days)}>
                <Link
                  onClick={() => {
                    close()
                    editSync(a)
                  }}
                >
                  同步设置
                </Link>
              </Row>
              {a.email !== DEMO && (
                <>
                  <Diagnostics
                    key={a.email}
                    a={a}
                    edit={set}
                    write={() => {
                      const draft = blank(a.email, a.email)
                      draft.subject = "ZMail 收发检查 " + crypto.randomUUID().slice(0, 8)
                      draft.body =
                        "这是由本人发往当前邮箱的收发验证邮件。收到后可在 ZMail 和网页邮箱之间对照已读和星标状态。"
                      close()
                      compose("写邮件", draft)
                    }}
                  />
                  <Row title="收件服务器">
                    {a.imap}:{a.imapPort}
                  </Row>
                  <Row title="发件服务器">
                    {a.smtp}:{a.smtpPort}
                  </Row>
                  <Row title="授权方式" sub={a.oauth ? "OAuth 2.0" : "系统凭据库"}>
                    <Link
                      onClick={() => {
                        close()
                        bind(a.provider, a)
                      }}
                    >
                      重新授权
                    </Link>
                  </Row>
                </>
              )}
            </div>
            {a.error && <Notice warn>{a.error}</Notice>}
          </Modal>
        ))}
    </>
  )
}
function Signature() {
  const { s, act, options } = useApp()
  const [a, set] = useState(s.accounts[0])
  const [names, rename] = useState(s.prefs.options.signatures || {})
  return a ? (
    <>
      <Head name="邮件签名" sub="各邮箱可以使用不同的签名。">
        <Button
          onClick={async () => {
            if (await act("update", { account: a }))
              (await options({
                signatures: { ...s.prefs.options.signatures, [a.email]: names[a.email] || "默认签名" },
              })) && toast.success("已保存签名")
          }}
        >
          保存签名
        </Button>
      </Head>
      <div className="column">
        <Pick
          name="发件账户"
          value={a.email}
          set={(email) => set(s.accounts.find((x) => x.email === email) ?? a)}
          items={accountOptions(s)}
        />
        <Field
          name="签名名称"
          value={names[a.email] ?? "默认签名"}
          set={(v) => rename({ ...names, [a.email]: v })}
        />
        <Textarea
          rows={7}
          aria-label="签名内容"
          value={a.signature}
          placeholder="输入签名"
          onChange={(e) => set({ ...a, signature: e.target.value })}
        />
        <h3>预览</h3>
        <div className="guide signature">{a.signature || "暂无签名"}</div>
      </div>
      <div className="panel">
        <Toggle name="新建邮件时添加" on={s.prefs.options.sign !== false} set={(sign) => options({ sign })} />
        <Toggle
          name="回复与转发时添加"
          on={!!s.prefs.options.replySign}
          set={(replySign) => options({ replySign })}
        />
      </div>
    </>
  ) : (
    <p>请先添加邮箱</p>
  )
}
export function SettingsView() {
  const { s, route, go, options, bind, act } = useApp()
  const [clearing, confirmClear] = useState(false)
  const o = s.prefs.options
  const sw = (name: string, k: keyof Options, def = true) => (
    <Toggle name={name} on={Boolean(o[k] ?? def)} set={(v) => options({ [k]: v })} />
  )
  switch (route) {
    case "accounts":
      return <Accounts />
    case "signature":
      return <Signature />
    case "autosync":
    case "syncAccounts":
    case "sync":
      return <Sync />
    case "guide":
      return (
        <>
          <Head name="邮箱绑定教程" sub="选择平台查看授权方法。外部教程会在浏览器中打开。">
            <Line onClick={() => bind()}>返回添加邮箱</Line>
          </Head>
          <div className="panel">
            {providers.map((v, i) => (
              <Row
                key={v.id}
                title={
                  <div className="row">
                    <Face name={v.short} idx={i} />
                    <div>
                      {v.name}
                      <small>{v.method}</small>
                    </div>
                  </div>
                }
              >
                {v.url && (
                  <Link onClick={() => help(v.id)}>
                    平台帮助
                    <ExternalLink />
                  </Link>
                )}
                <Line onClick={() => bind(v.id)}>添加</Line>
              </Row>
            ))}
          </div>
          <Notice>其他邮箱请向服务商确认 IMAP 和 SMTP 服务器、端口和加密方式。</Notice>
        </>
      )
    case "general":
      return (
        <>
          <Head name="通用设置" sub="调整 ZMail 的外观和阅读方式。" />
          <h3>外观</h3>
          <div className="vendorGrid themes">
            {(
              [
                ["light", "浅色", Sun],
                ["dark", "深色", Moon],
                ["system", "跟随系统", Monitor],
              ] as const
            ).map(([v, t, I]) => (
              <Line
                key={v}
                className={(o.theme || "light") === v ? "on" : ""}
                onClick={() => options({ theme: v })}
              >
                <I />
                {t}
                {(o.theme || "light") === v && <Check />}
              </Line>
            ))}
          </div>
          <div className="panel">
            {sw("紧凑邮件列表", "compact", false)}
            <Row title="邮件正文字号">
              <Pick
                name="字号"
                inline
                value={o.font || "16"}
                items={[
                  ["14", "小"],
                  ["16", "标准"],
                  ["18", "较大"],
                  ["21", "大"],
                ]}
                set={(font) => options({ font })}
              />
            </Row>
            {sw("停留 3 秒后自动标记已读", "read")}
            {sw("自动保存写信草稿", "autoDraft")}
            {sw("优先显示纯文本正文", "plain", false)}
            {sw("减少动画效果", "reduce", false)}
            {sw("关闭窗口时最小化到托盘", "closeToTray")}
          </div>
        </>
      )
    case "notify":
      return (
        <>
          <Head name="通知偏好" sub="应用在前台时在窗口内提醒，转到后台后使用系统通知。" />
          <div className="panel">
            {sw("新邮件提醒", "notify")}
            {sw("在提醒中显示邮箱地址", "preview")}
            {sw("同步失败提醒", "notifyError")}
            {sw("Agent 发件审批", "notifyAgent")}
            {sw("日程与待办提醒", "notifyTasks")}
            {sw("播放系统通知声音", "sound")}
            {sw("免打扰（22:00 至次日 08:00）", "quiet", false)}
          </div>
        </>
      )
    case "privacy":
      return (
        <>
          <Head name="隐私与安全" />
          <Notice>
            Agent 可读取所有已绑定账户的邮件和附件。请只向可信客户端授予访问权限。
            <Link onClick={() => go("agents")}>管理连接</Link>
          </Notice>
          <div className="panel">
            <Row title="邮箱凭据">系统凭据库</Row>
            <Row title="邮件和附件缓存">本地 SQLite，未加密</Row>
            <Row title="邮件显示">过滤活动内容，阻止加载远程图片</Row>
            {sw("隐藏系统通知中的邮箱和日程内容", "hideNotice")}
            <Row title="Agent 正文格式">仅纯文本</Row>
            <Row title="Agent 发信前确认">始终开启</Row>
            <Row title="OAuth 应用配置" sub="保存在系统凭据库，环境变量优先">
              绑定邮箱时配置
            </Row>
            <Row title="Agent 访问记录">
              <Link onClick={() => go("log")}>查看日志</Link>
            </Row>
          </div>
        </>
      )
    case "storage":
      return (
        <>
          <Head name="存储管理" sub={"本地邮件库共 " + size(s.storage[2])} />
          <div className="panel">
            <Row title="邮件正文">{size(s.storage[0])}</Row>
            <Row title="附件缓存">
              {size(s.storage[1])}
              <Link onClick={() => go("files")}>查看附件</Link>
            </Row>
            <Row title="附件缓存期限" sub="启动时清理到期的服务器附件缓存。保留本地附件和待同步项目。">
              <Pick
                name="缓存期限"
                inline
                value={String(o.retention || 0)}
                set={(n) => options({ retention: Number(n) })}
                items={[
                  ["30", "30 天"],
                  ["90", "90 天"],
                  ["0", "永久"],
                ]}
              />
            </Row>
            <Row title="全文搜索索引">
              <Line onClick={() => act("rebuild", {}, "索引已重建")}>重建索引</Line>
            </Row>
            <Row title="按账户配置附件缓存">
              <Link onClick={() => go("syncAccounts")}>同步设置</Link>
            </Row>
            <Row title="清理收件缓存" sub="仅释放可从邮件服务器重新获取的本地附件内容。">
              <Line onClick={() => confirmClear(true)}>清理附件缓存</Line>
            </Row>
          </div>
          {clearing && (
            <Modal
              title="清理本地附件缓存"
              close={() => confirmClear(false)}
              footer={
                <>
                  <Line onClick={() => confirmClear(false)}>取消</Line>
                  <Button
                    onClick={async () => {
                      if (await act("clearCache", {}, "已清理缓存")) confirmClear(false)
                    }}
                  >
                    确认清理
                  </Button>
                </>
              }
            >
              <Notice warn>
                保留附件索引、本地草稿和发件记录。如果邮件已从服务器删除，清理后可能无法再次下载，请先备份重要附件。
              </Notice>
            </Modal>
          )}
        </>
      )
    case "keys":
      return (
        <>
          <Head name="快捷键" />
          <Grid
            head={["操作", "组合键"]}
            rows={[
              ["搜索邮件", "Ctrl + K"],
              ["写邮件", "Ctrl + N"],
              ["回复 / 全部回复", "Ctrl + R / Ctrl + Shift + R"],
              ["转发", "Ctrl + F"],
              ["保存草稿", "Ctrl + S"],
              ["上一封 / 下一封", "↑ / ↓"],
              ["返回收件箱或关闭弹窗", "Esc"],
              ["切换控件", "Tab / Shift + Tab"],
              ["选择列表项", "↑ / ↓"],
              ["确认", "Enter"],
            ]}
          />
        </>
      )
    default:
      return (
        <>
          <Head name="关于 ZMail" />
          <div className="empty">
            <i className="mark" />
            <h2>ZMail</h2>
            <span className="copy">{pkg.version} · 逐科 / whzhuke</span>
            <small>Rust · Tauri · shadcn/ui</small>
            <div className="row">
              <Link onClick={() => go("guide")}>邮箱绑定教程</Link>
              <Link onClick={() => go("agents")}>MCP 配置</Link>
              <Link onClick={() => go("privacy")}>隐私与安全</Link>
            </div>
            <Line onClick={() => call("exit")}>退出 ZMail</Line>
          </div>
        </>
      )
  }
}
