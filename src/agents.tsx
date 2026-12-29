import { useState } from "react"
import { Plus, Bot, ShieldCheck, Copy, Search, PenLine, Check, ArrowLeft, Mail } from "lucide-react"
import { toast } from "sonner"
import { mcpConfig } from "./mcpConfig"
import {
  Head,
  Row,
  Grid,
  Modal,
  Button,
  Line,
  Link,
  Field,
  Notice,
  Pick,
  Segments,
  Check as Box,
  Face,
  Badge,
  Ghost,
  Pager,
  AddressText,
} from "./ui"
import {
  call,
  report,
  stamp,
  useApp,
  useLoad,
  acctName,
  type Mail as Letter,
  type Page,
  type Agent,
  type Draft,
} from "./data"
const tools = [
  ["list_accounts", "列出当前全部邮箱、平台、同步时间和文件夹"],
  ["search_mail", "跨邮箱搜索邮件、标签、状态与附件信息"],
  ["read_mail", "按 ID 获取完整文本、发件人和收件人"],
  ["list_attachments", "按账户、类型和关键词列出附件"],
  ["read_attachment", "按邮件 ID 与附件序号取得文件内容"],
  ["list_questions", "读取发给当前连接的待答问题"],
  ["answer_question", "回复问题，可附带相关邮件链接"],
  ["propose_draft", "仅限已获拟稿权限的连接。发送前需桌面审批"],
]
function Access() {
  const { s, go } = useApp()
  return (
    <div className="panel access">
      <Row
        title={<b>全部 {s.accounts.length} 个邮箱 · 自动纳入新账户</b>}
        sub="可跨账户读取已同步的邮件和附件。发信申请需人工审批。"
      >
        <Line onClick={() => go("tools")}>
          <ShieldCheck />
          查看权限范围
        </Line>
      </Row>
      <div className="row wrap">
        {s.accounts.map((a, i) => (
          <div className="row" key={a.email}>
            <Face name={a.name} idx={i} />
            <div>
              {a.name}
              <small>
                <AddressText text={a.email} />
              </small>
            </div>
          </div>
        ))}
      </div>
    </div>
  )
}
const clients: [string, string][] = [
  ["json", "通用 JSON（含 Claude Code）"],
  ["codex", "Codex"],
]
const httpUnavailable =
  "无法确认本机 MCP 服务，可能已启动独立服务或端口被占用。请检查后重启 ZMail。已有授权仍可撤销。"

