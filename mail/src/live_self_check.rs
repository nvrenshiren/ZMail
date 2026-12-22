//! Explicit, local-only acceptance test. Never included in either application binary.
//! No recipient input, no personal message content in diagnostics, no automated resend.
use super::*;
#[path = "live_moves.rs"]
mod moves;
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{OpenFlags, OptionalExtension};
use std::{
    thread,
    time::{Duration, Instant},
};

fn wait<T>(step: &str, check: impl Fn() -> Result<Option<T>>) -> Result<T> {
    println!("{step}");
    let start = Instant::now();
    loop {
        if let Some(value) = check()? {
            return Ok(value);
        }
        if start.elapsed().as_secs() >= 120 {
            return Err(Error::Invalid(
                "等待桌面端同步超时。先检查同步状态，不要重复发送",
            ));
        }
        thread::sleep(Duration::from_secs(2));
    }
}

fn verified_inbox(
    session: &mut Session,
    addr: &Address,
    title: &str,
    wire: &str,
) -> Result<(bool, bool)> {
    let (name, validity, uid) = addr;
    if !name.eq_ignore_ascii_case("INBOX") || *uid == 0 || !safe_id(wire) {
        return Err(Error::Conflict);
    }
    writable(session, name, *validity)?;
    let rows = session
        .uid_fetch(uid.to_string(), "(UID BODY.PEEK[HEADER])")
        .map_err(imap_error)?;
    let h = rows
        .iter()
        .find(|r| r.uid == Some(*uid))
        .and_then(|r| r.header().or_else(|| r.body()))
        .and_then(|b| mail_parser::MessageParser::default().parse_headers(b))
        .ok_or(Error::Conflict)?;
    if h.subject() != Some(title) || h.message_id() != Some(wire) {
        return Err(Error::Conflict);
    }
    flags(session, *uid)?.ok_or(Error::Conflict)
}

