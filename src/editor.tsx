import { useEffect, useRef, useState } from "react"
import { EditorContent, useEditor } from "@tiptap/react"
import StarterKit from "@tiptap/starter-kit"
import ImageNode from "@tiptap/extension-image"
import TextAlign from "@tiptap/extension-text-align"
import {
  Undo2,
  Redo2,
  Bold,
  Italic,
  Underline,
  Strikethrough,
  List,
  ListOrdered,
  AlignLeft,
  AlignCenter,
  AlignRight,
  Link2,
  Image,
  Smile,
} from "lucide-react"
import { Icon, Menu, Trigger, Ghost, Items, Item, Modal, Field, Line, Button, Input } from "./ui"
import { plainHtml, safeHtml } from "./rich"
import { report } from "./data"
type Props = {
  body: string
  html?: string
  update: (text: string, html: string) => void
  insertion: { value: string; seq: number; replace?: boolean }
}
export default function Editor({ body, html, update, insertion }: Props) {
  const input = useRef<HTMLInputElement>(null)
  const [link, edit] = useState<string>()
  const editor = useEditor({
    shouldRerenderOnTransaction: true,
    extensions: [
      StarterKit.configure({ link: { openOnClick: false, autolink: false } }),
      ImageNode.configure({ allowBase64: true, inline: true }),
      TextAlign.configure({ types: ["heading", "paragraph"] }),
    ],
    content: html ? safeHtml(html, true) : plainHtml(body),
    editorProps: {
      attributes: {
        class: "formatted editor",
        role: "textbox",
        "aria-label": "邮件正文",
        "aria-multiline": "true",
      },
      transformPastedHTML: (value) => safeHtml(value, true),
      handleDrop: () => true,
    },
    onUpdate: ({ editor }) => update(editor.getText({ blockSeparator: "\n" }), editor.getHTML()),
  })
  const seen = useRef(0)
  useEffect(() => {
    if (editor && seen.current !== insertion.seq) {
      seen.current = insertion.seq
      const chain = editor.chain().focus()
      if (insertion.replace) chain.selectAll()
      chain.insertContent(plainHtml(insertion.value)).run()
    }
  }, [editor, insertion])
  if (!editor) return null
  const chain = () => editor.chain().focus()
  const actions = [
    ["撤销", Undo2, () => chain().undo().run()],
    ["重做", Redo2, () => chain().redo().run()],
    ["加粗", Bold, () => chain().toggleBold().run(), "bold"],
    ["斜体", Italic, () => chain().toggleItalic().run(), "italic"],
    ["下划线", Underline, () => chain().toggleUnderline().run(), "underline"],
    ["删除线", Strikethrough, () => chain().toggleStrike().run(), "strike"],
    ["列表", List, () => chain().toggleBulletList().run(), "bulletList"],
    ["有序列表", ListOrdered, () => chain().toggleOrderedList().run(), "orderedList"],
    ["左对齐", AlignLeft, () => chain().setTextAlign("left").run()],
    ["居中", AlignCenter, () => chain().setTextAlign("center").run()],
    ["右对齐", AlignRight, () => chain().setTextAlign("right").run()],
    ["插入链接", Link2, () => edit(String(editor.getAttributes("link").href || "")), "link"],
    ["插入图片", Image, () => input.current?.click()],
  ] as const
  return (
    <>
      <div className="row formatbar wrap">
        {actions.map(([name, MarkIcon, run, mark]) => (
          <Icon
            key={name}
            label={name}
            className={mark && editor.isActive(mark) ? "on" : ""}
            onClick={() => run()}
          >
            <MarkIcon />
          </Icon>
        ))}
        <Menu>
          <Trigger asChild>
            <Ghost size="icon-sm" aria-label="表情">
              <Smile />
            </Ghost>
          </Trigger>
          <Items>
            {["🙂", "😊", "👍", "👏", "🙏", "🎉", "✅"].map((e) => (
              <Item key={e} onSelect={() => chain().insertContent(e).run()}>
                {e}
              </Item>
            ))}
          </Items>
        </Menu>
        <Input
          className="invisibleFile"
          type="file"
          accept="image/png,image/jpeg,image/gif,image/webp"
          aria-label="选择内嵌图片"
          ref={input}
          onChange={(e) => {
            const file = e.target.files?.[0]
            e.target.value = ""
            if (!file) return
            if (
              !["image/png", "image/jpeg", "image/gif", "image/webp"].includes(file.type) ||
              file.size > 4 * 1024 * 1024
            )
              return report("请选用 4 MB 以内的 PNG、JPEG、GIF 或 WebP")
            const reader = new FileReader()
            reader.onload = () =>
              chain()
                .setImage({ src: String(reader.result), alt: file.name })
                .run()
            reader.onerror = () => report("无法加载图片")
            reader.readAsDataURL(file)
          }}
        />
      </div>
      <EditorContent editor={editor} className="bodyText richEdit" />
      {link !== undefined && (
        <Modal
          title="插入链接"
          close={() => edit(undefined)}
          footer={
            <>
              <Line
                onClick={() => {
                  chain().extendMarkRange("link").unsetLink().run()
                  edit(undefined)
                }}
              >
                移除链接
              </Line>
              <Button
                onClick={() => {
                  try {
                    const url = new URL(link)
                    if (!["https:", "http:"].includes(url.protocol)) throw Error()
                    if (editor.state.selection.empty && !editor.isActive("link"))
                      chain()
                        .insertContent({
                          type: "text",
                          text: link,
                          marks: [{ type: "link", attrs: { href: url.href } }],
                        })
                        .run()
                    else chain().extendMarkRange("link").setLink({ href: url.href }).run()
                    edit(undefined)
                  } catch {
                    report("请输入有效的 HTTP 或 HTTPS 地址")
                  }
                }}
              >
                确定
              </Button>
            </>
          }
        >
          <Field name="网址" value={link} set={edit} placeholder="https://" />
        </Modal>
      )}
    </>
  )
}
