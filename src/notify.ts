import { useEffect, useRef } from "react"
import { toast } from "sonner"
import { call, type Options, type Settings } from "./data"

export function muted(options: Options, now: Date) {
  return !!options.quiet && (now.getHours() >= 22 || now.getHours() < 8)
}
export function notify(options: Options, body: string, error = false) {
  if (muted(options, new Date())) return
  if (error) toast.error(body)
  else toast.success(body)
  if (document.visibilityState === "hidden" || !document.hasFocus()) {
    void call("notify", { body, sound: options.sound !== false }).catch(() => {})
  }
}
export function useNotices(s?: Settings) {
  const last = useRef<Set<string> | undefined>(undefined)
  const shown = useRef(new Set<string>())
  useEffect(() => {
    if (!s) return
    const opts = s.prefs.options
    const pending = s.audit.filter((x) => x.action === "提交拟稿").map((x) => x.target)
    if (last.current && opts.notifyAgent !== false && pending.some((x) => !last.current?.has(x)))
      notify(opts, "有新的 Agent 拟稿待审批")
    last.current = new Set(pending)
    function check() {
      const now = Date.now()
      if (opts.notifyTasks === false || muted(opts, new Date())) return
      for (const [kind, list] of [
        ["日程", opts.events],
        ["待办", opts.tasks],
      ] as const) {
        for (const n of list || []) {
          if (n.remind === undefined || n.remind < 0 || n.state === "已完成") continue
          const time = Date.parse(n.date + "T" + (kind === "日程" ? n.state : n.time || "09:00"))
          const key = [n.id, time, n.remind].join(".")
          if (time - n.remind * 60000 <= now && now < time + 60000 && !shown.current.has(key)) {
            shown.current.add(key)
            notify(opts, opts.hideNotice !== false ? kind + " 即将开始" : kind + " · " + n.name)
          }
        }
      }
    }
    check()
    const t = setInterval(check, 20000)
    return () => clearInterval(t)
  }, [s])
}
