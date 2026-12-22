// The desktop layout previews the first row even when no message was opened.
export function afterReading(selected: string, displayed: string, mark: () => void) {
  if (!selected || displayed !== selected) return
  let timer: number | undefined
  let done = false
  const visible = () =>
    document.visibilityState === "visible" &&
    document.hasFocus() &&
    !document.querySelector('[role="dialog"], [role="alertdialog"]')
  function stop() {
    window.clearTimeout(timer)
    timer = undefined
  }
  function start() {
    stop()
    if (done || !visible()) return
    timer = window.setTimeout(() => {
      if (!visible()) return
      done = true
      mark()
    }, 3000)
  }
  window.addEventListener("focus", start)
  window.addEventListener("blur", stop)
  document.addEventListener("visibilitychange", start)
  start()
  return () => {
    stop()
    window.removeEventListener("focus", start)
    window.removeEventListener("blur", stop)
    document.removeEventListener("visibilitychange", start)
  }
}
