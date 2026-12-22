use crate::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{OptionalExtension, params};
pub(crate) fn credential(id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new("com.whzhuke.zmail", id).map_err(|_| Error::Credential)
}
pub(crate) fn log(
    db: &Connection,
    account: &str,
    actor: &str,
    action: &str,
    target: &str,
) -> Result<()> {
    db.execute(
        "INSERT INTO audit(time,account,actor,action,target) VALUES(?,?,?,?,?)",
        params![now(), account, actor, action, target],
    )?;
    Ok(())
}
pub(crate) fn insert(
    db: &Connection,
    m: &Mail,
    remote: Option<&str>,
    grant: Option<&str>,
) -> Result<()> {
    db.execute("INSERT INTO messages(id,account,remote,folder,sender,address,recipient,cc,bcc,subject,body,time,unread,starred,todo,label,agent,grantId) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",params![m.id,m.account,remote,m.folder,m.sender,m.address,m.to,m.cc,m.bcc,m.subject,m.body,m.time,m.unread,m.starred,m.todo,m.label,m.agent,grant])?;
    db.execute(
        "UPDATE messages SET wire=?,threadKey=?,meta=? WHERE id=?",
        params![
            m.meta.message_id,
            m.meta.root(),
            serde_json::to_string(&m.meta)?,
            m.id
        ],
    )?;
    for (pos, f) in m.files.iter().enumerate() {
        let (kind, format) = crate::query::classify(&f.name);
        let bytes = if remote.is_some() && f.data.is_empty() && f.size > 0 {
            None
        } else {
            Some(
                STANDARD
                    .decode(&f.data)
                    .map_err(|_| Error::Invalid("附件内容损坏"))?,
            )
        };
        db.execute(
            "INSERT INTO attachments(id,pos,name,data,size,kind,format) VALUES(?,?,?,?,?,?,?)",
            params![
                m.id,
                pos as u32,
                f.name,
                bytes,
                bytes.as_ref().map_or(f.size, Vec::len) as i64,
                kind,
                format
            ],
        )?;
    }
    Ok(())
}
fn valid_period(n: u16) -> bool {
    matches!(n, 1 | 3 | 5 | 10 | 15 | 30 | 60)
}
fn validate(a: &Account) -> Result<()> {
    let p = &a.sync;
    if a.email.parse::<lettre::Address>().is_err()
        || a.email.contains(['\r', '\n'])
        || a.name.trim().is_empty()
    {
        return Err(Error::Invalid("请输入有效邮箱地址和账户名称"));
    }
    let mut used = std::collections::HashSet::new();
    for (kind, name) in &p.mapping {
        if !matches!(
            kind.as_str(),
            "archive" | "spam" | "trash" | "sent" | "drafts"
        ) || name.is_empty()
            || name.eq_ignore_ascii_case("INBOX")
            || !used.insert(name)
            || name
                .chars()
                .any(|c| c.is_control() || matches!(c, '"' | '\\'))
            || a.provider == "gmail"
        {
            return Err(Error::Invalid("请为每个用途选择不同的服务器文件夹"));
        }
    }
    if !valid_period(p.period)
        || !matches!(p.mode.as_str(), "default" | "manual" | "custom")
        || !matches!(p.files.as_str(), "demand" | "small" | "all")
        || p.folders.is_empty()
        || p.folders.iter().any(|v| {
            !matches!(
                v.as_str(),
                "inbox" | "sent" | "drafts" | "archive" | "trash" | "spam"
            )
        })
    {
        return Err(Error::Invalid("同步参数无效，请至少选择一个文件夹"));
    }
    Ok(())
}
impl Store {
    pub fn prefs(&self) -> Result<Prefs> {
        let v: Option<String> = self
            .0
            .query_row("SELECT value FROM prefs WHERE id=1", [], |r| r.get(0))
            .optional()?;
        Ok(v.map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default())
    }
    pub fn save_prefs(&mut self, p: Prefs) -> Result<()> {
        if !valid_period(p.period) || p.retry > 3 || !p.options.is_object() {
            return Err(Error::Invalid("请检查设置"));
        }
        let old = self.prefs()?;
        let tx = self.0.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO prefs(id,value) VALUES(1,?)",
            [serde_json::to_string(&p)?],
        )?;
        if p.enabled != old.enabled || p.period != old.period {
            tx.execute("UPDATE accounts SET nextAt=0 WHERE error='' AND (?1 OR json_extract(config,'$.sync.mode')='default')",[p.enabled!=old.enabled])?;
        }
        for label in old.labels.iter().filter(|s| !p.labels.contains(s)) {
            tx.execute("UPDATE messages SET label='' WHERE label=?", [label])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut stmt = self.0.prepare(
            "SELECT config,coalesce(synced,0),nextAt,error,retries FROM accounts ORDER BY rowid",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = vec![];
        while let Some(r) = rows.next()? {
            let mut a: Account = serde_json::from_str(&r.get::<_, String>(0)?)?;
            a.synced = r.get(1)?;
            a.next_at = r.get(2)?;
            a.error = r.get(3)?;
            a.retries = r.get(4)?;
            out.push(a);
        }
        Ok(out)
    }
    pub fn prepare_startup(&self) -> Result<()> {
        let p = self.prefs()?;
        if let Some(days @ (30 | 90)) = p.options["retention"].as_i64() {
            self.0.execute("UPDATE attachments SET data=NULL WHERE size>0 AND data IS NOT NULL AND cachedAt < unixepoch()-?*86400 AND id IN (SELECT id FROM messages WHERE remote IS NOT NULL AND hidden=0 AND id NOT IN (SELECT id FROM changes))",[days])?;
        }
        if !p.startup {
            for a in self.accounts()? {
                if a.synced != 0 && a.error.is_empty() && a.next_at <= now() {
                    self.0.execute(
                        "UPDATE accounts SET nextAt=? WHERE email=?",
                        params![now() + a.period(&p), a.email],
                    )?;
                }
            }
        }
        Ok(())
    }
    pub fn rebuild(&self) -> Result<()> {
        self.0.execute_batch(
            "INSERT INTO mailSearch(mailSearch) VALUES('rebuild'); REINDEX; PRAGMA optimize;",
        )?;
        Ok(())
    }
    pub fn clear_remote_cache(&self) -> Result<usize> {
        Ok(self.0.execute("UPDATE attachments SET data=NULL WHERE size>0 AND data IS NOT NULL AND id IN (SELECT id FROM messages WHERE remote IS NOT NULL AND hidden=0 AND id NOT IN (SELECT id FROM changes))",[])?)
    }
    pub(crate) fn account(&self, email: &str) -> Result<(Account, String)> {
        let (config, id): (String, String) = self
            .0
            .query_row(
                "SELECT config,credential FROM accounts WHERE email=?",
                [email],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::Invalid("请先绑定这个邮箱"))?;
        Ok((serde_json::from_str(&config)?, id))
    }
    pub fn settings(&self) -> Result<Settings> {
        let agents = self
            .0
            .prepare("SELECT id,name,draft FROM agents ORDER BY rowid DESC")?
            .query_map([], |r| {
                Ok(Agent {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    draft: r.get(2)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let audit = self
            .0
            .prepare(
                "SELECT time,account,actor,action,target FROM audit ORDER BY seq DESC LIMIT 100",
            )?
            .query_map([], |r| {
                Ok(Event {
                    time: r.get(0)?,
                    account: r.get(1)?,
                    actor: r.get(2)?,
                    action: r.get(3)?,
                    target: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let executable = std::env::current_exe()
            .map(|p| {
                let suffix = std::env::consts::EXE_SUFFIX;
                let version = env!("CARGO_PKG_VERSION");
                let file = if p.file_name().is_some_and(|f| {
                    f.to_string_lossy()
                        .ends_with(&format!("-v{version}{suffix}"))
                }) {
                    format!("zmail-mcp-v{version}{suffix}")
                } else {
                    format!("zmail-mcp{suffix}")
                };
                p.with_file_name(file).to_string_lossy().into_owned()
            })
            .unwrap_or_default();
        let storage=self.0.query_row("SELECT coalesce((SELECT sum(length(CAST(body AS BLOB))) FROM messages),0),coalesce((SELECT sum(length(data)) FROM attachments),0),(SELECT page_count FROM pragma_page_count)*(SELECT page_size FROM pragma_page_size)",[],|r|Ok([r.get(0)?,r.get(1)?,r.get(2)?]))?;
        Ok(Settings {
            agents,
            audit,
            accounts: self.accounts()?,
            prefs: self.prefs()?,
            executable,
            home: std::env::var("ZMAIL_HOME").ok(),
            changes: self.pending_changes()?,
            conversations: self.questions(None)?,
            storage,
            oauth: oauth::configured(),
        })
    }
    pub fn update(&mut self, input: Account) -> Result<()> {
        let (mut a, key) = self.account(&input.email)?;
        let changed = a.sync.days != input.sync.days || a.sync.mapping != input.sync.mapping;
        a.name = input.name;
        a.signature = input.signature;
        a.sync = input.sync;
        validate(&a)?;
        let tx = self.0.transaction()?;
        if changed {
            tx.execute("DELETE FROM cursors WHERE account=?", [&a.email])?;
        }
        if tx.execute(
            "UPDATE accounts SET config=?,nextAt=0 WHERE credential=?",
            params![serde_json::to_string(&a)?, key],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        tx.commit()?;
        Ok(())
    }
    pub fn bind(&mut self, mut a: Account, password: String, renew: bool) -> Result<()> {
        a.email = a.email.trim().to_lowercase();
        validate(&a)?;
        if a.email == DEMO
            || a.provider == "demo"
            || a.smtp_port == 0
            || a.imap_port == 0
            || [&a.imap, &a.smtp].iter().any(|s| {
                s.is_empty()
                    || !s
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            })
        {
            return Err(Error::Invalid("请检查服务器地址和端口"));
        }
        let old = self
            .0
            .query_row(
                "SELECT credential FROM accounts WHERE email=?",
                [&a.email],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        if old.is_some() != renew {
            return Err(Error::Invalid("地址已绑定或账户已移除，请检查邮箱地址"));
        }
        if renew {
            let (saved, _) = self.account(&a.email)?;
            a.name = saved.name;
            a.sync = saved.sync;
            a.signature = saved.signature;
            if saved.imap != a.imap || saved.smtp != a.smtp || saved.provider != a.provider {
                return Err(Error::Invalid("重新授权时不可更换服务器"));
            }
        }
        let (secret, access) = if a.oauth {
            authorize(&a)?
        } else {
            if password.is_empty() {
                return Err(Error::Invalid("请输入客户端授权码"));
            }
            (password.clone(), password)
        };
        network::verify(&a, &access)?;
        let id = unique();
        let entry = credential(&id)?;
        let json = serde_json::to_string(&a)?;
        entry.set_password(&secret).map_err(|_| Error::Credential)?;
        let result = if let Some(old_id) = &old {
            self.0.execute("UPDATE accounts SET config=?,credential=?,nextAt=0,error='',retries=0 WHERE credential=?",params![json,id,old_id])
        } else {
            self.0.execute(
                "INSERT INTO accounts(email,config,credential) VALUES(?,?,?)",
                params![a.email, json, id],
            )
        };
        if !matches!(result, Ok(1)) {
            let _ = entry.delete_credential();
            result?;
            return Err(Error::Conflict);
        }
        if let Some(old_id) = old {
            credential(&old_id)?
                .delete_credential()
                .map_err(|_| Error::Invalid("重新授权成功，但旧凭据未清理，请检查系统凭据库"))?
        }
        Ok(())
    }
    pub fn remove(&mut self, email: &str) -> Result<()> {
        let (_, key) = self.account(email)?;
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE account=? AND folder='sending')",
            [email],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Invalid("邮件正在发送，请稍后再移除账户"));
        }
        if tx.execute("DELETE FROM accounts WHERE credential=?", [&key])? != 1 {
            return Err(Error::Conflict);
        }
        tx.commit()?;
        if email != DEMO
            && !matches!(
                credential(&key)?.delete_credential(),
                Ok(()) | Err(keyring::Error::NoEntry)
            )
        {
            return Err(Error::Invalid(
                "已移除账户，请从系统凭据库清理残留的 ZMail 凭据",
            ));
        }
        Ok(())
    }
    pub fn demo(&mut self) -> Result<()> {
        let a = Account {
            email: DEMO.into(),
            name: "示例邮箱".into(),
            provider: "demo".into(),
            ..Default::default()
        };
        let tx = self.0.transaction()?;
        if tx.execute(
            "INSERT OR IGNORE INTO accounts(email,config,credential,synced) VALUES(?,?,?,?)",
            params![DEMO, serde_json::to_string(&a)?, unique(), now()],
        )? == 0
        {
            return Ok(());
        }
        let files = [
            (
                "活动物料清单.csv",
                b"Item,Count\nBanner,12\nPoster,20".as_slice(),
            ),
            (
                "逐科标志.png",
                include_bytes!("../../public/brand.png").as_slice(),
            ),
            ("会议记录.txt", "会议时间：周四 16:00".as_bytes()),
        ];
        for (i,(name,subject,body)) in [
   ("陈予安","春季发布会视觉方案确认","林舒，你好！\n\n春季发布会的两套主视觉方案和物料清单已整理好，见附件。根据上次讨论，我们保留了两种方向。\n\n1. 方案 A · 山海　以青绿为主色，突出品牌识别，适合主舞台大屏。\n2. 方案 B · 晨光　以暖色调为主，画面更轻快，适合社交媒体。\n\n请在周四 16:00 前确认方向和物料数量，方便我们安排后续制作。\n\n谢谢！\n陈予安"),
   ("许嘉宁","华东区客户回访记录与下周安排","林舒，昨天与星云团队沟通了试用反馈，下周二回访。"),
   ("周远","邀请你参加产品设计周会","明天下午 2 点，我们一起过一下新版工作台。"),
   ("财务中心","11 月差旅报销单已审核通过","本次报销已审核通过，预计三个工作日内到账。"),
   ("陆知遥","回复：品牌素材更新计划","收到，我会在今天下班前同步新版素材。"),
   ("姜玥","年度合作框架协议（修订版）","请审核修订后的第三条与第六条。"),
   ("设计周刊","第 48 期 · 阅读界面中的留白","这一期我们聊聊编辑器与阅读器的边界。"),
   ("江晨","线上工作坊报名确认","已成功报名，欢迎参加。")
  ].iter().enumerate(){
   let items=files.iter().enumerate().filter(|(j,_)|i==0&&*j<2||i==2&&*j==2).map(|(_,(n,b))|File{name:n.to_string(),size:b.len(),data:STANDARD.encode(b)}).collect();
   let m=Mail{id:unique(),meta:Metadata{message_id:format!("demo{i}@zmail.example"),..Default::default()},account:DEMO.into(),folder:"inbox".into(),sender:name.to_string(),address:format!("contact{i}@studio.example"),to:DEMO.into(),subject:subject.to_string(),body:body.to_string(),time:now()-i as i64*2700,unread:i<4,starred:i%3==0,label:if i==0{"项目协作".into()}else{String::new()},files:items,..Default::default()};
   insert(&tx,&m,None,None)?;
  }
        tx.commit()?;
        Ok(())
    }
}
