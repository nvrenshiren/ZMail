use crate::network::Session;
use crate::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{Duration, Utc};
use imap::types::Flag;
use mail_parser::{AddressList, MessageParser};
use rusqlite::{OptionalExtension, params};

fn addresses(list: Option<AddressList<'_>>) -> String {
    list.map(|v| {
        v.mailboxes()
            .filter_map(|m| m.address())
            .collect::<Vec<_>>()
            .join(", ")
    })
    .unwrap_or_default()
}
fn parse(bytes: &[u8], a: &Account, folder: &str, at: i64, flags: &[Flag<'_>]) -> Option<Mail> {
    let mail = MessageParser::default().parse(bytes)?;
    let from = mail.from().and_then(|m| m.first());
    let address = from.and_then(|m| m.address()).unwrap_or_default();
    let sender = from.and_then(|m| m.name()).unwrap_or(address);
    let files = mail
        .attachments()
        .enumerate()
        .map(|(i, p)| {
            let name = p
                .attachment_name()
                .map(str::to_string)
                .unwrap_or_else(|| format!("附件-{}", i + 1));
            let size = p.decoded_len();
            let data =
                if a.sync.files == "all" || a.sync.files == "small" && size <= 5 * 1024 * 1024 {
                    STANDARD.encode(p.decoded())
                } else {
                    String::new()
                };
            File { name, size, data }
        })
        .collect();
    let mut refs: Vec<String> = mail
        .references()
        .into_iter()
        .flat_map(|list| list.iter())
        .filter(|id| replica::safe_id(id))
        .take(48)
        .map(String::from)
        .collect();
    if let Some(id) = mail
        .in_reply_to()
        .and_then(|l| l.last())
        .filter(|id| replica::safe_id(id))
        && !refs.iter().any(|v| v == id)
    {
        refs.push(id.to_owned());
    }
    let meta = Metadata {
        message_id: mail
            .message_id()
            .filter(|s| replica::safe_id(s))
            .unwrap_or_default()
            .into(),
        references: refs,
        reply_to: addresses(mail.reply_to()),
        html: mail
            .body_html(0)
            .filter(|v| v.len() <= 12 * 1024 * 1024)
            .map_or_else(String::new, |v| v.into_owned()),
    };
    Some(Mail {
        meta,
        id: unique(),
        account: a.email.clone(),
        folder: folder.into(),
        sender: sender.into(),
        address: address.into(),
        to: addresses(mail.to()),
        cc: addresses(mail.cc()),
        bcc: addresses(mail.bcc()),
        subject: mail.subject().unwrap_or("（无主题）").into(),
        body: mail.body_text(0).unwrap_or_default().into_owned(),
        time: if at > 0 {
            at
        } else {
            mail.date().map_or_else(now, |d| d.to_timestamp())
        },
        starred: flags.contains(&Flag::Flagged),
        unread: !flags.contains(&Flag::Seen),
        files,
        ..Default::default()
    })
}
fn rules(m: &mut Mail, prefs: &Prefs) {
    if m.folder != "inbox" {
        return;
    }
    for rule in prefs
        .rules
        .iter()
        .filter(|r| r.enabled && !r.keyword.trim().is_empty())
    {
        if !rule.account.is_empty() && rule.account != m.account {
            continue;
        }
        let text = match rule.field.as_str() {
            "recipient" => format!("{} {}", m.to, m.cc).trim().to_owned(),
            "sender" => format!("{} {}", m.sender, m.address),
            "body" => m.body.clone(),
            _ => m.subject.clone(),
        };
        let text = text.to_lowercase();
        let key = rule.keyword.trim().to_lowercase();
        if match rule.condition.as_str() {
            "equals" => text == key || (rule.field == "sender" && m.address.to_lowercase() == key),
            "excludes" => !text.contains(&key),
            _ => text.contains(&key),
        } {
            match rule.action.as_str() {
                "star" => m.starred = true,
                "read" => m.unread = false,
                "archive" => m.folder = "archive".into(),
                "label" => m.label = rule.label.clone(),
                "todo" => m.todo = true,
                _ => (),
            }
            if rule.stop {
                break;
            }
        }
    }
}
impl Account {
    pub fn period(&self, p: &Prefs) -> i64 {
        60 * i64::from(if self.sync.mode == "custom" {
            self.sync.period
        } else {
            p.period
        })
    }
    pub fn due(&self, p: &Prefs, startup: bool, reconnect: bool) -> bool {
        p.enabled
            && self.email != DEMO
            && self.sync.mode != "manual"
            && self.retries != 99
            && (startup && p.startup
                || reconnect && p.reconnect
                || self.retries <= p.retry
                    && self.next_at <= now()
                    && (!startup || self.synced == 0))
    }
}
const MAX_MESSAGE: u32 = 64 * 1024 * 1024;
fn ready_to_push(db: &Connection, email: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM changes JOIN messages USING(id)
         WHERE account=? AND issue='')",
        [email],
        |r| r.get(0),
    )?)
}

