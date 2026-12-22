import { useState } from "react"
import { toast } from "sonner"
import { Plus, ChevronLeft, ChevronRight, PenLine, Mail, ArrowUp, ArrowDown } from "lucide-react"
import {
  Head,
  Grid,
  Field,
  Modal,
  Button,
  Line,
  Ghost,
  Link,
  Icon,
  Switch,
  Pick,
  Textarea,
  Face,
  Notice,
  AddressText,
} from "./ui"
import {
  useApp,
  blank,
  defaultSender,
  day,
  asOptions,
  accountOptions,
  acctName,
  type Note,
  type Contact,
  type Rule,
  type Mail as Letter,
} from "./data"
const groups = ["常用联系人", "团队成员", "客户", "合作伙伴"]
function Contacts() {
  const { s, options, scope, compose } = useApp()
  const [index, pick] = useState(-1),
    [c, set] = useState<Contact>(),
    [text, search] = useState(""),
    [group, filter] = useState("")
  const contacts = s.prefs.options.contacts || []
  function edit(i: number) {
    pick(i)
    set(contacts[i] || { name: "", email: "", phone: "", group: groups[0] })
  }
  async function save(remove = false) {
    if (!c) return
    if (
      !remove &&
      (!c.name.trim() ||
        !c.email.includes("@") ||
        contacts.some((a, i) => a.email === c.email && index !== i))
    )
      return toast.error("请检查姓名和邮箱地址是否有效或重复")
    if (
      await options({
        contacts: remove
          ? contacts.filter((_, i) => i !== index)
          : index < 0
            ? [...contacts, c]
            : contacts.map((a, i) => (i === index ? c : a)),
      })
    )
      set(undefined)
  }
  return (
    <>
      <Head name="通讯录" sub={"共 " + contacts.length + " 位联系人"}>
        <Button onClick={() => edit(-1)}>
          <Plus />
          新建联系人
        </Button>
      </Head>
      <div className="row">
        <Pick
          inline
          name="分组"
          items={[["", "全部联系人"], ...asOptions(groups)]}
          value={group}
          set={filter}
        />
        <Field name="" placeholder="搜索姓名或邮件地址" value={text} set={search} />
      </div>
      <Grid
        head={["姓名", "邮箱地址", "公司", "电话", "分组", "操作"]}
        rows={contacts
          .filter(
            (c) =>
              (!group || group === c.group) &&
              (c.email + c.name + (c.company || "")).toLowerCase().includes(text.toLowerCase()),
          )
          .map((c, i) => [
            <div key={c.email} className="row">
              <Face name={c.name} idx={i} />
              {c.name}
            </div>,
            <span key={c.email + "-address"} className="copy">
              <AddressText text={c.email} />
            </span>,
            c.company || "—",
            c.phone,
            c.group,
            <>
              <Icon label="写邮件" onClick={() => compose("写邮件", blank(defaultSender(s, scope), c.email))}>
                <Mail />
              </Icon>
              <Icon label="编辑联系人" onClick={() => edit(contacts.indexOf(c))}>
                <PenLine />
              </Icon>
            </>,
          ])}
      />
      {c && (
        <Modal
          title={index < 0 ? "新建联系人" : "编辑联系人"}
          close={() => set(undefined)}
          footer={
            <>
              {index >= 0 && <Link onClick={() => save(true)}>移除联系人</Link>}
              <div className="grow" />
              <Line onClick={() => set(undefined)}>取消</Line>
              <Button onClick={() => save()}>保存</Button>
            </>
          }
        >
          <Field name="公司" value={c.company || ""} set={(company) => set({ ...c, company })} />
          <Field name="姓名" value={c.name} set={(name) => set({ ...c, name })} />
          <Field name="邮箱地址" value={c.email} set={(email) => set({ ...c, email })} />
          <div className="cols">
            <Field name="电话" value={c.phone} set={(phone) => set({ ...c, phone })} />
            <Pick
              name="分组"
              value={c.group}
              items={asOptions(groups)}
              set={(group) => set({ ...c, group })}
            />
          </div>
          <Textarea
            aria-label="备注"
            placeholder="备注"
            value={c.notes || ""}
            onChange={(e) => set({ ...c, notes: e.target.value })}
          />
        </Modal>
      )}
    </>
  )
}
const lanes = ["待处理", "进行中", "待回复", "已完成"]
export function TaskEdit({
  event,
  mail,
  initial,
  date,
  close,
}: {
  event: boolean
  mail?: Letter
  initial?: Note
  date?: string
  close: () => void
}) {
  const { s, options, openMail } = useApp()
  const [n, set] = useState<Note>(
    initial ?? {
      id: crypto.randomUUID(),
      name: mail?.subject || "",
      date: date || day(),
      body: mail?.body.slice(0, 1200) || "",
      mail: mail?.id,
      state: event ? "09:00" : lanes[0],
      time: "09:00",
      end: event ? "10:00" : "",
      account: mail?.account || "",
      remind: -1,
    },
  )
  const key = event ? "events" : "tasks"
  async function save(remove = false) {
    if (
      !remove &&
      (!n.name.trim() ||
        !/^\d{4}-\d{2}-\d{2}$/.test(n.date) ||
        day(new Date(n.date + "T12:00")) !== n.date ||
        (event && !/^([01]\d|2[0-3]):[0-5]\d$/.test(n.state)))
    )
      return toast.error("请检查标题、日期和时间")
    const validTime = /^([01]\d|2[0-3]):[0-5]\d$/
    if (
      !remove &&
      ((event && n.end && (!validTime.test(n.end) || n.end <= n.state)) ||
        (!event && !validTime.test(n.time || "09:00")))
    )
      return toast.error("请填写有效时间，结束时间应晚于开始时间")
    const notes = (s.prefs.options[key] || []).filter((v) => v.id !== n.id)
    if (!remove) notes.push(n)
    if (await options({ [key]: notes })) {
      close()
      toast.success(remove ? "已移除" : "已保存")
    }
  }
  return (
    <Modal
      title={(initial ? "编辑" : mail ? "邮件转" : "新建") + (event ? "日程" : "待办")}
      close={close}
      footer={
        <>
          {initial && <Link onClick={() => save(true)}>移除</Link>}
          <div className="grow" />
          <Line onClick={close}>取消</Line>
          <Button onClick={() => save()}>保存</Button>
        </>
      }
    >
      <Field name="标题" value={n.name} set={(name) => set({ ...n, name })} />
      <div className="cols">
        <Field name="日期 YYYY-MM-DD" value={n.date} set={(date) => set({ ...n, date })} />
        {event ? (
          <Field name="时间 HH:mm" value={n.state} set={(state) => set({ ...n, state })} />
        ) : (
          <Pick name="状态" value={n.state} items={asOptions(lanes)} set={(state) => set({ ...n, state })} />
        )}
      </div>
      <div className="cols">
        {event ? (
          <Field name="结束 HH:mm" value={n.end || ""} set={(end) => set({ ...n, end })} />
        ) : (
          <Field name="截止时间 HH:mm" value={n.time || "09:00"} set={(time) => set({ ...n, time })} />
        )}
        <Pick
          name="提醒"
          value={String(n.remind ?? -1)}
          set={(v) => set({ ...n, remind: Number(v) })}
          items={[
            ["-1", "不提醒"],
            ["0", "准时"],
            ["15", "提前 15 分钟"],
            ["30", "提前 30 分钟"],
            ["60", "提前 1 小时"],
          ]}
        />
        <Pick
          name={event ? "日历" : "所属邮箱"}
          value={n.account || ""}
          set={(account) => set({ ...n, account })}
          items={[["", "本机"], ...accountOptions(s)]}
        />
        {event && <Field name="地点" value={n.location || ""} set={(location) => set({ ...n, location })} />}
      </div>
      <Textarea
        aria-label="说明"
        placeholder="备注"
        value={n.body}
        rows={6}
        onChange={(e) => set({ ...n, body: e.target.value })}
      />
      {n.mail && <Link onClick={() => openMail(n.mail || "")}>查看来源邮件</Link>}
    </Modal>
  )
}
function Tasks({ calendar }: { calendar: boolean }) {
  const { s } = useApp()
  const [scope, filter] = useState("")
  const [date, show] = useState(""),
    [initial, edit] = useState<Note>(),
    [base, month] = useState(new Date())
  const year = base.getFullYear(),
    m = base.getMonth()
  const first = (new Date(year, m, 1).getDay() + 6) % 7
  const open = (date: string, n?: Note) => {
    edit(n)
    show(date)
  }
  const data = [...(calendar ? s.prefs.options.events || [] : s.prefs.options.tasks || [])]
    .filter((n) => !scope || n.account === scope)
    .sort((a, b) => (a.date + a.state).localeCompare(b.date + b.state))
  return (
    <>
      <Head name={calendar ? "日历" : "待办"}>
        <Pick
          inline
          name="筛选邮箱"
          value={scope}
          set={filter}
          items={[["", "全部邮箱"], ...accountOptions(s)]}
        />
        <Button onClick={() => open(day())}>
          <Plus />
          {calendar ? "新建日程" : "新建待办"}
        </Button>
      </Head>
      {calendar ? (
        <>
          <div className="row">
            <h2>
              {year} 年 {m + 1} 月
            </h2>
            <Icon label="上月" onClick={() => month(new Date(year, m - 1, 1))}>
              <ChevronLeft />
            </Icon>
            <Icon label="下月" onClick={() => month(new Date(year, m + 1, 1))}>
              <ChevronRight />
            </Icon>
            <Line onClick={() => month(new Date())}>今天</Line>
          </div>
          <div className="calendar">
            {Array.from("一二三四五六日").map((d) => (
              <small key={d}>周{d}</small>
            ))}
            {Array.from({ length: 42 }, (_, i) => {
              const d = new Date(year, m, i - first + 1),
                key = day(d)
              return (
                <div key={key} className={d.getMonth() === m ? "" : "dim"}>
                  <Ghost size="sm" className={key === day() ? "on" : ""} onClick={() => open(key)}>
                    {d.getDate()}
                  </Ghost>
                  {data
                    .filter((n) => n.date === key)
                    .map((n) => (
                      <Ghost key={n.id} onClick={() => open(key, n)}>
                        <span className="truncate">
                          {n.state} {n.name} {n.location || ""}
                        </span>
                      </Ghost>
                    ))}
                </div>
              )
            })}
          </div>
        </>
      ) : (
        <div className="board">
          {lanes.map((l) => (
            <div key={l}>
              <h3>
                {l}　{data.filter((n) => n.state === l).length}
              </h3>
              {data
                .filter((n) => n.state === l)
                .map((n) => (
                  <Line key={n.id} onClick={() => open(n.date, n)}>
                    <b>{n.name}</b>
                    <small>
                      {n.date} {n.time} {n.mail && " · 来自邮件"} {n.account && acctName(s, n.account)}
                    </small>
                  </Line>
                ))}
            </div>
          ))}
        </div>
      )}
      {date && <TaskEdit event={calendar} date={date} initial={initial} close={() => show("")} />}
    </>
  )
}
function Rules() {
  const { s, save } = useApp(),
    p = s.prefs
  const [r, set] = useState<Rule>(),
    [index, pick] = useState(-1)
  const fields: Record<string, string> = {
    subject: "主题",
    sender: "发件人",
    recipient: "收件人",
    body: "正文",
  }
  const actions: Record<string, string> = {
    star: "添加星标",
    read: "标记已读",
    archive: "归档",
    label: "添加标签",
  }
  const move = (i: number, d: number) => {
    const rules = p.rules.slice()
    const [rule] = rules.splice(i, 1)
    rules.splice(i + d, 0, rule)
    return save({ ...p, rules })
  }
  function edit(i: number) {
    pick(i)
    set(
      p.rules[i] || {
        field: "subject",
        keyword: "",
        label: p.labels[0] || "",
        enabled: true,
        action: "star",
      },
    )
  }
  async function update(i: number, r?: Rule) {
    if (r && (!r.keyword.trim() || (r.action === "label" && !r.label)))
      return toast.error("请输入有效条件和标签")
    const rules = p.rules.slice()
    if (i < 0 && r) rules.push(r)
    else if (r) rules[i] = r
    else rules.splice(i, 1)
    if (await save({ ...p, rules })) set(undefined)
  }
  return (
    <>
      <Head name="收信规则" sub="按顺序处理新同步到本机的收件箱邮件。">
        <Button onClick={() => edit(-1)}>
          <Plus />
          新建规则
        </Button>
      </Head>
      <Grid
        head={["名称与账户", "条件", "执行操作", "启用", "顺序", ""]}
        rows={p.rules.map((x, i) => [
          <div key={x.name || x.keyword}>
            {x.name || x.keyword}
            <small>{x.account ? acctName(s, x.account) : "全部邮箱"}</small>
          </div>,
          fields[x.field] +
            (x.condition === "equals" ? " 等于 " : x.condition === "excludes" ? " 不包含 " : " 包含 ") +
            x.keyword,
          actions[x.action] + (x.action === "label" ? " · " + x.label : ""),
          <Switch
            key={x.field + x.keyword}
            aria-label="启用规则"
            checked={x.enabled}
            onCheckedChange={(enabled) => update(i, { ...x, enabled })}
          />,
          <div className="row" key={x.keyword}>
            <Icon label="上移" disabled={i === 0} onClick={() => move(i, -1)}>
              <ArrowUp />
            </Icon>
            <Icon label="下移" disabled={i + 1 === p.rules.length} onClick={() => move(i, 1)}>
              <ArrowDown />
            </Icon>
          </div>,
          <Link key={x.field + x.keyword + "-edit"} onClick={() => edit(i)}>
            编辑
          </Link>,
        ])}
      />
      <Notice>已读、星标和归档规则会同步到服务器。标签保留在本机，规则不会自动回复或转发。</Notice>
      {r && (
        <Modal
          title={index < 0 ? "新建规则" : "编辑规则"}
          close={() => set(undefined)}
          footer={
            <>
              {index >= 0 && <Link onClick={() => update(index)}>移除规则</Link>}
              <div className="grow" />
              <Line onClick={() => set(undefined)}>取消</Line>
              <Button onClick={() => update(index, r)}>保存规则</Button>
            </>
          }
        >
          <Field name="规则名称" value={r.name || ""} set={(name) => set({ ...r, name })} />
          <Pick
            name="适用邮箱"
            value={r.account || ""}
            set={(account) => set({ ...r, account })}
            items={[["", "全部邮箱"], ...accountOptions(s)]}
          />
          <div className="cols">
            <Pick
              name="匹配字段"
              value={r.field}
              items={Object.entries(fields)}
              set={(field) => set({ ...r, field })}
            />
            <Pick
              name="判断条件"
              value={r.condition || "contains"}
              set={(condition) => set({ ...r, condition })}
              items={[
                ["contains", "包含"],
                ["equals", "等于"],
                ["excludes", "不包含"],
              ]}
            />
          </div>
          <Field name="关键词" value={r.keyword} set={(keyword) => set({ ...r, keyword })} />
          <div className="row">
            <Switch
              aria-label="停止后续规则"
              checked={!!r.stop}
              onCheckedChange={(stop) => set({ ...r, stop })}
            />
            匹配后停止执行后续规则
          </div>
          <Pick
            name="执行操作"
            value={r.action}
            items={Object.entries(actions)}
            set={(action) => set({ ...r, action })}
          />
          {r.action === "label" && (
            <Pick
              name="标签"
              value={r.label}
              set={(label) => set({ ...r, label })}
              items={asOptions(p.labels)}
            />
          )}
        </Modal>
      )}
    </>
  )
}
export function Organizer() {
  const { route } = useApp()
  return route === "rules" ? (
    <Rules />
  ) : route === "contacts" ? (
    <Contacts />
  ) : (
    <Tasks calendar={route === "calendar"} />
  )
}