#[test]
#[ignore = "real mailbox self-delivery, requires an explicit slot, run UUID and action"]
fn self_delivery() -> Result<()> {
    let run = std::env::var("ZMAIL_LIVE_ID")
        .ok()
        .and_then(|s| uuid::Uuid::parse_str(&s).ok())
        .filter(|v| v.get_version_num() == 4)
        .ok_or(Error::Invalid("请指定本次自测的随机 UUID"))?;
    let slot = std::env::var("ZMAIL_LIVE_SLOT")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|s| *s > 0)
        .ok_or(Error::Invalid("请选择测试账户序号"))?;
    let mode = std::env::var("ZMAIL_LIVE_MODE").unwrap_or_default();
    if !matches!(
        mode.as_str(),
        "send-to-self"
            | "verify-existing"
            | "resume-flags"
            | "inspect"
            | "folders-local"
            | "folders-server"
            | "folders-check"
            | "folders-recover"
    ) {
        return Err(Error::Invalid("请明确选择自测或复核"));
    }
    let mut db = Store(Connection::open_with_flags(
        Store::location()?,
        if mode == "inspect" || mode == "folders-check" {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        },
    )?);
    db.0.busy_timeout(Duration::from_secs(5))?;
    db.0.execute_batch("PRAGMA foreign_keys=ON;PRAGMA secure_delete=ON;")?;
    if db
        .0
        .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))?
        != 4
    {
        return Err(Error::Invalid("仅接受已初始化的当前版本邮箱库"));
    }
    let email: String = db.0.query_row(
        "SELECT email FROM accounts WHERE rowid=? AND email<>?",
        params![slot, DEMO],
        |r| r.get(0),
    )?;
    let (a, key) = db.account(&email)?;
    if a.email != email
        || email.parse::<lettre::Address>().is_err()
        || email.contains([',', ';', '，', '；', '<', '>'])
        || !bound(&a, "inbox")
        || a.sync.mode == "manual"
        || !db.prefs()?.enabled
    {
        return Err(Error::Invalid("需使用有效且开启自动收件的本人邮箱"));
    }
    let title = format!("ZMail sync test {run}");
    let body = format!("ZMail 自发自收测试，核对中文、附件和双向同步。无需回复。\r\n{run}");
    let data = STANDARD.encode(run.to_string());
    if mode.starts_with("folders-") {
        return moves::exercise(&mut db, &a, &key, run, &mode);
    }
    let sent: Option<String> = db.0.query_row("SELECT id FROM messages WHERE account=? AND subject=? AND folder IN ('sent','sending','failed') ORDER BY EXISTS(SELECT 1 FROM audit WHERE target=messages.id AND action='已提交发件服务器') DESC, rowid LIMIT 1",params![email,title],|r|r.get(0)).optional()?;
    let id = match (mode.as_str(), sent) {
        ("send-to-self", None) => {
            network::verify(&a, &oauth::access(&a, &key)?)?;
            println!("IMAP and SMTP authenticated. Submitting a single self-addressed message.");
            let draft = Draft {
                subject: title.clone(),
                account: email.clone(),
                to: email.clone(),
                body,
                files: vec![File {
                    name: "zmail-check.txt".into(),
                    size: 36,
                    data: data.clone(),
                }],
                ..Default::default()
            };
            db.submit(draft, SendMode::Send)?
        }
        ("verify-existing" | "resume-flags" | "inspect", Some(id)) => id,
        _ => {
            return Err(Error::Invalid(
                "自测标识已使用或待复核邮件不存在，未提交邮件",
            ));
        }
    };
    let outgoing = db.message(&id)?;
    if outgoing.folder != "sent"
        || outgoing.to != email
        || !outgoing.body.contains(&run.to_string())
    {
        return Err(Error::Invalid("原投递状态未确认，停止测试"));
    }
    let incoming: String = wait("SMTP accepted. Waiting for the desktop inbox.", || {
        Ok(db.0.query_row("SELECT id FROM messages WHERE account=? AND subject=? AND folder='inbox' AND hidden=0 AND remote IS NOT NULL",params![email,title],|r|r.get(0)).optional()?)
    })?;
    let m = db.message(&incoming)?;
    if !m.address.eq_ignore_ascii_case(&email)
        || !m.body.contains("双向同步")
        || !m.body.contains(&run.to_string())
        || m.files.len() != 1
        || m.files[0].name != "zmail-check.txt"
        || mode != "inspect" && db.file(&incoming, 0)?.data != data
    {
        return Err(Error::Invalid(
            "发件身份、正文或附件与自测内容不符，停止写入",
        ));
    }
    println!("Inbox content and sender matched.");
    if mode == "inspect" {
        let mut s = network::connect(&a, &oauth::access(&a, &key)?)?;
        let map = folders::discover(&mut s, &a, true)?;
        let caps = s.capabilities().map_err(imap_error)?;
        println!(
            "MOVE={} UIDPLUS={} SPECIAL-USE={} ID={}",
            caps.has_str("MOVE"),
            caps.has_str("UIDPLUS"),
            caps.has_str("SPECIAL-USE"),
            caps.has_str("ID")
        );
        for (folder, msg) in [("inbox", &m), ("sent", &outgoing)] {
            let name = path(&map, folder)?;
            let addr = find(&mut s, &name, &msg.meta.message_id, a.provider == "qq")?
                .ok_or(Error::Invalid("服务商未找到测试邮件标识"))?;
            let expected: String = db.0.query_row(
                "SELECT remote FROM messages WHERE id=? AND hidden=0",
                [&msg.id],
                |r| r.get(0),
            )?;
            if serde_json::from_str::<Address>(&expected)? != addr {
                return Err(Error::Conflict);
            }
            let on_server = flags(&mut s, addr.2)?.ok_or(Error::Conflict)?;
            println!(
                "{folder}: UID and message ID verified. Same flags: {}",
                on_server == (msg.unread, msg.starred)
            );
            if on_server != (msg.unread, msg.starred) {
                return Err(Error::Invalid("服务端和本机的标记不同"));
            }
        }
        println!("Archive mapping: {}", map.contains_key("archive"));
        let _ = s.logout();
        return Ok(());
    }
    if mode == "verify-existing" && outgoing.pending_sync {
        let safe:bool=db.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM changes WHERE id=?1 AND upload='sent' AND phase='append')
             AND NOT EXISTS(SELECT 1 FROM changes c JOIN messages m USING(id) WHERE m.account=?2 AND c.id<>?1)
             AND NOT EXISTS(SELECT 1 FROM obsolete WHERE account=?2)",
            params![id,email], |r|r.get(0))?;
        if !safe {
            return Err(Error::Conflict);
        }
        let sync = db.sync(&email)?;
        if sync.errors != 0 || db.message(&id)?.pending_sync {
            return Err(Error::Invalid("发件副本待核对，未再次发信"));
        }
        println!("Existing server copy reconciled, without another submission.");
    }
    let remote: String =
        db.0.query_row("SELECT remote FROM messages WHERE id=?", [&incoming], |r| {
            r.get(0)
        })?;
    let addr: Address = serde_json::from_str(&remote)?;
    if db.message(&incoming)?.pending_sync {
        wait("Waiting for prior local updates.", || {
            Ok((!db.message(&incoming)?.pending_sync).then_some(()))
        })?;
    }
    let mut initial = network::connect(&a, &oauth::access(&a, &key)?)?;
    let current = verified_inbox(&mut initial, &addr, &title, &m.meta.message_id)?;
    let _ = initial.logout();
    let inverse = (!current.0, !current.1);
    let (before, desired) = if mode == "resume-flags" {
        // Only for a run interrupted after both toggles were already verified.
        if (m.unread, m.starred) != current {
            return Err(Error::Conflict);
        }
        (inverse, current)
    } else {
        db.change(
            vec![incoming.clone()],
            "starred",
            if inverse.1 { "1" } else { "0" },
        )?;
        db.change(
            vec![incoming.clone()],
            "unread",
            if inverse.0 { "1" } else { "0" },
        )?;
        wait("Waiting for desktop flag push.", || {
            Ok((!db.message(&incoming)?.pending_sync).then_some(()))
        })?;
        (current, inverse)
    };
    // An IMAP session opened before the other connection's STORE can return
    // stale flags. Always verify with an independent post-commit connection.
    let check = |expected| -> Result<Session> {
        for delay in [0, 1, 3] {
            thread::sleep(Duration::from_secs(delay));
            let mut fresh = network::connect(&a, &oauth::access(&a, &key)?)?;
            if verified_inbox(&mut fresh, &addr, &title, &m.meta.message_id)? == expected {
                return Ok(fresh);
            }
            let _ = fresh.logout();
        }
        Err(Error::Invalid("新连接复核后服务器与客户端的标记仍不同"))
    };
    let mut independent = check(desired)?;
    println!("Local to server: Seen and Flagged verified by independent IMAP session.");
    set_flag(&mut independent, addr.2, r"\Seen", !before.0)?;
    set_flag(&mut independent, addr.2, r"\Flagged", before.1)?;
    if flags(&mut independent, addr.2)? != Some(before) {
        return Err(Error::Conflict);
    }
    let _ = independent.logout();
    let mut pull = check(before)?;
    if pull.examine(&addr.0).map_err(imap_error)?.uid_validity != Some(addr.1) {
        return Err(Error::Conflict);
    }
    db.reconcile(&mut pull, &a, &addr.0, addr.1, &mut SyncResult::default())?;
    let _ = pull.logout();
    let after = db.message(&incoming)?;
    if (after.unread, after.starred) != before || after.pending_sync {
        return Err(Error::Invalid("服务器标记未同步回本地"));
    }
    println!("Server to local: Seen and Flagged restored.");
    if bound(&a, "sent") {
        wait("Waiting for the sent folder mapping.", || {
            let mail = db.message(&id)?;
            Ok((mail.remote && !mail.pending_sync).then_some(()))
        })?;
        let n:i64=db.0.query_row("SELECT count(*) FROM messages WHERE account=? AND subject=? AND folder='sent' AND hidden=0",params![email,title],|r|r.get(0))?;
        if n != 1 {
            return Err(Error::Invalid("已发送文件夹出现重复副本"));
        }
        println!("One matching, linked Sent item.");
    }
    Ok(())
}