fn tracked(folder: &str) -> bool {
    matches!(folder, "inbox" | "archive" | "trash" | "spam")
}

// Only reuse a previously disappeared row, never a still-visible copy (for
// example a self-addressed message also present in Sent). Do not run inbox
// rules a second time when a user restores a message from another client.
fn rebind_moved(tx: &Connection, m: &Mail, remote: &str, out: &mut SyncResult) -> Result<bool> {
    if !tracked(&m.folder) || !replica::safe_id(&m.meta.message_id) {
        return Ok(false);
    }
    let mut ids = tx
        .prepare(
            "SELECT id FROM messages WHERE account=? AND wire=? AND hidden=1
        AND remote IS NOT NULL AND folder IN ('inbox','archive','trash','spam') AND folder<>?
        AND subject=? AND address=? AND recipient=? AND cc=? AND bcc=? AND body=?
        AND NOT EXISTS(SELECT 1 FROM changes c WHERE c.id=messages.id)",
        )?
        .query_map(
            params![
                m.account,
                m.meta.message_id,
                m.folder,
                m.subject,
                m.address,
                m.to,
                m.cc,
                m.bcc,
                m.body
            ],
            |r| r.get::<_, String>(0),
        )?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if ids.len() > 1 {
        ids.retain(|id| out.disappeared.contains(id));
    }
    let [id] = ids.as_slice() else {
        return Ok(false);
    };
    let files = tx
        .prepare("SELECT name,size FROM attachments WHERE id=? ORDER BY pos")?
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)? as usize))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if files.len() != m.files.len()
        || files
            .iter()
            .zip(&m.files)
            .any(|((n, l), f)| *n != f.name || *l != f.size)
    {
        return Ok(false);
    }
    tx.execute(
        "UPDATE messages SET prior=CASE WHEN ?1='trash' THEN folder END,folder=?1,
        remote=?2,hidden=0,unread=?3,starred=?4,time=?5,meta=?6 WHERE id=?7",
        params![
            m.folder,
            remote,
            m.unread,
            m.starred,
            m.time,
            serde_json::to_string(&m.meta)?,
            id
        ],
    )?;
    if out.disappeared.remove(id) {
        out.removed = out.removed.saturating_sub(1);
    }
    Ok(true)
}
pub(crate) fn fetch(s: &mut Session, uid: u32, a: &Account, folder: &str) -> Result<Option<Mail>> {
    let set = s
        .uid_fetch(uid.to_string(), "(UID RFC822.SIZE)")
        .map_err(|_| Error::Network)?;
    if !set
        .iter()
        .any(|item| item.uid == Some(uid) && item.size.is_some_and(|n| n <= MAX_MESSAGE))
    {
        return Ok(None);
    }
    let messages = s
        .uid_fetch(uid.to_string(), "(UID FLAGS INTERNALDATE BODY.PEEK[])")
        .map_err(|_| Error::Network)?;
    let Some(m) = messages.iter().find(|m| m.uid == Some(uid)) else {
        return Ok(None);
    };
    Ok(m.body().and_then(|bytes| {
        parse(
            bytes,
            a,
            folder,
            m.internal_date().map_or(0, |d| d.timestamp()),
            m.flags(),
        )
    }))
}
impl Store {
    pub fn sync(&mut self, email: &str) -> Result<SyncResult> {
        let (a, key) = self.account(email)?;
        let p = self.prefs()?;
        let res = if email == DEMO {
            Ok(SyncResult::default())
        } else {
            self.download(&a, &key, &p)
        };
        let mut next = now() + a.period(&p);
        match &res {
            Ok(out) => {
                let tx = self
                    .0
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                // A user action may have queued a write during a long download.
                // Do not replace its wake-up with a full polling interval.
                if out.more || ready_to_push(&tx, email)? {
                    next = now() + 5;
                }
                if tx.execute(
                    "UPDATE accounts SET synced=?,nextAt=?,error='',retries=0 WHERE credential=?",
                    params![now(), next, key],
                )? != 1
                {
                    return Err(Error::Conflict);
                }
                store::log(
                    &tx,
                    email,
                    "ZMail",
                    "同步完成",
                    &format!(
                        "新增 {}，更新 {}，移出 {}，回写 {}，待处理 {}，跳过 {}",
                        out.added, out.updated, out.removed, out.pushed, out.errors, out.skipped
                    ),
                )?;
                tx.commit()?;
            }
            Err(e) => {
                let mut retries = self.0.query_row(
                    "SELECT retries+1 FROM accounts WHERE credential=?",
                    [&key],
                    |r| r.get::<_, u32>(0),
                )?;
                if matches!(e, Error::Auth | Error::Credential) {
                    retries = 99
                }
                if retries <= p.retry.min(3) {
                    next = now() + [60, 300, 900][(retries - 1) as usize]
                } else {
                    next = 0
                }
                let tx = self.0.transaction()?;
                tx.execute(
                    "UPDATE accounts SET nextAt=?,error=?,retries=? WHERE credential=?",
                    params![next, e.to_string(), retries, key],
                )?;
                store::log(&tx, email, "ZMail", "同步失败", &e.to_string())?;
                tx.commit()?;
            }
        }
        res
    }
    fn download(&mut self, a: &Account, key: &str, p: &Prefs) -> Result<SyncResult> {
        let s = network::connect(a, &oauth::access(a, key)?)?;
        self.import_session(a, key, p, s)
    }
    pub(crate) fn import_session(
        &mut self,
        a: &Account,
        key: &str,
        p: &Prefs,
        mut s: Session,
    ) -> Result<SyncResult> {
        let mut out = SyncResult::default();
        let work = self.has_work(a)?;
        let mut map = folders::discover(&mut s, a, work)?;
        if work
            && !map.contains_key("archive")
            && self.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM changes JOIN messages USING(id)
                 JOIN accounts ON email=account WHERE credential=? AND dest='archive' AND phase='' AND issue='')",
                [key],
                |r| r.get::<_, bool>(0),
            )?
        {
            folders::ensure_archive(&mut s, a, &mut map)?;
        }
        let mut pending = work;
        let mut order = a.sync.folders.clone();
        // QQ rewrites Message-ID and can return an empty HEADER search even
        // for an existing message. Import Sent before deciding to APPEND.
        let sent_first = work
            && a.provider == "qq"
            && self.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM changes JOIN messages USING(id)
             WHERE account=? AND upload='sent')",
                [&a.email],
                |r| r.get::<_, bool>(0),
            )?;
        if sent_first {
            order.sort_by_key(|f| f != "sent");
        }
        if !a.sync.folders.iter().any(|f| map.contains_key(f)) {
            return Err(Error::Invalid("服务商未返回所选文件夹，请检查同步范围"));
        }
        // Discover removals first, regardless of the configured folder order.
        // Otherwise a move from Trash back to Inbox would look like new mail.
        let mut checked = std::collections::HashMap::new();
        if order.iter().filter(|f| tracked(f)).count() > 1 {
            for kind in order.iter().filter(|f| tracked(f)) {
                let Some(name) = map.get(kind) else { continue };
                if !self.0.query_row(
                    "SELECT EXISTS(SELECT 1 FROM messages WHERE account=?
                     AND hidden=0 AND json_extract(remote,'$[0]')=?)",
                    params![a.email, name],
                    |r| r.get::<_, bool>(0),
                )? {
                    continue;
                }
                let validity = s
                    .examine(name)
                    .map_err(|_| Error::Network)?
                    .uid_validity
                    .ok_or(Error::Conflict)?;
                self.reconcile(&mut s, a, name, validity, &mut out)?;
                checked.insert(name, validity);
            }
        }
        for folder in &order {
            if pending && !(sent_first && folder == "sent") {
                self.push(&mut s, a, key, &map, &mut out)?;
                pending = false;
            }
            let Some(name) = map.get(folder) else {
                continue;
            };
            let gmail_archive = a.provider == "gmail" && folder == "archive";
            let meta = s.examine(name).map_err(|_| Error::Network)?;
            let validity = meta
                .uid_validity
                .ok_or(Error::Invalid("服务商未返回 UIDVALIDITY"))?;
            if checked.get(name) != Some(&validity) {
                self.reconcile(&mut s, a, name, validity, &mut out)?;
            }
            let last = self
                .0
                .query_row(
                    "SELECT uid FROM cursors WHERE account=? AND box=? AND validity=?",
                    params![a.email, name, validity],
                    |r| r.get::<_, u32>(0),
                )
                .optional()?
                .unwrap_or_default();
            // QQ and NetEase can report stale UIDNEXT after MOVE/COPY, even
            // on a fresh connection. Query the UID range on those servers.
            let verify_delta = matches!(a.provider.as_str(), "net" | "net2" | "qq")
                || matches!(
                    a.imap.as_str(),
                    "imap.163.com" | "imap.126.com" | "imap.qq.com"
                )
                || !out.disappeared.is_empty();
            if meta.exists == 0
                || (!verify_delta
                    && !gmail_archive
                    && meta.uid_next.is_some_and(|n| n <= last.saturating_add(1)))
            {
                continue;
            }
            let mut query = if gmail_archive {
                r#"X-GM-RAW "-in:inbox -in:sent -in:drafts" UNDELETED"#.to_owned()
            } else {
                format!("UID {}:* UNDELETED", last.saturating_add(1))
            };
            if a.sync.days > 0 {
                query += &format!(
                    " SINCE {}",
                    (Utc::now() - Duration::days(a.sync.days.into())).format("%d-%b-%Y")
                )
            }
            let mut ids: Vec<_> = s
                .uid_search(query)
                .map_err(|_| Error::Network)?
                .into_iter()
                .filter(|id| gmail_archive || *id > last)
                .collect();
            if gmail_archive {
                let visible: std::collections::HashSet<_> = ids.iter().copied().collect();
                let old=self.0.prepare("SELECT id,json_extract(remote,'$[2]'),hidden,time FROM messages WHERE account=? AND json_extract(remote,'$[0]')=? AND json_extract(remote,'$[1]')=? AND id NOT IN (SELECT id FROM changes)")?
                    .query_map(params![a.email,name,validity],|r|Ok((r.get::<_,String>(0)?,r.get::<_,u32>(1)?,r.get::<_,bool>(2)?,r.get::<_,i64>(3)?)))?
                    .collect::<std::result::Result<Vec<_>,_>>()?;
                let mut known = std::collections::HashSet::new();
                let tx = self.0.transaction()?;
                for (id, uid, hidden, time) in old {
                    known.insert(uid);
                    if visible.contains(&uid) && hidden {
                        tx.execute("UPDATE messages SET hidden=0 WHERE id=? AND id NOT IN (SELECT id FROM changes)",[&id])?;
                    }
                    if !visible.contains(&uid)
                        && !hidden
                        && (a.sync.days == 0
                            || time > now() - i64::from(a.sync.days.saturating_sub(1)) * 86400)
                    {
                        tx.execute("UPDATE messages SET hidden=1 WHERE id=? AND id NOT IN (SELECT id FROM changes)",[&id])?;
                    }
                }
                tx.commit()?;
                ids.retain(|id| !known.contains(id));
            }
            ids.sort_unstable();
            if ids.len() > 60 {
                out.more = true
            }
            // Show recent mail immediately on a large first sync, then fill the older gap
            // without advancing the contiguous UID cursor through a partially downloaded batch.
            let preview = if ids.len() > 60 && !gmail_archive {
                12
            } else {
                0
            };
            let batch = ids
                .iter()
                .rev()
                .take(preview)
                .map(|id| (*id, false))
                .chain(ids.iter().take(60 - preview).map(|id| (*id, true)));
            for (uid, advance) in batch {
                let remote = serde_json::to_string(&(&name, validity, uid))?;
                let seen = self.0.query_row(
                    "SELECT EXISTS(SELECT 1 FROM messages WHERE account=? AND remote=?)",
                    params![a.email, remote],
                    |r| r.get::<_, bool>(0),
                )?;
                let mut message = if seen {
                    None
                } else {
                    fetch(&mut s, uid, a, folder)?
                };
                let tx = self
                    .0
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let current: Option<String> = tx
                    .query_row(
                        "SELECT config FROM accounts WHERE credential=?",
                        [key],
                        |r| r.get(0),
                    )
                    .optional()?;
                if current
                    .as_deref()
                    .map(serde_json::from_str::<Account>)
                    .transpose()?
                    .as_ref()
                    != Some(a)
                {
                    return Err(Error::Conflict);
                }
                if let Some(m) = message.as_mut() {
                    let original = (m.unread, m.starred, m.folder.clone());
                    let local = if m.meta.message_id.is_empty() {
                        None
                    } else {
                        tx.query_row("SELECT m.id FROM messages m JOIN changes c USING(id) WHERE account=? AND wire=? AND (c.upload=? OR (c.dest=? AND phase='move')) LIMIT 1",
                            params![a.email,m.meta.message_id,folder,folder],|r|r.get::<_,String>(0)).optional()?
                    };
                    if let Some(id) = local {
                        tx.execute(
                            "UPDATE messages SET remote=? WHERE id=?",
                            params![remote, id],
                        )?;
                        tx.execute("UPDATE changes SET phase='',issue='',dest=CASE WHEN upload IS NULL THEN NULL ELSE dest END,upload=NULL WHERE id=?",[&id])?;
                        tx.execute("DELETE FROM changes WHERE id=? AND dest IS NULL AND unread IS NULL AND starred IS NULL",[&id])?;
                        out.updated += 1;
                    } else if rebind_moved(&tx, m, &remote, &mut out)? {
                        out.updated += 1;
                    } else {
                        rules(m, p);
                        if !m.meta.message_id.is_empty() {
                            let previous=tx.query_row("SELECT label,todo FROM messages WHERE account=? AND wire=? AND hidden=1 ORDER BY time DESC LIMIT 1",params![a.email,m.meta.message_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,bool>(1)?))).optional()?;
                            if let Some((label, todo)) = previous {
                                m.label = label;
                                m.todo = todo
                            }
                        }
                        store::insert(&tx, m, Some(&remote), None)?;
                        if m.unread != original.0 {
                            replica::enqueue(
                                &tx,
                                &m.id,
                                "unread",
                                if m.unread { "1" } else { "0" },
                            )?;
                            out.more = true;
                        }
                        if m.starred != original.1 {
                            replica::enqueue(
                                &tx,
                                &m.id,
                                "starred",
                                if m.starred { "1" } else { "0" },
                            )?;
                            out.more = true;
                        }
                        if m.folder != original.2 {
                            replica::enqueue(&tx, &m.id, "move", &m.folder)?;
                            out.more = true;
                        }
                        out.added += 1;
                        if m.folder == "inbox" && m.unread {
                            out.new_inbox += 1;
                        }
                    }
                } else if !seen {
                    out.skipped += 1
                }
                if advance {
                    tx.execute("INSERT INTO cursors(account,box,validity,uid) VALUES(?,?,?,?) ON CONFLICT(account,box) DO UPDATE SET validity=excluded.validity,uid=excluded.uid",params![a.email,name,validity,uid])?;
                }
                tx.commit()?;
            }
        }
        if pending {
            self.push(&mut s, a, key, &map, &mut out)?;
        }
        let _ = s.logout();
        Ok(out)
    }
    pub(crate) fn remote_file(&self, id: &str, pos: u32) -> Result<File> {
        let (email, remote): (String, String) = self.0.query_row(
            "SELECT account,remote FROM messages WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (name, validity, uid): (String, u32, u32) = serde_json::from_str(&remote)?;
        let (mut a, key) = self.account(&email)?;
        a.sync.files = "all".into();
        let mut s = network::connect(&a, &oauth::access(&a, &key)?)?;
        if s.examine(name).map_err(|_| Error::Network)?.uid_validity != Some(validity) {
            return Err(Error::Conflict);
        }
        fetch(&mut s, uid, &a, "inbox")?
            .and_then(|m| m.files.into_iter().nth(pos as usize))
            .ok_or(Error::Conflict)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queued_edit_during_sync_wakes_only_its_own_account() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("wake.sqlite3")).unwrap();
        db.demo().unwrap();
        let id = db.list(Query::default()).unwrap().items.remove(0).id;
        db.0.execute(
            "UPDATE messages SET remote='[\"INBOX\",1,2]' WHERE id=?",
            [&id],
        )
        .unwrap();
        db.change(vec![id], "starred", "1").unwrap();
        assert!(ready_to_push(&db.0, DEMO).unwrap());
        assert!(!ready_to_push(&db.0, "other@example.org").unwrap());
        db.0.execute("UPDATE changes SET issue='paused'", [])
            .unwrap();
        assert!(!ready_to_push(&db.0, DEMO).unwrap());
    }
    #[test]
    fn manual_pause_and_reconnect() {
        let mut a = Account {
            email: "one@example.org".into(),
            ..Default::default()
        };
        let mut p = Prefs::default();
        assert!(a.due(&p, true, false));
        a.retries = 4;
        assert!(!a.due(&p, false, false));
        assert!(a.due(&p, false, true));
        a.retries = 99;
        assert!(!a.due(&p, true, true));
        a.retries = 0;
        a.sync.mode = "manual".into();
        assert!(!a.due(&p, true, true));
        a.sync.mode = "custom".into();
        p.enabled = false;
        assert!(!a.due(&p, true, true));
    }
    #[test]
    fn loopback_imap_incremental() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::{TcpListener, TcpStream};
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("mail.sqlite3")).unwrap();
        let mut a = Account {
            email: "testing@example.org".into(),
            ..Default::default()
        };
        a.sync.folders = vec!["inbox".into()];
        db.0.execute(
            "INSERT INTO accounts(email,config,credential) VALUES(?,?,?)",
            params![a.email, serde_json::to_string(&a).unwrap(), "test"],
        )
        .unwrap();
        for pass in 0..2 {
            let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let addr = socket.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = socket.accept().unwrap();
                let input = BufReader::new(stream.try_clone().unwrap());
                stream.write_all(b"* OK test server\r\n").unwrap();
                for line in input.lines() {
                    let line = line.unwrap();
                    let tag = line.split_whitespace().next().unwrap();
                    let msg = "From: test@example.org\r\nSubject: loopback\r\n\r\nlocal body";
                    let res = if line.contains("EXAMINE") {
                        "* 1 EXISTS\r\n* OK [UIDVALIDITY 12] valid\r\n* OK [UIDNEXT 43] next\r\n"
                            .to_owned()
                    } else if line.contains("UID SEARCH") {
                        assert_eq!(pass, 0);
                        "* SEARCH 42\r\n".to_owned()
                    } else if line.contains("(UID FLAGS)") {
                        "* 1 FETCH (UID 42 FLAGS (\\Seen \\Flagged))\r\n".to_owned()
                    } else if line.contains("RFC822.SIZE") {
                        format!("* 1 FETCH (UID 42 RFC822.SIZE {})\r\n", msg.len())
                    } else if line.contains("BODY.PEEK") {
                        format!(
                            "* 1 FETCH (UID 42 FLAGS () BODY[] {{{}}}\r\n{})\r\n",
                            msg.len(),
                            msg
                        )
                    } else {
                        String::new()
                    };
                    write!(stream, "{res}{tag} OK done\r\n").unwrap();
                    if line.contains("LOGOUT") {
                        break;
                    }
                }
            });
            let tcp = TcpStream::connect(addr).unwrap();
            tcp.set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut client = imap::Client::<imap::Connection>::new(Box::new(tcp));
            client.read_greeting().unwrap();
            let session = client.login("fixture", "fixture").unwrap();
            let out = db
                .import_session(&a, "test", &Prefs::default(), session)
                .unwrap();
            assert_eq!(out.added, 1 - pass);
            if pass == 1 {
                let mail = db.list(Query::default()).unwrap().items.remove(0);
                assert!(mail.starred && !mail.unread);
                assert_eq!(out.updated, 1);
            }
            server.join().unwrap();
        }
        assert_eq!(
            db.list(Query::default()).unwrap().items[0].body,
            "local body"
        );
    }
    #[test]
    fn mime_and_policy() {
        let mut a = Account::default();
        let raw=b"From: Bob <bob@example.org>\r\nSubject: hello\r\nContent-Type: multipart/mixed; boundary=bound\r\n\r\n--bound\r\nContent-Type: text/plain\r\n\r\ntest body\r\n--bound\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment; filename=sample.pdf\r\nContent-Transfer-Encoding: base64\r\n\r\nYWJj\r\n--bound--\r\n";
        let mail = parse(raw, &a, "inbox", 12, &[]).unwrap();
        assert_eq!(mail.address, "bob@example.org");
        assert!(mail.body.contains("test body"));
        assert_eq!(mail.files[0].size, 3);
        assert_eq!(mail.files[0].data, "");
        a.sync.files = "all".into();
        let mut mail = parse(raw, &a, "inbox", 12, &[Flag::Seen]).unwrap();
        assert_eq!(mail.files[0].data, "YWJj");
        assert!(!mail.unread);
        let mut p = Prefs::default();
        p.rules.push(Rule {
            enabled: true,
            field: "sender".into(),
            keyword: "Bob".into(),
            action: "star".into(),
            ..Default::default()
        });
        rules(&mut mail, &p);
        assert!(mail.starred);
    }
}
