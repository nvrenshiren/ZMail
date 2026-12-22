import { useEffect, useRef, useState } from "react"
import { getDocument, GlobalWorkerOptions, type PDFDocumentProxy } from "pdfjs-dist"
import worker from "pdfjs-dist/build/pdf.worker.min.mjs?url"
import { ChevronLeft, ChevronRight } from "lucide-react"
import { Icon, Notice } from "./ui"
GlobalWorkerOptions.workerSrc = worker
export default function Pdf({ data }: { data: string }) {
  const [doc, set] = useState<PDFDocumentProxy>(),
    [page, show] = useState(1),
    [error, fail] = useState(false)
  const canvas = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    let active = true
    const task = getDocument({
      data: Uint8Array.from(atob(data), (v) => v.charCodeAt(0)),
      useWorkerFetch: false,
      useWasm: false,
      maxImageSize: 16000000,
      disableAutoFetch: true,
    })
    task.onPassword = () => {
      if (active) fail(true)
    }
    task.promise
      .then((f) => {
        if (active) set(f)
      })
      .catch(() => {
        if (active) fail(true)
      })
    return () => {
      active = false
      void task.destroy()
    }
  }, [data])
  useEffect(() => {
    if (!doc) return
    let active = true,
      cancel: (() => void) | undefined
    doc
      .getPage(page)
      .then(async (p) => {
        const el = canvas.current
        if (!el || !active) return
        const { width, height } = p.getViewport({ scale: 1 })
        const viewport = p.getViewport({ scale: Math.min(1500 / width, 1950 / height) })
        el.width = viewport.width
        el.height = viewport.height
        const paint = p.render({ canvas: el, viewport })
        cancel = () => paint.cancel()
        await paint.promise
      })
      .catch(() => {
        if (active) fail(true)
      })
    return () => {
      active = false
      cancel?.()
    }
  }, [doc, page])
  return error ? (
    <Notice warn>无法预览，请下载后查看文件是否加密或损坏。</Notice>
  ) : (
    <>
      <div className="pdfView">
        <canvas ref={canvas} />
      </div>
      <div className="row pdfControls">
        <Icon label="上一页" disabled={!doc || page <= 1} onClick={() => show(page - 1)}>
          <ChevronLeft />
        </Icon>
        {doc ? page + " / " + doc.numPages : "载入中…"}
        <Icon label="下一页" disabled={!doc || page >= doc.numPages} onClick={() => show(page + 1)}>
          <ChevronRight />
        </Icon>
      </div>
    </>
  )
}
