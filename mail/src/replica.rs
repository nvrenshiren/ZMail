//! Durable per-message IMAP writes. Never hold a SQLite transaction over network I/O.
use crate::{folders::Folders, network::Session, *};
use imap::types::Flag;
use imap_proto::UidSetMember;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};
#[path = "sent_copy.rs"]
mod sent_copy;

pub(crate) type Address = (String, u32, u32);
pub(crate) fn enqueue(db: &Connection, id: &str, action: &str, value: &str) -> Result<()> {
    let col = match action {
        "unread" => "unread",
        "starred" => "starred",
        "move" => "dest",
        _ => return Err(Error::Conflict),
    };
    if col == "dest"
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM changes WHERE id=? AND phase<>'')",
            [id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(Error::Invalid(
            "上一项服务器操作待核实，请先同步或检查同步状态",
        ));
    }
    db.execute(
        &format!(
            "INSERT INTO changes(id,{col}) SELECT id,?1 FROM messages WHERE id=?2 AND
          (remote IS NOT NULL OR EXISTS(SELECT 1 FROM changes c WHERE c.id=messages.id))
          ON CONFLICT(id) DO UPDATE SET {col}=excluded.{col},version=version+1,issue=''"
        ),
        params![value, id],
    )?;
    wake(db, id)
}
fn wake(db: &Connection, id: &str) -> Result<()> {
    db.execute(
        "UPDATE accounts SET nextAt=0 WHERE error='' AND email IN
        (SELECT account FROM messages JOIN changes USING(id) WHERE id=?)",
        [id],
    )?;
    Ok(())
}
pub(crate) fn upload(db: &Connection, id: &str, folder: &str) -> Result<()> {
    db.execute(
        "INSERT INTO changes(id,upload)
        SELECT id,? FROM messages WHERE id=? AND account<>?",
        params![folder, id, DEMO],
    )?;
    wake(db, id)
}
pub(crate) fn retire(db: &Connection, id: &str) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO obsolete(account,remote,replacement)
        SELECT account,remote,id FROM messages WHERE id=? AND folder='drafts' AND remote IS NOT NULL",[id])?;
    Ok(())
}

struct Job {
    id: String,
    remote: Option<String>,
    unread: Option<bool>,
    starred: Option<bool>,
    dest: Option<String>,
    upload: Option<String>,
    phase: String,
    version: i64,
}
fn writable(s: &mut Session, name: &str, validity: u32) -> Result<()> {
    let meta = s.select(name).map_err(|_| Error::Network)?;
    if meta.is_read_only {
        return Err(Error::Invalid("服务商将该文件夹设为只读"));
    }
    if meta.uid_validity != Some(validity) {
        return Err(Error::Invalid("文件夹 UIDVALIDITY 已改变，已停止旧操作"));
    }
    Ok(())
}
fn copy_uid(bytes: &[u8], src: u32, target: &str) -> Option<Address> {
    let text = std::str::from_utf8(bytes).ok()?;
    for line in text.lines() {
        let Some((prefix, code)) = line.split_once('[') else {
            continue;
        };
        if prefix.split_whitespace().nth(1) != Some("OK") {
            continue;
        }
        let Some((fields, _)) = code.split_once(']') else {
            continue;
        };
        let mut fields = fields.split_ascii_whitespace();
        if !fields.next()?.eq_ignore_ascii_case("COPYUID") {
            continue;
        }
        let validity = fields.next()?.parse::<u32>().ok()?;
        if fields.next()?.parse::<u32>().ok()? != src {
            return None;
        }
        let uid = fields.next()?.parse::<u32>().ok()?;
        if validity > 0 && uid > 0 && fields.next().is_none() {
            return Some((target.into(), validity, uid));
        }
    }
    None
}
fn imap_error(e: imap::Error) -> Error {
    match e {
        imap::Error::No(_) | imap::Error::Bad(_) => {
            Error::Invalid("服务器拒绝操作，请检查 IMAP 权限或文件夹")
        }
        _ => Error::Network,
    }
}
fn set_flag(s: &mut Session, uid: u32, flag: &str, on: bool) -> Result<()> {
    s.uid_store(
        uid.to_string(),
        format!("{}FLAGS.SILENT ({flag})", if on { "+" } else { "-" }),
    )
    .map_err(imap_error)?;
    Ok(())
}
fn flags(s: &mut Session, uid: u32) -> Result<Option<(bool, bool)>> {
    let v = s
        .uid_fetch(uid.to_string(), "(UID FLAGS)")
        .map_err(imap_error)?;
    Ok(v.iter()
        .find(|x| x.uid == Some(uid) && !x.flags().contains(&Flag::Deleted))
        .map(|x| {
            (
                !x.flags().contains(&Flag::Seen),
                x.flags().contains(&Flag::Flagged),
            )
        }))
}

