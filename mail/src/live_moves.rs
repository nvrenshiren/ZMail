//! Real-account acceptance path. Only operates on an existing self-check
//! round trip identified by UUID, addresses, body, and exact attachment bytes.
use super::*;
struct Probe<'a> {
    a: &'a Account,
    key: &'a str,
    title: String,
    run: String,
    wire: String,
    id: String,
}
impl Probe<'_> {
    fn connect(&self) -> Result<Session> {
        network::connect(self.a, &oauth::access(self.a, self.key)?)
    }
    fn check(&self, m: &Mail) -> Result<()> {
        if m.subject != self.title
            || m.account != self.a.email
            || !m.address.eq_ignore_ascii_case(&self.a.email)
            || !m.to.eq_ignore_ascii_case(&self.a.email)
            || !m.cc.is_empty()
            || !m.bcc.is_empty()
            || m.meta.message_id != self.wire
            || !m.body.contains("ZMail 自发自收测试")
            || !m.body.contains(&self.run)
            || m.files.len() != 1
            || m.files[0].name != "zmail-check.txt"
            || m.files[0].data != STANDARD.encode(&self.run)
        {
            return Err(Error::Invalid("不符合自测原件，已停止操作"));
        }
        Ok(())
    }
    fn locate(&self, s: &mut Session, map: &Folders, kind: &str) -> Result<Option<Address>> {
        let Some(name) = map.get(kind) else {
            return Ok(None);
        };
        let Some(addr) = find(s, name, &self.wire, self.a.provider == "qq")? else {
            return Ok(None);
        };
        let m = sync::fetch(s, addr.2, self.a, kind)?.ok_or(Error::Conflict)?;
        self.check(&m)?;
        Ok(Some(addr))
    }
    fn local(&self, db: &Store) -> Result<(String, Address)> {
        let mut m = db.message(&self.id)?;
        let bytes: Option<Vec<u8>> = db.0.query_row(
            "SELECT data FROM attachments WHERE id=? AND pos=0",
            [&self.id],
            |r| r.get(0),
        )?;
        if m.files.len() != 1 {
            return Err(Error::Conflict);
        }
        if let Some(bytes) = bytes {
            m.files[0].data = STANDARD.encode(bytes);
        } else {
            m.files[0] = db.remote_file(&self.id, 0)?;
        }
        self.check(&m)?;
        let raw: String =
            db.0.query_row("SELECT remote FROM messages WHERE id=?", [&self.id], |r| {
                r.get(0)
            })?;
        Ok((m.folder, serde_json::from_str(&raw)?))
    }
    fn audit(&self, db: &Store) -> Result<()> {
        let (kind, addr) = self.local(db)?;
        let mut s = self.connect()?;
        let map = folders::discover(&mut s, self.a, true)?;
        let mut locations = vec![];
        for name in ["inbox", "archive", "trash"] {
            if let Some(found) = self.locate(&mut s, &map, name)? {
                locations.push((name.to_owned(), found))
            }
        }
        println!(
            "local={} remote={:?} pending={} archive={} trash={}",
            kind,
            locations.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(),
            db.message(&self.id)?.pending_sync,
            map.contains_key("archive"),
            map.contains_key("trash")
        );
        let _ = s.logout();
        if locations != vec![(kind, addr)] || db.message(&self.id)?.pending_sync {
            return Err(Error::Invalid("位置或标识不符，请先检查同步状态"));
        }
        Ok(())
    }
    fn remote_move(&self, source: &str, addr: &Address, dest: &str) -> Result<()> {
        let mut s = self.connect()?;
        let map = folders::discover(&mut s, self.a, true)?;
        if self.locate(&mut s, &map, dest)?.is_some()
            || self.locate(&mut s, &map, source)?.as_ref() != Some(addr)
        {
            return Err(Error::Conflict);
        }
        let caps = s.capabilities().map_err(imap_error)?;
        let target = path(&map, dest)?;
        let (name, validity, uid) = addr;
        writable(&mut s, name, *validity)?;
        if caps.has_str("MOVE") {
            s.uid_mv(uid.to_string(), &target).map_err(imap_error)?;
        } else if caps.has_str("UIDPLUS") {
            s.uid_copy(uid.to_string(), &target).map_err(imap_error)?;
            // Read the new UID and verify the complete payload before removing the source.
            if self.locate(&mut s, &map, dest)?.is_none()
                || self.locate(&mut s, &map, source)?.as_ref() != Some(addr)
            {
                return Err(Error::Conflict);
            }
            writable(&mut s, name, *validity)?;
            set_flag(&mut s, *uid, r"\Deleted", true)?;
            s.uid_expunge(uid.to_string()).map_err(imap_error)?;
        } else {
            return Err(Error::Invalid("无安全移动能力"));
        }
        let _ = s.logout();
        Ok(())
    }
    fn sync(&self, db: &mut Store) -> Result<()> {
        if db.0.query_row("SELECT EXISTS(SELECT 1 FROM changes c JOIN messages m USING(id) WHERE m.account=?1 AND c.id<>?2)
            OR EXISTS(SELECT 1 FROM obsolete WHERE account=?1)",params![self.a.email,self.id],|r|r.get::<_,bool>(0))? {return Err(Error::Conflict)}
        let result = db.sync(&self.a.email)?;
        println!(
            "synced pushed={} updated={} added={} removed={} errors={}",
            result.pushed, result.updated, result.added, result.removed, result.errors
        );
        if result.errors > 0 {
            return Err(Error::Invalid("同步存在未完成操作"));
        }
        Ok(())
    }
    fn step(&self, db: &mut Store, from: &str, to: &str, remote: bool) -> Result<()> {
        let (kind, addr) = self.local(db)?;
        if kind != from || db.message(&self.id)?.pending_sync {
            return Err(Error::Conflict);
        }
        println!("{} {from} -> {to}", if remote { "remote" } else { "local" });
        if remote {
            self.remote_move(from, &addr, to)?;
        } else {
            let mut s = self.connect()?;
            let map = folders::discover(&mut s, self.a, true)?;
            if self.locate(&mut s, &map, from)?.as_ref() != Some(&addr)
                || self.locate(&mut s, &map, to)?.is_some()
            {
                return Err(Error::Conflict);
            }
            let _ = s.logout();
            if from == "trash" {
                db.change(vec![self.id.clone()], "restore", "")?;
            } else {
                db.change(vec![self.id.clone()], "move", to)?;
            }
            if db.message(&self.id)?.folder != to {
                return Err(Error::Conflict);
            }
        }
        self.sync(db)?;
        if db.message(&self.id)?.folder != to {
            return Err(Error::Invalid("目标位置未同步"));
        }
        self.audit(db)
    }
}
pub(super) fn exercise(
    db: &mut Store,
    a: &Account,
    key: &str,
    run: uuid::Uuid,
    mode: &str,
) -> Result<()> {
    if !bound(a, "archive")
        || !bound(a, "trash")
        || !matches!(a.provider.as_str(), "qq" | "net" | "net2")
    {
        return Err(Error::Invalid("请先核对账户及归档、已删除同步范围"));
    }
    let title = format!("ZMail sync test {run}");
    let mut ids=db.0.prepare("SELECT id,wire FROM messages WHERE account=? AND subject=? AND folder IN ('inbox','archive','trash') AND hidden=0")?
        .query_map(params![a.email,title],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?
        .collect::<std::result::Result<Vec<_>,_>>()?;
    let missing = ids.is_empty();
    if missing && matches!(mode, "folders-check" | "folders-recover") {
        ids=db.0.prepare("SELECT id,wire FROM messages WHERE account=? AND subject=? AND folder IN ('inbox','archive','trash') AND hidden=1 AND remote IS NOT NULL
            AND EXISTS(SELECT 1 FROM cursors c WHERE c.account=messages.account AND c.box=json_extract(messages.remote,'$[0]') AND c.validity=json_extract(messages.remote,'$[1]'))")?
            .query_map(params![a.email,title],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
    }
    let [(id, wire)] = ids.as_slice() else {
        return Err(Error::Invalid("无法确认唯一测试邮件"));
    };
    if !safe_id(wire) || !db.0.query_row("SELECT EXISTS(SELECT 1 FROM messages m JOIN audit l ON m.id=l.target WHERE m.account=? AND subject=? AND folder='sent' AND hidden=0 AND l.action='已提交发件服务器')",params![a.email,title],|r|r.get::<_,bool>(0))?{return Err(Error::Conflict)}
    let mut account = a.clone();
    account.sync.files = "all".to_owned();
    let check = Probe {
        a: &account,
        key,
        title,
        run: run.to_string(),
        wire: wire.clone(),
        id: id.clone(),
    };
    if missing {
        let mut s = check.connect()?;
        let map = folders::discover(&mut s, a, true)?;
        let mut count = 0;
        for kind in ["inbox", "archive", "trash"] {
            if let Some((name, validity, uid)) = check.locate(&mut s, &map, kind)? {
                let meta = s.examine(&name).map_err(imap_error)?;
                let last =
                    db.0.query_row(
                        "SELECT uid FROM cursors WHERE account=? AND box=? AND validity=?",
                        params![a.email, name, validity],
                        |r| r.get::<_, u32>(0),
                    )
                    .optional()?
                    .unwrap_or(0);
                let query = format!("UID {}:* UNDELETED", last.saturating_add(1));
                let found = s.uid_search(query).map_err(imap_error)?.contains(&uid);
                println!(
                    "Confirmed in {kind}: uid above cursor={}, UIDNEXT newer={}, search found={found}",
                    uid > last,
                    meta.uid_next.is_some_and(|v| v > last.saturating_add(1))
                );
                count += 1;
            }
        }
        let _ = s.logout();
        if count != 1 || mode == "folders-check" {
            return Err(Error::Conflict);
        }
    }
    if mode == "folders-recover" {
        if !missing {
            check.local(db)?;
        }
        check.sync(db)?;
    }
    check.audit(db)?;
    if mode == "folders-recover" {
        let (kind, _) = check.local(db)?;
        if kind == "trash" {
            let prior: Option<String> =
                db.0.query_row("SELECT prior FROM messages WHERE id=?", [&check.id], |r| {
                    r.get(0)
                })?;
            check.step(
                db,
                "trash",
                if prior.as_deref() == Some("archive") {
                    "archive"
                } else {
                    "inbox"
                },
                false,
            )?;
        }
        if check.local(db)?.0 == "archive" {
            check.step(db, "archive", "inbox", false)?;
        }
    }
    let steps = match mode {
        "folders-local" => &[
            ("inbox", "archive"),
            ("archive", "trash"),
            ("trash", "archive"),
            ("archive", "inbox"),
        ][..],
        "folders-server" => &[
            ("inbox", "archive"),
            ("archive", "inbox"),
            ("inbox", "trash"),
            ("trash", "inbox"),
        ][..],
        _ => &[][..],
    };
    for (source, dest) in steps {
        check.step(db, source, dest, mode == "folders-server")?;
    }
    Ok(())
}
