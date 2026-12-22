// @vitest-environment jsdom
import {expect,test} from "vitest"
import {safeHtml, plainHtml} from "../src/rich"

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