// Searching is only for rebinding a confirmed write. Never delete or move a UID based on a substring.
fn find(s: &mut Session, box_name: &str, wire: &str, qq: bool) -> Result<Option<Address>> {
    if !safe_id(wire) {
        return Ok(None);
    }
    let selected = s.examine(box_name).map_err(imap_error)?;
    let validity = selected.uid_validity.ok_or(Error::Conflict)?;
    // NetEase may return nothing for a combined UNDELETED HEADER query.
    // Check deletion state alongside the exact ID on the fetched UID.
    let mut matches = s
        .uid_search(format!("HEADER Message-ID \"<{wire}>\""))
        .map_err(imap_error)?;
    // QQ sometimes reports an empty SEARCH even for a known ID. For recent
    // writes check only Message-ID fields, then verify the candidate by UID.
    if qq && matches.is_empty() && selected.exists > 0 {
        let start = selected.exists.saturating_sub(31).max(1);
        let rows = s
            .fetch(
                format!("{start}:{}", selected.exists),
                "(UID FLAGS BODY.PEEK[HEADER.FIELDS (MESSAGE-ID)])",
            )
            .map_err(imap_error)?;
        for row in rows.iter() {
            if let Some(uid) = row.uid
                && !row.flags().contains(&Flag::Deleted)
                && let Some(bytes) = row.header()
                && let Some(header) = mail_parser::MessageParser::default().parse_headers(bytes)
                && header.message_id() == Some(wire)
            {
                matches.insert(uid);
            }
        }
    }
    if matches.len() > 1 {
        return Err(Error::Invalid(
            "目标文件夹存在多个同标识副本，请核实后再同步",
        ));
    }
    let Some(uid) = matches.into_iter().next() else {
        return Ok(None);
    };
    let rows = s
        .uid_fetch(uid.to_string(), "(UID FLAGS BODY.PEEK[HEADER])")
        .map_err(imap_error)?;
    for row in rows.iter().filter(|r| r.uid == Some(uid)) {
        if row.flags().contains(&Flag::Deleted) {
            return Err(Error::Invalid("目标邮件已标记删除，暂停重复操作"));
        }
        if let Some(bytes) = row.header().or_else(|| row.body())
            && let Some(header) = mail_parser::MessageParser::default().parse_headers(bytes)
            && header.message_id() == Some(wire)
        {
            return Ok(Some((box_name.to_owned(), validity, uid)));
        }
    }
    Err(Error::Invalid("目标邮件标识无法核实，未重复操作"))
}
pub(crate) fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 512
        && id
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"<>\\\"".contains(&b))
}
fn path(map: &Folders, folder: &str) -> Result<String> {
    map.get(folder).cloned().ok_or(Error::Invalid(
        "未找到服务商对应文件夹，请在网页邮箱启用或创建后重试",
    ))
}
fn bound(account: &Account, folder: &str) -> bool {
    account.sync.folders.iter().any(|f| f == folder)
}
impl Store {
    pub(crate) fn pending_changes(&self) -> Result<Vec<PendingChange>> {
        Ok(self.0.prepare("SELECT account,id,subject,issue FROM changes JOIN messages USING(id) ORDER BY issue<>'' DESC,time DESC LIMIT 200")?
            .query_map([],|r|Ok(PendingChange{account:r.get(0)?,id:r.get(1)?,subject:r.get(2)?,issue:r.get(3)?}))?
            .collect::<std::result::Result<_,_>>()?)
    }
    pub fn keep_local(&mut self, id: &str) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let email: String = tx
            .query_row(
                "SELECT account FROM messages JOIN changes USING(id) WHERE id=? AND issue<>''",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Conflict)?;
        tx.execute("DELETE FROM changes WHERE id=?", [id])?;
        tx.execute("DELETE FROM obsolete WHERE replacement=?", [id])?;
        tx.execute("UPDATE messages SET remote=NULL WHERE id=?", [id])?;
        store::log(&tx, &email, "本机用户", "停止回写并保留本地副本", id)?;
        tx.commit()?;
        Ok(())
    }
    pub(crate) fn has_work(&self, a: &Account) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM messages JOIN changes USING(id) WHERE account=?1)
            OR EXISTS(SELECT 1 FROM obsolete WHERE account=?1)",
            [&a.email],
            |r| r.get(0),
        )?)
    }
    fn stage(&self, j: &mut Job, phase: &str) -> Result<()> {
        if self.0.execute(
            "UPDATE changes SET phase=?,issue='' WHERE id=? AND version=? AND phase=?",
            params![phase, j.id, j.version, j.phase],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        j.phase = phase.to_owned();
        Ok(())
    }
    fn link(&mut self, j: &Job, addr: &Address, uploaded: bool) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Gmail can reuse the All Mail UID when a previously archived message returns.
        tx.execute("UPDATE messages SET remote=NULL WHERE hidden=1 AND remote=?1 AND account=(SELECT account FROM messages WHERE id=?2)",
            params![serde_json::to_string(addr)?,j.id])?;
        if tx.execute("UPDATE messages SET remote=? WHERE id=? AND EXISTS(SELECT 1 FROM changes WHERE id=? AND phase=?)",
            params![serde_json::to_string(addr)?,j.id,j.id,j.phase])?!=1{return Err(Error::Conflict)}
        tx.execute("UPDATE changes SET phase='',issue='',upload=NULL,dest=CASE WHEN ? THEN dest ELSE NULL END WHERE id=?",params![uploaded,j.id])?;
        tx.commit()?;
        Ok(())
    }
    fn append_copy(
        &mut self,
        s: &mut Session,
        j: &mut Job,
        target: &str,
        folder: &str,
        a: &Account,
    ) -> Result<()> {
        let mut m = self.message(&j.id)?;
        if let Some(addr) = find(s, target, &m.meta.message_id, a.provider == "qq")? {
            return self.link(j, &addr, true);
        }
        if !j.phase.is_empty() {
            return Err(Error::Invalid("未确认服务器是否已保存副本，已暂停重复上传"));
        }
        if folder == "sent" && m.time + 30 > now() {
            return Ok(());
        }
        if a.sync.server_sent && folder == "sent" {
            return Err(Error::Invalid(
                "未匹配服务商保存的发件副本，请检查已发送文件夹",
            ));
        }
        for (pos, f) in m.files.iter_mut().enumerate() {
            *f = self.file(&m.id, pos as u32)?
        }
        let data = send::for_append(&m, folder == "drafts")?;
        self.stage(j, "append")?;
        let mut cmd = s.append(target, &data);
        cmd.flag(Flag::Seen);
        if folder == "drafts" {
            cmd.flag(Flag::Draft);
        }
        if m.starred {
            cmd.flag(Flag::Flagged);
        }
        let result = match cmd.finish() {
            Ok(v) => v,
            Err(imap::Error::Append) => {
                // No literal sent. Discard the session instead of risking a
                // subsequent command being consumed as literal data.
                self.stage(j, "")?;
                return Err(Error::AppendNotReady);
            }
            Err(imap::Error::Bad(_) | imap::Error::No(_)) => {
                self.stage(j, "")?;
                return Err(Error::Invalid(
                    "服务器不接受写入该文件夹，请核对目录和发件副本设置",
                ));
            }
            Err(_) => return Err(Error::Network),
        };
        let addr = match (result.uid_validity, result.uids.as_deref()) {
            (Some(v), Some([UidSetMember::Uid(uid)])) => Some((target.to_owned(), v, *uid)),
            _ => find(s, target, &m.meta.message_id, a.provider == "qq")?,
        }
        .ok_or(Error::Invalid("副本已提交，正在等待服务商返回邮件标识"))?;
        self.link(j, &addr, true)
    }
    fn apply_job(
        &mut self,
        s: &mut Session,
        j: &mut Job,
        map: &Folders,
        a: &Account,
    ) -> Result<()> {
        if let Some(folder) = j.upload.clone() {
            if !bound(a, &folder) {
                return Err(Error::Invalid("请启用对应文件夹同步，或仅保留本地副本"));
            }
            let target = path(map, &folder)?;
            if folder == "sent" && a.provider == "qq" && self.match_sent_copy(s, a, j, &target)? {
                return Ok(());
            }
            return self.append_copy(s, j, &target, &folder, a);
        }
        let (name, validity, uid): Address =
            serde_json::from_str(j.remote.as_deref().ok_or(Error::Conflict)?)?;
        writable(s, &name, validity)?;
        let state = flags(s, uid)?;
        if state.is_none() && j.phase.is_empty() {
            return Err(Error::Invalid("原邮件已移走或删除，请核对服务器状态"));
        }
        if let Some((unread, starred)) = state {
            if let Some(v) = j.unread
                && v != unread
            {
                set_flag(s, uid, r"\Seen", !v)?
            }
            if let Some(v) = j.starred
                && v != starred
            {
                set_flag(s, uid, r"\Flagged", v)?
            }
            if j.unread.is_some() || j.starred.is_some() {
                let after = flags(s, uid)?.ok_or(Error::Conflict)?;
                if j.unread.is_some_and(|v| v != after.0) || j.starred.is_some_and(|v| v != after.1)
                {
                    return Err(Error::Invalid("服务商未接受标记更新"));
                }
                self.0.execute(
                    "UPDATE changes SET unread=NULL,starred=NULL WHERE id=? AND version=?",
                    params![j.id, j.version],
                )?;
            }
        }
        let Some(folder) = j.dest.clone() else {
            return Ok(());
        };
        let target = path(map, &folder)?;
        if target == name {
            self.0.execute(
                "UPDATE changes SET dest=NULL WHERE id=? AND version=?",
                params![j.id, j.version],
            )?;
            return Ok(());
        }
        let mut wire = self.message(&j.id)?.meta.message_id;
        if wire.is_empty() && state.is_some() {
            let h = s
                .uid_fetch(uid.to_string(), "(UID BODY.PEEK[HEADER])")
                .map_err(imap_error)?;
            if let Some(row) = h.iter().find(|m| m.uid == Some(uid))
                && let Some(bytes) = row.header()
                && let Some(parsed) = mail_parser::MessageParser::default().parse_headers(bytes)
                && let Some(id) = parsed.message_id().filter(|v| safe_id(v))
            {
                wire = id.to_owned();
                self.0.execute("UPDATE messages SET wire=?1,threadKey=?1,meta=json_set(meta,'$.messageId',?1) WHERE id=?2 AND wire=''",params![wire,j.id])?;
            }
        }
        let mut mapped = None;
        let gmail = a.provider == "gmail";
        let all = map.get("archive");
        if j.phase.is_empty() {
            let caps = s.capabilities().map_err(imap_error)?;
            if gmail && name == "INBOX" && all == Some(&target) {
                self.stage(j, "move")?;
                s.run_command_and_check_ok(format!(r"UID STORE {uid} -X-GM-LABELS (\Inbox)"))
                    .map_err(imap_error)?;
            } else if gmail && all == Some(&name) && target == "INBOX" {
                self.stage(j, "move")?;
                s.run_command_and_check_ok(format!(r"UID STORE {uid} +X-GM-LABELS (\Inbox)"))
                    .map_err(imap_error)?;
            } else if caps.has_str("MOVE") || caps.has_str("IMAP4rev2") {
                if target
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '"' | '\\'))
                {
                    return Err(Error::Invalid("不支持的目标文件夹名称"));
                }
                self.stage(j, "move")?;
                match s.run(format!("UID MOVE {uid} \"{target}\"")) {
                    Ok((bytes, _)) => mapped = copy_uid(&bytes, uid, &target),
                    Err(e) => {
                        if matches!(e, imap::Error::No(_) | imap::Error::Bad(_)) {
                            self.stage(j, "")?
                        }
                        return Err(imap_error(e));
                    }
                }
            } else if caps.has_str("UIDPLUS") && !gmail && safe_id(&wire) {
                if find(s, &target, &wire, a.provider == "qq")?.is_some() {
                    return Err(Error::Invalid("目标已有副本，未删除原件"));
                }
                writable(s, &name, validity)?;
                self.stage(j, "copy")?;
                if let Err(e) = s.uid_copy(uid.to_string(), &target) {
                    if matches!(e, imap::Error::No(_) | imap::Error::Bad(_)) {
                        self.stage(j, "")?;
                    }
                    return Err(imap_error(e));
                }
                self.stage(j, "copied")?;
            } else {
                return Err(Error::Invalid("服务商不支持安全移动，已保留本地操作"));
            }
        }
        let addr = if let Some((box_name, reported, uid)) = mapped {
            // Some QQ MOVE replies return the source mailbox's UIDVALIDITY in
            // COPYUID. Never bind that value to the destination without checking.
            let actual = s
                .examine(&box_name)
                .map_err(imap_error)?
                .uid_validity
                .ok_or(Error::Conflict)?;
            if reported == actual && a.provider != "qq" {
                Some((box_name, actual, uid))
            } else {
                let rows = s
                    .uid_fetch(uid.to_string(), "(UID FLAGS BODY.PEEK[HEADER])")
                    .map_err(imap_error)?;
                let verified = safe_id(&wire)
                    && rows.iter().any(|r| {
                        r.uid == Some(uid)
                            && !r.flags().contains(&Flag::Deleted)
                            && r.header()
                                .and_then(|b| {
                                    mail_parser::MessageParser::default().parse_headers(b)
                                })
                                .and_then(|h| h.message_id().map(|v| v == wire))
                                .unwrap_or(false)
                    });
                if verified {
                    Some((box_name, actual, uid))
                } else {
                    find(s, &target, &wire, a.provider == "qq")?
                }
            }
        } else {
            find(s, &target, &wire, a.provider == "qq")?
        };
        if j.phase == "copy" {
            return Err(Error::Invalid("复制结果未知，未删除原件，请先核实"));
        }
        if j.phase == "copied" {
            let (_, _, new_uid) = addr
                .as_ref()
                .ok_or(Error::Invalid("未确认目标副本，未删除原件"))?;
            // No atomic MOVE. Check the copied message on the server before
            // applying a UID-scoped deletion to the old mailbox.
            let mut full = a.clone();
            full.sync.files = "all".into();
            let copy = sync::fetch(s, *new_uid, &full, &folder)?
                .ok_or(Error::Invalid("目标副本尚不可读，未删除原件"))?;
            if copy.meta.message_id != wire {
                return Err(Error::Invalid("目标副本标识不符，未删除原件"));
            }
            writable(s, &name, validity)?;
            if flags(s, uid)?.is_some() {
                // Compare both server copies in this session. Local drafts can
                // differ in formatting, and on-demand files need not be cached.
                let source = sync::fetch(s, uid, &full, &folder)?
                    .ok_or(Error::Invalid("原邮件尚不可读，未删除原件"))?;
                if source.meta.message_id != wire
                    || source.subject != copy.subject
                    || source.body != copy.body
                    || source.meta.html != copy.meta.html
                    || source.address != copy.address
                    || source.to != copy.to
                    || source.cc != copy.cc
                    || source.bcc != copy.bcc
                    || source.files.len() != copy.files.len()
                    || source
                        .files
                        .iter()
                        .zip(&copy.files)
                        .any(|(x, y)| x.name != y.name || x.size != y.size || x.data != y.data)
                {
                    return Err(Error::Invalid("目标副本内容或附件不符，未删除原件"));
                }
                set_flag(s, uid, r"\Deleted", true)?
            }
            s.uid_expunge(uid.to_string()).map_err(imap_error)?;
        }
        if let Some(addr) = addr {
            if !gmail || all != Some(&name) {
                writable(s, &name, validity)?;
                if flags(s, uid)?.is_some() {
                    return Err(Error::Invalid("源文件夹仍有原邮件，等待服务器确认"));
                }
            }
            self.link(j, &addr, false)
        } else {
            Err(Error::Invalid("移动已提交，未确认目标标识，已暂停重复移动"))
        }
    }

    pub(crate) fn push(
        &mut self,
        s: &mut Session,
        a: &Account,
        key: &str,
        map: &Folders,
        out: &mut SyncResult,
    ) -> Result<()> {
        let jobs=self.0.prepare(
            "SELECT id,remote,c.unread,c.starred,dest,upload,phase,version FROM changes c JOIN messages m USING(id)
             WHERE m.account=? ORDER BY issue<>'',c.rowid LIMIT 100")?
            .query_map([&a.email],|r|Ok(Job{id:r.get(0)?,remote:r.get(1)?,unread:r.get(2)?,starred:r.get(3)?,
                dest:r.get(4)?,upload:r.get(5)?,phase:r.get(6)?,version:r.get(7)?}))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
        if jobs.len()==100 && self.0.query_row("SELECT count(*)>100 FROM changes JOIN messages USING(id) WHERE account=? AND issue=''",[&a.email],|r|r.get::<_,bool>(0))?{out.more=true;}
        for mut j in jobs {
            if !self.0.query_row("SELECT EXISTS(SELECT 1 FROM messages JOIN accounts ON email=account JOIN changes USING(id) WHERE credential=? AND id=? AND version=?)",params![key,j.id,j.version],|r|r.get::<_,bool>(0))?{continue}
            match self.apply_job(s, &mut j, map, a) {
                Ok(()) => {
                    let tx = self.0.transaction()?;
                    if tx.execute("DELETE FROM changes WHERE id=? AND version=? AND dest IS NULL AND upload IS NULL AND unread IS NULL AND starred IS NULL",params![j.id,j.version])?==1{
                        store::log(&tx,&a.email,"ZMail","同步至服务器",&j.id)?;
                        out.pushed+=1;
                    } else {out.more=true}
                    tx.commit()?;
                }
                Err(e) => {
                    self.0.execute(
                        "UPDATE changes SET issue=? WHERE id=? AND version=?",
                        params![e.to_string(), j.id, j.version],
                    )?;
                    if matches!(e, Error::Network | Error::AppendNotReady | Error::Db(_)) {
                        return Err(e);
                    }
                    out.errors += 1;
                }
            }
        }
        // The old version of a draft is only retired after the replacement was confirmed.
        let old = self
            .0
            .prepare(
                "SELECT o.remote FROM obsolete o JOIN messages m ON m.id=o.replacement
            WHERE o.account=? AND m.folder IN ('sent','drafts') AND m.remote IS NOT NULL",
            )?
            .query_map([&a.email], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for item in old {
            let (name, validity, uid): Address = serde_json::from_str(&item)?;
            if map.get("drafts") != Some(&name) {
                out.errors += 1;
                continue;
            }
            writable(s, &name, validity)?;
            if flags(s, uid)?.is_some() {
                if let Some(trash) = map.get("trash")
                    && s.capabilities().map_err(imap_error)?.has_str("MOVE")
                {
                    s.uid_mv(uid.to_string(), trash).map_err(imap_error)?;
                } else {
                    out.errors += 1;
                    continue;
                }
            }
            self.0.execute(
                "DELETE FROM obsolete WHERE account=? AND remote=?",
                params![a.email, item],
            )?;
        }
        Ok(())
    }
    // FETCH existing UIDs even when UIDNEXT is unchanged. Ignore unsolicited rows.
    pub(crate) fn reconcile(
        &mut self,
        s: &mut Session,
        a: &Account,
        name: &str,
        validity: u32,
        out: &mut SyncResult,
    ) -> Result<()> {
        let mut items = self
            .0
            .prepare(
                "SELECT id,remote FROM messages WHERE account=? AND remote IS NOT NULL AND hidden=0
            AND json_extract(remote,'$[0]')=?",
            )?
            .query_map(params![a.email, name], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut ids = HashMap::new();
        let mut gone = HashSet::new();
        for (id, remote) in items.drain(..) {
            let (_, v, uid): Address = serde_json::from_str(&remote)?;
            if v == validity {
                ids.insert(uid, (id, remote));
            } else {
                gone.insert((id, remote));
            }
        }
        let keys = ids.keys().copied().collect::<Vec<_>>();
        for batch in keys.chunks(200) {
            let set = batch
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let rows = s.uid_fetch(&set, "(UID FLAGS)").map_err(imap_error)?;
            let mut missing: HashSet<u32> = batch.iter().copied().collect();
            let mut updates = vec![];
            for row in rows.iter() {
                if let Some(uid) = row.uid
                    && missing.remove(&uid)
                    && let Some((id, remote)) = ids.get(&uid)
                {
                    if row.flags().contains(&Flag::Deleted) {
                        gone.insert((id.clone(), remote.clone()));
                    } else {
                        updates.push((
                            id,
                            remote,
                            !row.flags().contains(&Flag::Seen),
                            row.flags().contains(&Flag::Flagged),
                        ))
                    }
                }
            }
            if !missing.is_empty() {
                let found = s
                    .uid_search(format!("UID {set} UNDELETED"))
                    .map_err(imap_error)?;
                for uid in missing.difference(&found) {
                    if let Some(entry) = ids.get(uid) {
                        gone.insert(entry.clone());
                    }
                }
            }
            let tx = self.0.transaction()?;
            for (id, remote, unread, starred) in updates {
                out.updated+=tx.execute("UPDATE messages SET unread=?1,starred=?2 WHERE id=?3 AND remote=?4
                    AND (unread<>?1 OR starred<>?2) AND NOT EXISTS(SELECT 1 FROM changes WHERE id=?3)",
                    params![unread,starred,id,remote])? as u32;
            }
            tx.commit()?;
        }
        let tx = self.0.transaction()?;
        for (id, remote) in gone {
            if tx.execute("UPDATE messages SET hidden=1 WHERE id=?1 AND remote=?2 AND NOT EXISTS(SELECT 1 FROM changes WHERE id=?1)",params![id,remote])?==1{
                out.disappeared.insert(id);
                out.removed+=1;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "replica_tests.rs"]
mod tests;

#[cfg(all(test, feature = "live-self-check"))]
#[path = "live_self_check.rs"]
mod live;
