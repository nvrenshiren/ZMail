import {expect,test} from "vitest"
import {newAccount,summarize} from "../src/data"
import {muted} from "../src/notify"
test("区分服务商留存和延迟补存，账户配置互不影响",()=>{
 const first=newAccount("gmail")
 expect(first.sync.serverSent).toBe(true)
 first.sync.serverSent=false
 expect(newAccount("gmail").sync.serverSent).toBe(true)
 expect(newAccount("outlook").smtp).toBe("smtp-mail.outlook.com")
 expect(newAccount("ali").imap).toBe("imap.qiye.aliyun.com")
 expect(newAccount("apple").startTls).toBe(true)
 expect(newAccount("qq").sync.serverSent).toBe(false)
})
test("摘要优先选择截止信息并排除原邮件引用",()=>{
 expect(summarize("你好，项目组！\n进度表已经整理。请在周五下午三点前核对。")).toBe("请在周五下午三点前核对")
 expect(summarize("本地回复内容\n-------- 原邮件 --------\n请发送附件")).toBe("本地回复内容")
})
test("免打扰跨午夜，早八点恢复通知",()=>{
 const at=(h:number)=>muted({quiet:true},new Date(2026,1,2,h,0))
 expect([at(21),at(22),at(0),at(7),at(8)]).toEqual([false,true,true,true,false])
})
