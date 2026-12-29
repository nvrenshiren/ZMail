// @vitest-environment jsdom
import {expect,test} from "vitest"
import {cleaned, safeHtml, plainHtml} from "../src/rich"

test("邮件正文保留文字和排版，过滤远程图片和主动内容",()=>{
 const html = safeHtml('<p style="text-align: center;"><strong>确认</strong></p><img src="https://example.org/pixel.png" alt="插图"><script>bad()</script><iframe src="https://example.org/"></iframe>')
 expect(html).toContain("<strong>确认</strong>")
 expect(html).toContain("text-align:center")
 expect(html).toContain("插图")
 expect(html).not.toMatch(/<img|<iframe|<script|pixel.png|bad\(/)
})
test("写信与阅读的地址和内嵌图片规则不同于普通文本转义",()=>{
 const anchor='<a href="https://example.org/info">详情</a>'
 expect(safeHtml(anchor)).toContain("详情 (https://example.org/info)")
 expect(safeHtml(anchor)).not.toContain("href=")
 expect(safeHtml(anchor,true)).toContain('href="https://example.org/info"')
 expect(safeHtml('<img src="data:image/png;base64,eA==">',true)).toContain("data:image/png")
 expect(plainHtml('1 < 2 & 3\n换行')).toBe('<p>1 &lt; 2 &amp; 3<br>换行</p>')
})

test("周报的排版表可以换行，内层账单独立保留表头和合并单元格", () => {
  const mail = cleaned(`
    <table><tr><td>本周账单</td><td>12 月</td></tr>
      <tr><td>明细</td><td>
        <table>
          <caption>支出</caption>
          <thead><tr><th>类别</th><th>金额</th></tr></thead>
          <tbody><tr><td rowspan="2">交通</td><td>120</td></tr><tr><td>50</td></tr></tbody>
          <tfoot><tr><td colspan="2">合计 170</td></tr></tfoot>
        </table>
      </td></tr>
    </table>`)
  expect(mail.querySelectorAll('table[role="presentation"]')).toHaveLength(1)
  const bill = mail.querySelector(".mailTable > table")
  expect(bill?.hasAttribute("role")).toBe(false)
  expect(bill?.querySelector("caption")?.textContent).toBe("支出")
  expect(bill?.querySelectorAll("th")).toHaveLength(2)
  expect(bill?.querySelector("td[rowspan='2']")?.textContent).toBe("交通")
  expect(bill?.querySelector("tfoot td[colspan='2']")?.textContent).toBe("合计 170")
})

test("单排、单列和显式布局表去掉栅格，常规多行多列和带表头的表格保留数据结构", () => {
  const row = "<tr><td>项目</td><td>金额</td></tr>"
  const mail = cleaned(`
    <table>${row}</table>
    <table><tr><td>标题</td></tr><tr><td>内容</td></tr></table>
    <table role="presentation">${row}${row}</table>
    <table role="none">${row}${row}</table>
    <table>${row}${row}</table>
    <table><tr><td rowspan="0">类别</td><td>一</td></tr><tr><td>二</td></tr></table>
    <table><tr><th>金额</th><td>50</td></tr></table>`)
  expect([...mail.querySelectorAll("table")].map((table) => table.getAttribute("role"))).toEqual([
    "presentation", "presentation", "presentation", "presentation", null, null, null,
  ])
  expect(mail.querySelectorAll(".mailTable")).toHaveLength(3)
})

test("阅读时折叠长链接并显示真实主机名，完整地址保留一次且不能导航", () => {
  const url = `https://link.example.org/click?id=${"abc".repeat(100)}&type=weekly`
  const mail = cleaned(`<a href="${url}"><table><tr><td>每周精选</td></tr></table></a>`)
  expect(mail.querySelector("a td")?.textContent).toBe("每周精选")
  expect(mail.querySelector("details > summary")?.textContent).toBe("link.example.org")
  expect(mail.querySelector("details > span")?.textContent).toBe(url)
  expect(mail.querySelector("[href], [open]")).toBeNull()
  const raw = cleaned(`<a href="${url}">${url}</a>`)
  expect(raw.querySelector("a")).toBeNull()
  expect(raw.querySelector("details > span")?.textContent).toBe(url)
})

test("长地址格式异常时仍可阅读正文和查看原文", () => {
  const url = `https://[invalid]/${"x".repeat(80)}`
  const mail = cleaned(`<a href="${url}">查看报告</a><p>本周摘要</p>`)
  expect(mail.querySelector("p")?.textContent).toBe("本周摘要")
  expect(mail.querySelector("summary")?.textContent).toBe("完整网址")
  expect(mail.querySelector("details span")?.textContent).toBe(url)
  expect(mail.querySelector("[href]")).toBeNull()
})

test("保留图片替代文字和强调，不接收邮件自带的交互、样式和角色，也不改写信内容", () => {
  const url = `https://example.org/${"a".repeat(100)}`
  const html = `<table role="none"><tr><td colspan="2" style="font-weight:bold;color:red">
    <a href="${url}"><img src="https://example.org/logo.png" alt="社区标志"></a>
    <a href="javascript:alert(1)" role="button" class="mailUrl">无效</a>
    <details open><summary onclick="bad()">伪造提示</summary></details>
  </td></tr></table>`
  const mail = cleaned(html)
  expect(mail.querySelector("td")?.style.fontWeight).toBe("600")
  expect(mail.querySelector("td")?.style.color).toBe("")
  expect(mail.querySelector("a")?.textContent).toBe("社区标志")
  expect(mail.querySelectorAll("details")).toHaveLength(1)
  expect(mail.querySelector("img, [href], [open], [onclick], a[role], a[class]")).toBeNull()
  const draft = safeHtml(html, true)
  expect(draft).toContain(`href="${url}"`)
  expect(draft).not.toMatch(/mailUrl|mailImageAlt|role=|colspan|<details|font-weight|<img/)
})
