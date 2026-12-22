import { useEffect, useState, lazy, Suspense } from "react"
const PDF = lazy(() => import("./pdf"))
import {
  Files,
  FileText,
  Image,
  Video,
  Music2,
  FileArchive,
  File,
  Search,
  RotateCcw,
  Download,
  Mail,
  SearchX,
} from "lucide-react"
import {
  Head,
  Segments,
  Pick,
  Input,
  Ghost,
  Grid,
  Icon,
  Pager,
  Avatar,
  Button,
  Line,
  Modal,
  Notice,
} from "./ui"
import {
  useApp,
  useLoad,
  size,
  stamp,
  day,
  download,
  acctName,
  type Attachment,
  type Page,
  type FileData,
  call,
} from "./data"
const types = [
  ["", "全部", Files],
  ["image", "图片", Image],
  ["doc", "文档", FileText],
  ["video", "视频", Video],
  ["audio", "音频", Music2],
  ["zip", "压缩包", FileArchive],
  ["other", "其他", File],
] as const
export function Attachments() {
  const { s, revision, scope, openMail, viewFile } = useApp()
  const [account, change] = useState(scope),
    [text, search] = useState(""),
    [kind, filter] = useState(""),
    [format, category] = useState(""),
    [period, pick] = useState(""),
    [offset, move] = useState(0)
  const choose = (fn: (v: string) => void) => (v: string) => {
    fn(v)
    move(0)
  }
  const reset = () => {
    search("")
    filter("")
    category("")
    pick("")
    move(0)
    change("")
  }
  const after = period ? Date.parse(day() + "T00:00:00") / 1000 - (Number(period) - 1) * 86400 : 0
  const page = useLoad<Page<Attachment>>(
    "files",
    { query: { account, text, kind, format, after, offset: Math.floor(offset / 40) * 40 } },
    revision,
  )
  const total = Object.values(page?.counts || {}).reduce((a, b) => a + b, 0)
  const start = offset % 40
  return (
    <div className="fileHub">
      <Head name="附件中心" sub="集中查看各邮箱收到的附件。">
        <div className="searchBox">
          <Search size={17} />
          <Input
            aria-label="搜索附件"
            placeholder="搜索文件名或发件人"
            value={text}
            onChange={(e) => choose(search)(e.target.value)}
          />
        </div>
      </Head>
      <Segments
        value={kind || "all"}
        items={types.map(([id, n, I]) => [
          id || "all",
          <>
            <I />
            {n}
            <small>{id ? page?.counts[id] || 0 : total}</small>
          </>,
        ])}
        onChange={(v) => {
          choose(filter)(v === "all" ? "" : v)
          category("")
        }}
      />
      <div className="row wrap">
        <Pick
          name="来源账户"
          inline
          items={[["", "全部账户"], ...s.accounts.map((a) => [a.email, a.name] as [string, string])]}
          value={account}
          set={choose(change)}
        />
        <Pick
          inline
          name="接收日期"
          items={[
            ["", "不限时间"],
            ["1", "今天"],
            ["7", "最近 7 天"],
            ["30", "最近 30 天"],
          ]}
          value={period}
          set={choose(pick)}
        />
        {kind === "doc" && (
          <Pick
            inline
            name="文档格式"
            items={[
              ["", "全部文档"],
              ["pdf", "PDF"],
              ["text", "文字文档"],
              ["sheet", "表格"],
              ["slides", "演示文稿"],
            ]}
            value={format}
            set={choose(category)}
          />
        )}
        <Ghost onClick={reset}>
          <RotateCcw />
          重置
        </Ghost>
        <div className="grow" />
        <small>共 {page?.total || 0} 个附件</small>
      </div>
      {page?.total ? (
        <>
          <Grid
            head={["文件名", "大小", "发件人", "来源账户", "接收时间", "操作"]}
            rows={page.items.slice(start, start + 8).map((f) => {
              const i = types.findIndex(([id]) => id === f.kind),
                I = types[i]?.[2] || File
              return [
                <Ghost key={f.id + f.pos} className="filename" onClick={() => viewFile(f.id, f.pos, f.name)}>
                  <Avatar className={"tone" + (i % 5)}>
                    <I />
                  </Avatar>
                  <span className="truncate" title={f.name}>
                    {f.name}
                  </span>
                </Ghost>,
                size(f.size),
                f.sender || f.address,
                acctName(s, f.account),
                stamp(f.time),
                <>
                  <Icon label="查看来源" onClick={() => openMail(f.id)}>
                    <Mail />
                  </Icon>
                  <Icon label="下载" onClick={() => download(f.id, f.pos)}>
                    <Download />
                  </Icon>
                </>,
              ]
            })}
          />
          <Pager total={page.total} limit={8} set={move} offset={offset} />
        </>
      ) : (
        <div className="empty">
          <SearchX size={40} />
          <h2>{page ? "没有匹配的附件" : "正在查找附件…"}</h2>
          <Line onClick={reset}>清除筛选</Line>
        </div>
      )}
    </div>
  )
}
export function Preview({
  id,
  pos,
  name,
  close,
}: {
  id: string
  pos: number
  name: string
  close: () => void
}) {
  const { openMail } = useApp()
  const [file, show] = useState<FileData>()
  const [err, fail] = useState("")
  const [attempt, again] = useState(0)
  useEffect(() => {
    let keep = true
    show(undefined)
    fail("")
    call<FileData>("file", { id, pos })
      .then((v) => {
        if (keep) show(v)
      })
      .catch((e) => {
        if (keep) fail(attempt ? `重试 ${attempt} 次后仍未读取附件。${String(e)}` : String(e))
      })
    return () => {
      keep = false
    }
  }, [id, pos, attempt])
  const ext = name.split(".").at(-1)?.toLowerCase() || ""
  const image = ["png", "jpg", "jpeg", "webp", "gif", "avif", "bmp"].includes(ext)
  const text = ["txt", "csv", "md", "ics", "log", "vcf"].includes(ext)
  return (
    <Modal
      title={name}
      sub={file ? size(file.size) : err ? "读取失败" : "正在读取附件…"}
      close={close}
      width={790}
      footer={
        <>
          <Line onClick={() => openMail(id)}>查看原邮件</Line>
          <Button onClick={() => download(id, pos)}>
            <Download />
            下载附件
          </Button>
        </>
      }
    >
      {err && (
        <Notice warn>
          {err}
          <Line onClick={() => again(attempt + 1)}>重试</Line>
        </Notice>
      )}
      {file &&
        (ext === "pdf" ? (
          <Suspense fallback={<small>正在加载 PDF…</small>}>
            <PDF data={file.data} />
          </Suspense>
        ) : image ? (
          <img
            className="picture"
            src={"data:image/" + (ext === "jpg" ? "jpeg" : ext) + ";base64," + file.data}
            alt={name}
          />
        ) : text ? (
          <pre>
            {new TextDecoder().decode(
              Uint8Array.from(atob(file.data.slice(0, 524288)), (c) => c.charCodeAt(0)),
            )}
          </pre>
        ) : (
          <Notice>此格式请下载后在本机查看。仅打开来自可信发件人的文件。</Notice>
        ))}
    </Modal>
  )
}
