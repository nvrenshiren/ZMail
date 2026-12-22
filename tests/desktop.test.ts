import {it, expect} from "vitest"
import {newAccount,defaultSender,providers,blank,DEMO,type Settings} from "../src/data"
import {createHash} from "node:crypto"
import {readFileSync} from "node:fs"
import sources from "../src/shadcn/sources.json"
it("provisions independent policies for addresses of the same provider",()=>{
 const a=newAccount("tencent"),b=newAccount("tencent")
 a.sync.period=10
 a.sync.folders.length=0
 expect(b.sync.period).toBe(5)
 expect(b.sync.folders).toEqual(["inbox","sent","drafts","archive","trash"])
 expect(b.smtpPort).toBe(465)
 expect(a.imap).toBe(b.imap)
})
it("offers an HTTPS guide for each named provider",()=>{
 const supported=providers.filter(v=>v.id!=="other")
 expect(supported).toHaveLength(8)
 for(const p of supported){
  expect(new URL(p.url).protocol).toBe("https:")
  const a=newAccount(p.id)
  expect(a.imap).toContain(".")
  expect(a.startTls).toBe(a.smtpPort===587)
 }
 expect(newAccount("outlook").imap).toBe("outlook.office365.com")
})
it("never chooses the demo sender by default if a real address is bound",()=>{
 const s={accounts:[{email:DEMO},{email:"a@example.org"},{email:"b@example.org"}],prefs:{options:{}}} as Settings
 expect(defaultSender(s,"")).toBe("a@example.org")
 s.prefs.options.sender="b@example.org"
 expect(defaultSender(s,"")).toBe("b@example.org")
 expect(blank(defaultSender(s,"a@example.org")).account).toBe("a@example.org")
})
it("keeps all design-system originals byte-identical",()=>{
 for(const f of sources.copies){
  expect(createHash("sha256").update(readFileSync("src/shadcn/"+f.copy)).digest("hex").toUpperCase()).toBe(f.sha256)
 }
})