function Grant({ close }: { close: () => void }) {
  const { s, refresh } = useApp()
  const [name, edit] = useState(""),
    [draft, mode] = useState(false),
    [ok, check] = useState(false),
    [client, choose] = useState("json"),
    [token, show] = useState(""),
    [working, busy] = useState(false)
  const preview = mcpConfig(client, s.mcpUrl)
  const grant = async () => {
    if (!preview) return
    busy(true)
    try {
      show(await call<string>("grant", { name, draft }))
      await refresh()
    } catch (e) {
      report(e)
    } finally {
      busy(false)
    }
  }
  if (token) {
    return (
      <Modal
        title="MCP 接入配置"
        sub={name + "　·　" + (draft ? "读取与拟稿" : "只读")}
        close={close}
        width={690}
        footer={
          <>
            <Line onClick={close}>完成</Line>
            <Button
              disabled={!preview}
              onClick={async () => {
                const config = mcpConfig(client, s.mcpUrl, token)
                if (!config) return
                try {
                  await navigator.clipboard.writeText(config)
                  toast.success("配置已复制，请妥善保管并及时清空剪贴板")
                } catch {
                  report("无法写入剪贴板，请检查剪贴板权限")
                }
              }}
            >
              <Copy />
              复制完整配置
            </Button>
          </>
        }
      >
        <Segments value={client} items={clients} onChange={choose} />
        {preview ? <pre>{preview}</pre> : <Notice warn>{httpUnavailable}</Notice>}
        <Notice warn>
          完整配置包含专属令牌，只能在本次窗口复制。请勿分享、提交至代码库或粘贴到聊天中。丢失后请撤销并重新创建。
        </Notice>
      </Modal>
    )
  }
  return (
    <Modal
      title="连接 Agent"
      width={610}
      close={close}
      footer={
        <>
          <Line onClick={close}>取消</Line>
          <Button disabled={!name.trim() || !ok || working || !preview} onClick={grant}>
            生成接入配置
          </Button>
        </>
      }
    >
      <Field name="连接名称" value={name} set={edit} placeholder="如 项目助理" />
      <Pick name="客户端" value={client} set={choose} items={clients} disabled={working} />
      {!preview && <Notice warn>{httpUnavailable}</Notice>}
      <Notice>
        <b>全部邮箱 · 包含后续新增账户</b>
        <br />
        连接可读取邮件正文、附件、草稿和已删除邮件。系统凭据不会提供给 Agent。
      </Notice>
      <h3>操作权限</h3>
      <div className="cols">
        <Line className={!draft ? "on" : ""} onClick={() => mode(false)}>
          只读 {!draft && <Check />}
        </Line>
        <Line className={draft ? "on" : ""} onClick={() => mode(true)}>
          读取与拟稿 {draft && <Check />}
        </Line>
      </div>
      <Box name="我了解此连接将读取当前和未来添加的全部邮箱。" on={ok} set={check} />
    </Modal>
  )
}
function Review() {
  const { s, revision, route, openMail, compose, change, act } = useApp()
  const [offset, move] = useState(0),
    [id, pick] = useState(""),
    [review, confirm] = useState(""),
    [why, reason] = useState(""),
    [busy, setBusy] = useState(false)
  const page = useLoad<Page<Letter>>("list", { query: { folder: route, offset } }, revision)
  const selected = page?.items.find((m) => m.id === id) ?? page?.items[0]
  const m = useLoad<Letter>("read", { id: selected?.id }, revision, !!selected)
  const d: Draft | undefined = m
    ? {
        id: m.id,
        account: m.account,
        subject: m.subject,
        to: m.to,
        cc: m.cc,
        bcc: m.bcc,
        files: m.files,
        body: m.body,
        when: 0,
      }
    : undefined
  const close = () => {
    reason("")
    confirm("")
  }
  async function submit() {
    if (!m || busy || (review !== m.id && review !== "reject:" + m.id)) return
    setBusy(true)
    if (review === m.id)
      await act(
        "submit",
        { mode: "approve", draft: d },
        m.account === "demo@zmail.example" ? "已批准，仅存入示例邮箱" : "已批准并发送",
      )
    else await change([m.id], "reject", why)
    setBusy(false)
    close()
    pick("")
  }
  return (
    <>
      <Head
        name={route === "pending" ? "发信审批" : "审批记录"}
        sub="Agent 只能提交拟稿。请核对发件身份、收件人和正文后再决定。"
      />
      {route === "history" ? (
        <Grid
          head={["Agent", "邮件", "发件邮箱", "时间", "结果"]}
          rows={(page?.items || []).map((v) => [
            v.agent,
            <Link key={v.id} onClick={() => openMail(v.id)}>
              {v.subject}
            </Link>,
            v.account,
            stamp(v.time),
            v.folder === "rejected"
              ? "已拒绝"
              : v.folder === "sent"
                ? "已发送"
                : v.folder === "failed"
                  ? "发送异常"
                  : v.folder,
          ])}
        />
      ) : m && d ? (
        <div className="approvals">
          <div>
            {page?.items.map((x) => (
              <Line key={x.id} className={m.id === x.id ? "on" : ""} onClick={() => pick(x.id)}>
                <b>{x.agent}</b>
                <small className="truncate">{x.subject}</small>
                <small>{stamp(x.time)}</small>
              </Line>
            ))}
          </div>
          <div className="panel reviewCard">
            <div className="row">
              <Bot />
              <b>{m.agent}</b>
              <div className="grow" />
              <Badge>待审批</Badge>
            </div>
            <h2>{m.subject}</h2>
            <div className="copy">
              发件人　{acctName(s, m.account)} · {m.account}
              <br />
              收件人　{m.to}
              {m.cc && <p>抄送　{m.cc}</p>}
              {m.bcc && <p>密送　{m.bcc}</p>}
            </div>
            <article>{m.body}</article>
            <div className="row wrap">
              <Line onClick={() => confirm("reject:" + m.id)}>拒绝</Line>
              <div className="grow" />
              <Line onClick={() => compose("修改 Agent 拟稿", d)}>
                <PenLine />
                修改拟稿
              </Line>
              <Button onClick={() => confirm(m.id)}>批准发送</Button>
            </div>
          </div>
        </div>
      ) : (
        <div className="empty">
          <Check size={38} />
          暂无待审批的邮件
        </div>
      )}
      {page && page.total > 40 && <Pager total={page.total} offset={offset} set={move} />}
      {review && m && (
        <Modal
          title={review === m.id ? "确认批准发送" : "拒绝申请"}
          close={close}
          footer={
            <>
              <Line onClick={close}>取消</Line>
              <Button disabled={busy} onClick={submit}>
                {review === m.id ? "确认发送" : "确认拒绝"}
              </Button>
            </>
          }
        >
          {review === m.id ? (
            <Notice warn>
              将从 {m.account} 发送「{m.subject}」至 {m.to}。{m.cc && "抄送 " + m.cc}
              {m.bcc && " 密送 " + m.bcc}
            </Notice>
          ) : (
            <Field name="拒绝原因（可选）" value={why} set={reason} />
          )}
        </Modal>
      )}
    </>
  )
}
function Assistant() {
  const { s, revision, openMail, go, act, newTask } = useApp()
  const [agent, selectAgent] = useState(s.agents[0]?.id || "")
  const [prompt, setPrompt] = useState("")
  const [waiting, setWaiting] = useState(false)
  const target = s.agents.find((a) => a.id === agent)
  async function ask() {
    if (waiting || !agent || !prompt.trim()) return
    setWaiting(true)
    if (await act("ask", { id: agent, question: prompt })) setPrompt("")
    setWaiting(false)
  }
  const [v, edit] = useState(""),
    [text, search] = useState("")
  const page = useLoad<Page<Letter>>("list", { query: { text, unread: !text } }, revision)
  return (
    <>
      <Head name="邮件助手" sub="选择 Agent 处理问题，或直接在本机查找邮件。">
        {!!s.agents.length && (
          <Pick
            inline
            name="对话 Agent"
            items={s.agents.map((a) => [a.id, a.name])}
            value={agent}
            set={selectAgent}
          />
        )}
        <Line onClick={() => go("agents")}>
          <Bot />
          连接 Agent
        </Line>
      </Head>
      {target && (
        <div className="chat">
          <Notice>
            问题会放入该连接的本机队列。请让 {target.name} 调用 list_questions 取题，再用 answer_question
            答复。支持轮询的客户端可自动处理。
          </Notice>
          {s.conversations
            .filter((c) => c.agent === agent)
            .reverse()
            .map((c) => (
              <div key={c.id} className="dialogue">
                <div className="question copy">{c.question}</div>
                <div className="row">
                  <Face name={target.name} />
                  <b>{target.name}</b>
                  <small>{stamp(c.time)}</small>
                  {!c.answer && <Link onClick={() => act("cancelQuestion", { id: c.id })}>取消问题</Link>}
                </div>
                <article>{c.answer || "等待 Agent 回复…"}</article>
                {c.sources.map((id, i) => (
                  <Link key={id} onClick={() => openMail(id)}>
                    查看相关邮件 {i + 1}
                  </Link>
                ))}
              </div>
            ))}
          <div className="row">
            <Field
              name=""
              value={prompt}
              placeholder="询问关于邮件的问题…"
              set={setPrompt}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing) void ask()
              }}
            />
            <Button disabled={waiting || !prompt.trim()} onClick={ask}>
              提问
            </Button>
          </div>
        </div>
      )}
      <h3 className="bigTitle">本机检索</h3>
      <div className="row">
        <Field
          name="关键词"
          placeholder="输入发件人、主题或正文关键词"
          value={v}
          set={edit}
          onKeyDown={(e) => {
            if (e.key === "Enter") search(v)
          }}
        />
        <Button onClick={() => search(v)}>
          <Search />
          查找
        </Button>
      </div>
      <h3 className="bigTitle">{text ? "相关邮件" : "未读邮件"}</h3>
      <div className="panel">
        {page?.items.slice(0, 10).map((m) => (
          <Row key={m.id} title={m.subject} sub={m.body.slice(0, 97)}>
            <Link onClick={() => newTask(m)}>添加待办</Link>
            {target?.draft && (
              <Link
                onClick={() =>
                  setPrompt(
                    "请阅读邮件 " + m.id + " 《" + m.subject + "》，通过 propose_draft 提交一份回复拟稿。",
                  )
                }
              >
                请 Agent 拟稿
              </Link>
            )}
            <Link onClick={() => openMail(m.id)}>
              <Mail />
              查看原文
            </Link>
          </Row>
        ))}
      </div>
    </>
  )
}
export function AgentCenter() {
  const { s, go, route, act, openMail } = useApp()
  const [grant, open] = useState(false),
    [agent, remove] = useState<Agent>()
  if (route === "pending" || route === "history") return <Review />
  if (route === "assistant") return <Assistant />
  if (route === "tools")
    return (
      <>
        <Head name="能力与数据范围">
          <Line onClick={() => go("agents")}>
            <ArrowLeft />
            返回连接列表
          </Line>
        </Head>
        <Access />
        <Grid head={["MCP 工具", "能力"]} rows={tools.map(([n, t]) => [<code key={n}>{n}</code>, t])} />
        <Notice>
          搜索范围由各邮箱的同步文件夹与历史范围决定。已同步的历史数据不会因暂停更新而被撤销。
          <Link onClick={() => go("syncAccounts")}>同步设置</Link>
        </Notice>
      </>
    )
  if (route === "log")
    return (
      <>
        <Head name="访问日志" sub="显示最近 100 条本地操作中的 Agent 记录。" />
        <Grid
          head={["时间", "操作方", "操作", "账户", "目标"]}
          rows={s.audit
            .filter((l) => l.actor !== "ZMail")
            .map((l) => [
              stamp(l.time),
              l.actor,
              l.action,
              acctName(s, l.account),
              l.target ? (
                <Link key={l.target} onClick={() => openMail(l.target)}>
                  查看邮件
                </Link>
              ) : (
                "全部"
              ),
            ])}
        />
      </>
    )
  return (
    <>
      <Head name="Agent 连接" sub="本机 MCP 服务随 ZMail 启动，连接期间请保持 ZMail 运行。">
        <Button disabled={!s.mcpUrl} onClick={() => open(true)}>
          <Plus />
          连接 Agent
        </Button>
      </Head>
      {!s.mcpUrl && <Notice warn>{httpUnavailable}</Notice>}
      <Access />
      <h3>已授权的 Agent</h3>
      <Grid
        head={["名称", "读取范围", "发件权限", "最近访问", ""]}
        rows={s.agents.map((a) => [
          <div key={a.id} className="row">
            <Bot />
            {a.name}
          </div>,
          "全部邮箱",
          a.draft ? "拟稿需审批" : "只读",
          stamp(s.audit.find((l) => l.actor === a.name)?.time || 0).replace("尚未同步", "尚未访问"),
          <Link key={a.id + "-remove"} onClick={() => remove(a)}>
            撤销
          </Link>,
        ])}
      />
      <Row title={<small>Streamable HTTP　{s.mcpUrl ? <code>{s.mcpUrl}</code> : "未确认"}</small>}>
        <Ghost onClick={() => go("log")}>查看访问日志</Ghost>
      </Row>
      {grant && <Grant close={() => open(false)} />}
      {agent && (
        <Modal
          title="撤销授权"
          close={() => remove(undefined)}
          footer={
            <>
              <Line onClick={() => remove(undefined)}>取消</Line>
              <Button
                variant="destructive"
                onClick={async () => {
                  if (await act("revoke", { id: agent.id })) remove(undefined)
                }}
              >
                确认撤销
              </Button>
            </>
          }
        >
          撤销后，{agent.name} 将无法继续读取邮箱。该连接的待审批拟稿将标记为拒绝。
        </Modal>
      )}
    </>
  )
}
