use crate::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use lettre::{
    Message, Transport,
    message::{Attachment, Mailbox, MultiPart, SinglePart, header::ContentType},
};
use rusqlite::{OptionalExtension, params};

#[derive(serde::Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum SendMode {
    Draft,
    Send,
    Schedule,
    Approve,
    EditPending,
}
fn clean(s: &str) -> bool {
    !s.chars().any(char::is_control)
}
fn recipients(s: &str) -> Result<Vec<Mailbox>> {
    s.split([',', ';', '，', '；'])
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(|x| {
            x.parse()
                .map_err(|_| Error::Invalid("收件地址无效，请用逗号隔开邮箱"))
        })
        .collect()
}
fn build(m: &Mail) -> Result<Message> {
    compose(m, false, false)
}

pub(crate) fn for_append(m: &Mail, draft: bool) -> Result<Vec<u8>> {
    Ok(compose(m, true, draft)?.formatted())
}
fn compose(m: &Mail, archive: bool, draft: bool) -> Result<Message> {
    let to = recipients(&m.to)?;
    if !draft && to.is_empty() {
        return Err(Error::Invalid("请填写收件人"));
    }
    let mut msg = Message::builder()
        .from(
            m.account
                .parse()
                .map_err(|_| Error::Invalid("发件地址无效"))?,
        )
        .subject(&m.subject);
    if !m.meta.message_id.is_empty() {
        if !replica::safe_id(&m.meta.message_id) {
            return Err(Error::Invalid("邮件标识无效"));
        }
        msg = msg.message_id(Some(format!("<{}>", m.meta.message_id)));
    }
    if let Some(parent) = m.meta.references.last() {
        msg = msg.in_reply_to(format!("<{parent}>")).references(
            m.meta
                .references
                .iter()
                .map(|v| format!("<{v}>"))
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    if archive {
        msg = msg.keep_bcc();
        if draft {
            // IMAP APPEND needs the MIME body only. An explicit unused envelope permits a blank To.
            let from = m
                .account
                .parse()
                .map_err(|_| Error::Invalid("发件地址无效"))?;
            let envelope = lettre::address::Envelope::new(None, vec![from])
                .map_err(|_| Error::Invalid("无法生成草稿"))?;
            msg = msg.envelope(envelope);
        }
        if m.time > 0 {
            msg = msg.date(std::time::UNIX_EPOCH + std::time::Duration::from_secs(m.time as u64));
        }
    }
    for addr in to {
        msg = msg.to(addr)
    }
    for addr in recipients(&m.cc)? {
        msg = msg.cc(addr)
    }
    for addr in recipients(&m.bcc)? {
        msg = msg.bcc(addr)
    }
    let plain = SinglePart::plain(m.body.clone());
    let alternative = || MultiPart::alternative_plain_html(m.body.clone(), m.meta.html.clone());
    let result = if m.files.is_empty() {
        if m.meta.html.is_empty() {
            msg.singlepart(plain)
        } else {
            msg.multipart(alternative())
        }
    } else {
        let mut parts = if m.meta.html.is_empty() {
            MultiPart::mixed().singlepart(plain)
        } else {
            MultiPart::mixed().multipart(alternative())
        };
        for f in &m.files {
            let bytes = STANDARD
                .decode(&f.data)
                .map_err(|_| Error::Invalid("附件数据无效"))?;
            let mime = ContentType::parse("application/octet-stream")
                .map_err(|_| Error::Invalid("附件类型无效"))?;
            parts = parts.singlepart(Attachment::new(f.name.clone()).body(bytes, mime))
        }
        msg.multipart(parts)
    };
    result.map_err(|_| Error::Invalid("邮件格式有误"))
}
pub(crate) fn prepare(d: Draft, a: &Account, folder: &str, agent: String) -> Result<Mail> {
    if [&d.subject, &d.to, &d.cc, &d.bcc].iter().any(|v| !clean(v))
        || d.files
            .iter()
            .any(|f| !clean(&f.name) || f.name.contains(['/', '\\', '"']))
    {
        return Err(Error::Invalid("标题、地址或附件名含非法字符"));
    }
    if d.files.len() > 50
        || d.files.iter().map(|f| f.data.len()).sum::<usize>() > 34 * 1024 * 1024
        || d.body.len() > 8 * 1024 * 1024
    {
        return Err(Error::Invalid("邮件过大，附件请控制在 25 MB 内"));
    }
    let mut meta = d.meta;
    meta.message_id = format!(
        "{}@{}",
        unique(),
        a.email.split_once('@').map_or("zmail.invalid", |v| v.1)
    );
    meta.reply_to.clear();
    if meta.html.len() > 12 * 1024 * 1024
        || meta.references.len() > 50
        || meta.references.iter().any(|v| !replica::safe_id(v))
    {
        return Err(Error::Invalid("邮件引用或富文本格式无效"));
    }
    Ok(Mail {
        meta,
        id: if d.id.is_empty() { unique() } else { d.id },
        folder: folder.into(),
        account: a.email.clone(),
        sender: a.name.clone(),
        address: a.email.clone(),
        to: d.to,
        cc: d.cc,
        bcc: d.bcc,
        subject: d.subject,
        body: d.body,
        time: if folder == "later" { d.when } else { now() },
        files: d.files,
        agent,
        ..Default::default()
    })
}
impl Store {
    pub fn submit(&mut self, d: Draft, mode: SendMode) -> Result<String> {
        let (a, _) = self.account(&d.account)?;
        let pending = matches!(mode, SendMode::Approve | SendMode::EditPending);
        let folder = match mode {
            SendMode::Draft => "drafts",
            SendMode::Schedule => "later",
            SendMode::EditPending => "pending",
            _ => "sending",
        };
        if folder == "later" && d.when <= now() {
            return Err(Error::Invalid("定时发送时间必须晚于当前时间"));
        }
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let (agent, grant) = if pending {
            let row:(String,String,String)=tx.query_row("SELECT m.agent,m.grantId,m.account FROM messages m JOIN agents g ON g.id=m.grantId WHERE m.id=? AND m.folder='pending' AND g.draft=1",[&d.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.ok_or(Error::Denied)?;
            if row.2 != d.account {
                return Err(Error::Denied);
            }
            (row.0, Some(row.1))
        } else {
            (String::new(), None)
        };
        if !d.id.is_empty() {
            if !pending {
                if tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM changes WHERE id=? AND phase<>'')",
                    [&d.id],
                    |r| r.get::<_, bool>(0),
                )? {
                    return Err(Error::Invalid("草稿正在同步或上传结果待核实，请稍后再编辑"));
                }
                replica::retire(&tx, &d.id)?;
            }
            let guard = if pending {
                "folder='pending'"
            } else {
                "folder IN ('drafts','failed') AND agent='' AND hidden=0"
            };
            if tx.execute(
                &format!("DELETE FROM messages WHERE id=? AND account=? AND {guard}"),
                params![d.id, d.account],
            )? != 1
            {
                return Err(Error::Conflict);
            }
        }
        let mail = prepare(d, &a, folder, agent)?;
        if mode != SendMode::Draft {
            build(&mail)?;
        }
        store::insert(&tx, &mail, None, grant.as_deref())?;
        if mode == SendMode::Draft && a.sync.folders.iter().any(|v| v == "drafts") {
            replica::upload(&tx, &mail.id, "drafts")?;
        }
        if pending {
            store::log(
                &tx,
                &mail.account,
                "本机用户",
                if mode == SendMode::Approve {
                    "批准发信"
                } else {
                    "修改拟稿"
                },
                &mail.id,
            )?
        }
        tx.commit()?;
        if folder == "sending" {
            self.deliver(&mail)?;
        }
        Ok(mail.id)
    }
    fn deliver(&mut self, m: &Mail) -> Result<()> {
        let result = (|| -> Result<()> {
            if m.account == DEMO {
                return Ok(());
            }
            let (a, key) = self.account(&m.account)?;
            let msg = build(m)?;
            let password = oauth::access(&a, &key)?;
            network::smtp(&a, &password)?
                .send(&msg)
                .map_err(|_| Error::Uncertain)?;
            Ok(())
        })();
        let tx = self.0.transaction()?;
        let (folder, action) = if result.is_ok() {
            (
                "sent",
                if m.account == DEMO {
                    "示例发送（未联网）"
                } else {
                    "已提交发件服务器"
                },
            )
        } else {
            ("failed", "发送失败，请核对发件箱")
        };
        if tx.execute(
            "UPDATE messages SET folder=?,time=? WHERE id=? AND folder='sending'",
            params![folder, now(), m.id],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        if folder == "sent" && m.account != DEMO {
            let config: String = tx.query_row(
                "SELECT config FROM accounts WHERE email=?",
                [&m.account],
                |r| r.get(0),
            )?;
            let a: Account = serde_json::from_str(&config)?;
            if a.sync.folders.iter().any(|f| f == "sent") {
                replica::upload(&tx, &m.id, "sent")?
            }
        }
        store::log(&tx, &m.account, "ZMail", action, &m.id)?;
        tx.commit()?;
        result
    }
    pub fn recover_outbox(&self) -> Result<()> {
        self.0.execute(
            "UPDATE messages SET folder='failed' WHERE folder='sending'",
            [],
        )?;
        Ok(())
    }
    pub fn dispatch_due(&mut self) -> Result<bool> {
        let Some(id)=self.0.query_row("SELECT id FROM messages WHERE folder='later' AND time<=? AND agent='' ORDER BY time LIMIT 1",[now()],|r|r.get::<_,String>(0)).optional()? else{return Ok(false)};
        let mut m = self.message(&id)?;
        for (pos, f) in m.files.iter_mut().enumerate() {
            *f = self.file(&id, pos as u32)?
        }
        if self.0.execute(
            "UPDATE messages SET folder='sending' WHERE id=? AND folder='later' AND time<=?",
            params![id, now()],
        )? != 1
        {
            return Ok(false);
        }
        self.deliver(&m)?;
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduled_delivery_and_recovery_do_not_repeat() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("scheduled.sqlite3")).unwrap();
        db.demo().unwrap();
        let draft = Draft {
            account: DEMO.into(),
            to: "test@example.org".into(),
            body: "scheduled".into(),
            when: now() + 500,
            ..Default::default()
        };
        let id = db.submit(draft, SendMode::Schedule).unwrap();
        db.0.execute("UPDATE messages SET time=unixepoch()-1 WHERE id=?", [&id])
            .unwrap();
        assert!(db.dispatch_due().unwrap());
        assert!(!db.dispatch_due().unwrap());
        assert_eq!(db.message(&id).unwrap().folder, "sent");
        db.0.execute("UPDATE messages SET folder='sending' WHERE id=?", [&id])
            .unwrap();
        db.recover_outbox().unwrap();
        assert_eq!(db.message(&id).unwrap().folder, "failed");
        assert!(!db.dispatch_due().unwrap());
    }
    #[test]
    fn smtp_loopback_preserves_text_and_attachments() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = socket.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let input = BufReader::new(stream.try_clone().unwrap());
            stream.write_all(b"220 local test\r\n").unwrap();
            let mut reading = false;
            let mut data = String::new();
            for line in input.lines() {
                let line = line.unwrap();
                if reading && line != "." {
                    data += &line;
                    data += "\r\n";
                    continue;
                }
                if reading {
                    stream.write_all(b"250 accepted\r\n").unwrap();
                    break;
                }
                if line == "DATA" {
                    reading = true;
                    stream.write_all(b"354 ready\r\n").unwrap()
                } else {
                    stream.write_all(b"250 localhost\r\n").unwrap()
                }
            }
            data
        });
        let m = Mail {
            account: DEMO.into(),
            to: "fixture@example.org".into(),
            subject: "本机验证".into(),
            body: "附件测试".into(),
            files: vec![File {
                name: "list.csv".into(),
                size: 3,
                data: STANDARD.encode(b"1,2"),
            }],
            ..Default::default()
        };
        // This fixture can only talk to its own ephemeral loopback listener.
        let client = lettre::SmtpTransport::builder_dangerous("127.0.0.1")
            .port(port)
            .build();
        client.send(&build(&m).unwrap()).unwrap();
        let data = server.join().unwrap();
        let mail = mail_parser::MessageParser::default()
            .parse(data.as_bytes())
            .unwrap();
        assert_eq!(mail.subject(), Some("本机验证"));
        assert!(mail.body_text(0).unwrap().contains("附件测试"));
        assert_eq!(
            mail.attachments().next().unwrap().decoded().as_ref(),
            b"1,2"
        );
    }
    #[test]
    fn bcc_is_envelope_only() {
        let msg = build(&Mail {
            account: DEMO.into(),
            to: "a@example.org".into(),
            bcc: "b@example.org".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(msg.envelope().to().len(), 2);
        assert!(!String::from_utf8_lossy(&msg.formatted()).contains("b@example.org"));
    }
}
