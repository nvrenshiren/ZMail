import { isValidElement } from "react"
import type { ReactNode as Node, ComponentProps } from "react"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Checkbox } from "@/components/ui/checkbox"
import { Switch } from "@/components/ui/switch"
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog"
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Select, SelectTrigger, SelectValue, SelectItem, SelectContent } from "@/components/ui/select"
import { Avatar } from "@/components/ui/avatar"
import { Alert } from "@/components/ui/alert"
import { Info, ChevronLeft, ChevronRight } from "lucide-react"
export { Button, Input, Label, Checkbox, Switch, Avatar }
export { Textarea } from "@/components/ui/textarea"
export { Separator } from "@/components/ui/separator"
export { Badge } from "@/components/ui/badge"
export {
  DropdownMenu as Menu,
  DropdownMenuTrigger as Trigger,
  DropdownMenuContent as Items,
  DropdownMenuItem as Item,
  DropdownMenuSeparator as Divider,
} from "@/components/ui/dropdown-menu"
type Slot = { children?: Node }
type Btn = ComponentProps<typeof Button>
export function Ghost(props: Btn) {
  return <Button variant="ghost" {...props} />
}
export function Line(props: Btn) {
  return <Button variant="outline" {...props} />
}
export function Link(props: Btn) {
  return <Button variant="link" {...props} />
}
export function Icon({ label, ...props }: Btn & { label: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button variant="ghost" size="icon-sm" aria-label={label} {...props} />
      </TooltipTrigger>
      <TooltipContent sideOffset={4}>{label}</TooltipContent>
    </Tooltip>
  )
}
export function Face({ name, idx = 0 }: { name: string; idx?: number }) {
  return <Avatar className={"tone" + (idx % 5)}>{name.trim()[0] || "邮"}</Avatar>
}
export function Notice({ children, warn }: Slot & { warn?: boolean }) {
  return (
    <Alert className={warn ? "warn notice" : "notice"}>
      <Info size={17} />
      <div>{children}</div>
    </Alert>
  )
}
export function Head({ name, sub, children }: Slot & { name: string; sub?: Node }) {
  return (
    <div className="pageHead">
      <div>
        <h1>{name}</h1>
        {sub && <p>{sub}</p>}
      </div>
      <div className="row">{children}</div>
    </div>
  )
}
export function Row({ title, sub, children }: Slot & { title: Node; sub?: Node }) {
  return (
    <div className="prefRow">
      <div>
        {title}
        {sub && <small>{sub}</small>}
      </div>
      <div className="row">{children}</div>
    </div>
  )
}
export function Field({
  name,
  value,
  set,
  ...props
}: Omit<ComponentProps<typeof Input>, "value" | "onChange"> & {
  name: string
  value: string
  set: (v: string) => void
}) {
  return (
    <Label className="field">
      {name}
      <Input aria-label={name} value={value} onChange={(e) => set(e.target.value)} {...props} />
    </Label>
  )
}
export function Check({ name, on, set }: { name: string; on: boolean; set: (v: boolean) => void }) {
  return (
    <Label className="check">
      <Checkbox checked={on} onCheckedChange={(v) => set(v === true)} />
      {name}
    </Label>
  )
}
// Prefer breaking at the domain boundary without inserting characters into
// copied addresses or changing Radix's text for type-ahead selection.
export function AddressText({ text }: { text: string }) {
  const at = text.lastIndexOf("@")
  if (at < 1) return text
  return (
    <span className="addressText">
      {text.slice(0, at)}
      <wbr />
      {text.slice(at)}
    </span>
  )
}
export function Pick({
  name,
  value,
  set,
  items,
  disabled,
  inline = false,
}: {
  name: string
  value: string
  set: (v: string) => void
  items: [string, string][]
  disabled?: boolean
  inline?: boolean
}) {
  const selected = items.find(([id]) => id === value)?.[1]
  const body = (
    <Select value={value || "__all"} disabled={disabled} onValueChange={(v) => set(v === "__all" ? "" : v)}>
      <SelectTrigger aria-label={name} title={selected}>
        <SelectValue>{selected}</SelectValue>
      </SelectTrigger>
      <SelectContent position="popper" sideOffset={2} collisionPadding={12}>
        {items.map(([id, t]) => (
          <SelectItem key={id} value={id || "__all"}>
            <AddressText text={t} />
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
  return inline ? (
    body
  ) : (
    <div className="field">
      <Label>{name}</Label>
      {body}
    </div>
  )
}
export function Segments({
  items,
  value,
  onChange,
}: {
  items: [string, Node][]
  value: string
  onChange: (v: string) => void
}) {
  return (
    <Tabs className="segments" value={value} onValueChange={onChange}>
      <TabsList variant="line">
        {items.map(([id, node]) => (
          <TabsTrigger key={id} value={id}>
            {node}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  )
}
export function Modal({
  title,
  sub,
  children,
  footer,
  close,
  width = 540,
}: Slot & { title: string; sub?: Node; footer?: Node; close: () => void; width?: number }) {
  return (
    <Dialog
      open
      onOpenChange={(v) => {
        if (!v) close()
      }}
    >
      <DialogContent className="modal" style={{ width }} aria-describedby={undefined}>
        <div>
          <DialogTitle>{title}</DialogTitle>
          {sub && <p>{typeof sub === "string" ? <AddressText text={sub} /> : sub}</p>}
        </div>
        <div className="modalBody">{children}</div>
        {footer && <footer>{footer}</footer>}
      </DialogContent>
    </Dialog>
  )
}
export function Grid({ head, rows }: { head: string[]; rows: Node[][] }) {
  return (
    <div className="gridTable" data-columns={head.length}>
      <Table>
        <TableHeader>
          <TableRow>
            {head.map((t) => (
              <TableHead key={t}>{t}</TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((r) => (
            <TableRow key={r.map((c) => (isValidElement(c) ? c.key : String(c))).join("|")}>
              {r.map((c, j) => (
                <TableCell key={head[j]} data-heading={head[j]}>
                  {c}
                </TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {!rows.length && <div className="empty">暂无记录</div>}
    </div>
  )
}
export function Pager({
  offset,
  total,
  limit = 40,
  set,
}: {
  offset: number
  total: number
  limit?: number
  set: (n: number) => void
}) {
  return (
    <div className="row pager">
      <small>共 {total} 项</small>
      <span className="grow" />
      <Line
        size="icon-sm"
        aria-label="上一页"
        disabled={!offset}
        onClick={() => set(Math.max(0, offset - limit))}
      >
        <ChevronLeft />
      </Line>
      <small>
        {1 + Math.floor(offset / limit)} / {Math.max(1, Math.ceil(total / limit))}
      </small>
      <Line
        size="icon-sm"
        aria-label="下一页"
        disabled={offset + limit >= total}
        onClick={() => set(offset + limit)}
      >
        <ChevronRight />
      </Line>
    </div>
  )
}
