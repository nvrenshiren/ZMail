import DOMPurify from "dompurify"

// Retain document structure, not external resources, event handlers, or executable markup.
const allowed = [
  "p",
  "strong",
  "em",
  "u",
  "s",
  "b",
  "i",
  "br",
  "del",
  "span",
  "blockquote",
  "ul",
  "ol",
  "li",
  "div",
  "h1",
  "h2",
  "h3",
  "h4",
  "pre",
  "code",
  "table",
  "thead",
  "tbody",
  "tr",
  "th",
  "td",
  "a",
  "hr",
  "img",
]
const attributes = ["src", "href", "alt", "align", "style"]

// Newsletters use nested tables for positioning. Only inspect this table's own
// rows and headers so a bill inside a layout table keeps its column structure.
function isLayout(table: HTMLTableElement) {
  const role = table.getAttribute("role")?.trim().toLowerCase()
  if (role === "presentation" || role === "none") return true
  if (role === "table" || table.caption || table.tHead || table.tFoot) return false
  let multiColumnRows = 0
  for (const row of table.rows) {
    if (row.cells.length > 1) multiColumnRows++
    for (const cell of row.cells) {
      if (cell.tagName === "TH" || cell.rowSpan !== 1) return false
    }
  }
  return multiColumnRows < 2 || !!table.querySelector("table")
}

function formatTable(table: HTMLTableElement) {
  if (isLayout(table)) {
    table.setAttribute("role", "presentation")
    return
  }
  table.removeAttribute("role")
  const scroll = document.createElement("div")
  scroll.className = "mailTable"
  table.replaceWith(scroll)
  scroll.append(table)
}

const maxInlineUrlLength = 64

function formatLink(link: HTMLAnchorElement) {
  const url = link.getAttribute("href") || ""
  link.removeAttribute("href")
  const showsUrl = link.textContent.trim() === url
  if (url.length <= maxInlineUrlLength) {
    if (!showsUrl) link.append(` (${url})`)
    return
  }
  // Native disclosure still works when Content clones the sanitized fragment.
  const details = document.createElement("details")
  details.className = "mailUrl"
  const summary = document.createElement("summary")
  try {
    summary.textContent = new URL(url).host
  } catch {
    summary.textContent = "完整网址"
  }
  summary.title = "展开或收起完整网址"
  const address = document.createElement("span")
  address.textContent = url
  details.append(summary, address)
  if (showsUrl && !link.querySelector("img, table")) link.replaceWith(details)
  else link.after(details)
}

export function cleaned(html: string, editing = false) {
  const fragment = DOMPurify.sanitize(html, {
    ALLOWED_TAGS: editing ? allowed : [...allowed, "caption", "tfoot"],
    ALLOWED_ATTR: editing ? attributes : [...attributes, "role", "colspan", "rowspan"],
    ALLOW_DATA_ATTR: false,
    ALLOW_ARIA_ATTR: false,
    RETURN_DOM_FRAGMENT: true,
  })
  if (!fragment) return document.createDocumentFragment()
  for (const el of fragment.querySelectorAll<HTMLElement>("*")) {
    if (el instanceof HTMLTableElement && !editing) formatTable(el)
    else el.removeAttribute("role")
    if (!(el instanceof HTMLTableCellElement)) {
      el.removeAttribute("colspan")
      el.removeAttribute("rowspan")
    }
    const style = el.getAttribute("style") || ""
    const bold = style && !editing && /^(bold|[6-9]00)$/.test(el.style.fontWeight)
    el.removeAttribute("style")
    const align = style.match(/^\s*text-align:\s*(left|center|right);?\s*$/i)?.[1]
    if (align) el.setAttribute("style", `text-align:${align}`)
    if (bold) el.style.fontWeight = "600"
    if (el.tagName === "IMG") {
      const src = el.getAttribute("src") || ""
      if (!/^data:image\/(png|jpe?g|gif|webp);base64,[a-zA-Z0-9+/=]+$/i.test(src)) {
        const alt = el.getAttribute("alt") || ""
        if (!editing && alt) {
          const label = document.createElement("span")
          label.className = "mailImageAlt"
          label.textContent = alt
          el.replaceWith(label)
        } else el.replaceWith(document.createTextNode(alt))
        continue
      }
    } else el.removeAttribute("src")
    if (el.tagName === "A") {
      const url = el.getAttribute("href") || ""
      if (!/^https?:\/\/[^\s]+$/i.test(url)) el.removeAttribute("href")
    } else el.removeAttribute("href")
  }
  // Resolve image alt text before checking whether a link already displays its URL.
  if (!editing) {
    for (const link of fragment.querySelectorAll<HTMLAnchorElement>("a[href]")) formatLink(link)
  }
  return fragment
}
export function safeHtml(html: string, editing = false) {
  const wrapper = document.createElement("div")
  wrapper.append(cleaned(html, editing))
  return wrapper.innerHTML
}
export function plainHtml(value: string) {
  return (
    "<p>" +
    value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll("\n", "<br>") +
    "</p>"
  )
}
