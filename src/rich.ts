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
export function cleaned(html: string, editing = false) {
  const fragment = DOMPurify.sanitize(html, {
    ALLOWED_TAGS: allowed,
    ALLOWED_ATTR: ["src", "href", "alt", "align", "style"],
    ALLOW_DATA_ATTR: false,
    ALLOW_ARIA_ATTR: false,
    RETURN_DOM_FRAGMENT: true,
  })
  if (!fragment) return document.createDocumentFragment()
  for (const el of fragment.querySelectorAll("*")) {
    const style = el.getAttribute("style") || ""
    el.removeAttribute("style")
    const align = style.match(/^\s*text-align:\s*(left|center|right);?\s*$/i)?.[1]
    if (align) el.setAttribute("style", "text-align:" + align)
    if (el.tagName === "IMG") {
      const src = el.getAttribute("src") || ""
      if (!/^data:image\/(png|jpe?g|gif|webp);base64,[a-zA-Z0-9+/=]+$/i.test(src)) {
        el.replaceWith(document.createTextNode(el.getAttribute("alt") || ""))
        continue
      }
    } else el.removeAttribute("src")
    if (el.tagName === "A") {
      const url = el.getAttribute("href") || ""
      if (!/^https?:\/\/[^\s]+$/i.test(url)) el.removeAttribute("href")
      else if (!editing) {
        el.removeAttribute("href")
        if (el.textContent !== url) el.append(document.createTextNode(" (" + url + ")"))
      }
    } else el.removeAttribute("href")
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
