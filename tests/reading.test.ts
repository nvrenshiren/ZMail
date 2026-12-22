// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest"
import { afterReading } from "../src/reading"

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

test("自动预览和切换邮件时的旧正文都不回写已读", () => {
  vi.useFakeTimers()
  vi.spyOn(document, "hasFocus").mockReturnValue(true)
  const mark = vi.fn()
  afterReading("", "first", mark)
  afterReading("second", "first", mark)
  vi.advanceTimersByTime(5000)
  expect(mark).not.toHaveBeenCalled()
})

test("主动阅读须连续聚焦三秒，切走取消且一次打开只读一次", () => {
  vi.useFakeTimers()
  vi.spyOn(document, "hasFocus").mockReturnValue(true)
  const mark = vi.fn()
  const stop = afterReading("first", "first", mark)
  vi.advanceTimersByTime(2500)
  window.dispatchEvent(new Event("blur"))
  vi.advanceTimersByTime(4000)
  expect(mark).not.toHaveBeenCalled()
  window.dispatchEvent(new Event("focus"))
  vi.advanceTimersByTime(2999)
  expect(mark).not.toHaveBeenCalled()
  vi.advanceTimersByTime(1)
  window.dispatchEvent(new Event("focus"))
  vi.advanceTimersByTime(5000)
  expect(mark).toHaveBeenCalledTimes(1)
  stop?.()
  afterReading("other", "other", mark)?.()
  vi.advanceTimersByTime(3100)
  expect(mark).toHaveBeenCalledTimes(1)
})
