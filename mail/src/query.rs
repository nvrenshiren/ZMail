use crate::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{OptionalExtension, Row, params, params_from_iter, types::Value};

pub(crate) fn classify(name: &str) -> (&'static str, &'static str) {
    match name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "webp" | "jpg" | "jpeg" | "avif" | "bmp" | "gif" | "tiff" | "heic" | "svg" => {
            ("image", "")
        }
        "pdf" => ("doc", "pdf"),
        "doc" | "docx" | "rtf" | "txt" | "md" | "odt" | "pages" => ("doc", "text"),
        "xls" | "xlsx" | "csv" | "ods" | "numbers" => ("doc", "sheet"),
        "ppt" | "pptx" | "odp" | "key" => ("doc", "slides"),
        "mp4" | "avi" | "webm" | "mov" | "mkv" | "m4v" | "wmv" | "flv" => ("video", ""),
        "mp3" | "m4a" | "ogg" | "opus" | "wav" | "flac" | "aac" => ("audio", ""),
        "rar" | "zip" | "7z" | "tar" | "gz" | "bz2" | "xz" => ("zip", ""),
        _ => ("other", ""),
    }
}
const COLS: &str = "m.id,m.account,m.folder,m.sender,m.address,m.recipient,m.cc,m.bcc,m.subject,m.time,m.unread,m.starred,m.todo,m.label,m.agent";
fn row(r: &Row<'_>) -> rusqlite::Result<Mail> {
    Ok(Mail {
        id: r.get(0)?,
        account: r.get(1)?,
        folder: r.get(2)?,
        sender: r.get(3)?,
        address: r.get(4)?,
        to: r.get(5)?,
        cc: r.get(6)?,
        bcc: r.get(7)?,
        subject: r.get(8)?,
        time: r.get(9)?,
        unread: r.get(10)?,
        starred: r.get(11)?,
        todo: r.get(12)?,
        label: r.get(13)?,
        agent: r.get(14)?,
        body: r.get(15)?,
        count: r.get(16)?,
        remote: r.get(17)?,
        meta: serde_json::from_str(&r.get::<_, String>(18)?).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(18, rusqlite::types::Type::Text, Box::new(e))
        })?,
        pending_sync: r.get(19)?,
        files: vec![],
    })
}
fn condition(q: &Query, files: bool) -> (String, Vec<Value>) {
    let mut sql = String::from(" WHERE m.hidden=0");
    let mut args = vec![];
    for (key, val) in [
        ("account", &q.account),
        ("label", &q.label),
        ("threadKey", &q.thread),
    ] {
        if !val.is_empty() {
            sql += &format!(" AND m.{key}=?");
            args.push(Value::Text(val.clone()));
        }
    }
    for (expr, val) in [
        ("m.sender||' '||m.address", &q.sender),
        ("m.recipient||' '||m.cc", &q.recipient),
        (
            if files {
                "f.name||' '||m.sender||' '||m.address"
            } else {
                "m.subject||' '||m.body||' '||m.sender||' '||m.address||' '||m.recipient||' '||m.cc"
            },
            &q.text,
        ),
    ] {
        if !files
            && expr.starts_with("m.subject")
            && val.trim().chars().take(3).count() == 3
            && !val.contains(['\0', ' '])
        {
            sql += " AND m.rowid IN (SELECT rowid FROM mailSearch WHERE mailSearch MATCH ?)";
            args.push(Value::Text(format!(
                "\"{}\"",
                val.trim().replace('"', "\"\"")
            )));
        } else if !val.trim().is_empty() {
            sql += &format!(" AND instr(lower({expr}),lower(?))>0");
            args.push(Value::Text(val.trim().to_owned()));
        }
    }
    if q.after > 0 {
        sql += " AND m.time>=?";
        args.push(q.after.into())
    }
    if q.before > 0 {
        sql += " AND m.time<?";
        args.push(q.before.into())
    }
    if q.starred || q.folder == "stars" {
        sql += " AND m.starred=1"
    }
    if q.unread || q.filter == "unread" {
        sql += " AND m.unread=1"
    }
    if q.files || q.filter == "files" {
        sql += " AND EXISTS(SELECT 1 FROM attachments WHERE id=m.id)"
    }
    match q.folder.as_str() {
        "" | "all" | "stars" => (),
        "todos" => sql += " AND m.todo=1",
        "history" => sql += " AND m.agent!='' AND m.folder!='pending'",
        _ => {
            sql += " AND m.folder=?";
            args.push(Value::Text(q.folder.clone()))
        }
    }
    (sql, args)
}
impl Store {
    fn metadata(&self, id: &str) -> Result<Vec<File>> {
        Ok(self
            .0
            .prepare_cached("SELECT name,size FROM attachments WHERE id=? ORDER BY pos")?
            .query_map([id], |r| {
                Ok(File {
                    name: r.get(0)?,
                    size: r.get::<_, u32>(1)? as usize,
                    data: String::new(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?)
    }
    pub fn message(&self, id: &str) -> Result<Mail> {
        let mut m = self
            .0
            .query_row(
                &format!(
                    "SELECT {COLS},m.body,1,m.remote IS NOT NULL,m.meta,EXISTS(SELECT 1 FROM changes c WHERE c.id=m.id) FROM messages m WHERE m.id=? AND m.hidden=0"
                ),
                [id],
                row,
            )
            .optional()?
            .ok_or(Error::Conflict)?;
        m.files = self.metadata(id)?;
        m.count = m.files.len() as u32;
        Ok(m)
    }
    pub fn list(&self, q: Query) -> Result<Page<Mail>> {
        let (filter, args) = condition(&q, false);
        let total = self.0.query_row(
            &format!("SELECT count(*) FROM messages m{filter}"),
            params_from_iter(&args),
            |r| r.get(0),
        )?;
        let counts=self.0.prepare("SELECT folder,sum(CASE WHEN folder='inbox' THEN unread ELSE 1 END) FROM messages WHERE hidden=0 AND (?1='' OR account=?1) GROUP BY folder")?.query_map([q.account],|r|Ok((r.get(0)?,r.get(1)?)))?.collect::<std::result::Result<_,_>>()?;
        let mut items=self.0.prepare(&format!("SELECT {COLS},substr(m.body,1,200),(SELECT count(*) FROM attachments WHERE id=m.id),m.remote IS NOT NULL,json_remove(m.meta,'$.html'),EXISTS(SELECT 1 FROM changes c WHERE c.id=m.id) FROM messages m{filter} ORDER BY m.time DESC,m.id LIMIT 40 OFFSET {}",q.offset))?.query_map(params_from_iter(&args),row)?.collect::<std::result::Result<Vec<_>,_>>()?;
        if items.iter().any(|m| m.count > 0) {
            let ids: Vec<_> = items.iter().map(|m| m.id.clone()).collect();
            let mut stmt=self.0.prepare("SELECT id,name,size FROM attachments WHERE id IN (SELECT value FROM json_each(?)) ORDER BY pos")?;
            let mut rows = stmt.query([serde_json::to_string(&ids)?])?;
            while let Some(r) = rows.next()? {
                let id: String = r.get(0)?;
                if let Some(m) = items.iter_mut().find(|m| m.id == id) {
                    m.files.push(File {
                        name: r.get(1)?,
                        size: r.get::<_, u32>(2)? as usize,
                        data: String::new(),
                    })
                }
            }
        }
        Ok(Page {
            items,
            total,
            counts,
        })
    }
    pub fn files(&self, q: Query) -> Result<Page<Attachment>> {
        let (filter, mut args) = condition(&q, true);
        let mut from = format!(" FROM attachments f JOIN messages m ON m.id=f.id{filter}");
        let counts = self
            .0
            .prepare(&format!("SELECT f.kind,count(*){from} GROUP BY f.kind"))?
            .query_map(params_from_iter(&args), |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (key, value) in [("kind", q.kind), ("format", q.format)] {
            if !value.is_empty() {
                from += &format!(" AND f.{key}=?");
                args.push(Value::Text(value))
            }
        }
        let total = self.0.query_row(
            &format!("SELECT count(*){from}"),
            params_from_iter(&args),
            |r| r.get(0),
        )?;
        let items=self.0.prepare(&format!("SELECT m.id,f.pos,f.name,f.size,m.sender,m.address,m.account,m.time,f.kind,f.format{from} ORDER BY m.time DESC,m.id,f.pos LIMIT 40 OFFSET {}",q.offset))?.query_map(params_from_iter(&args),|r|Ok(Attachment{id:r.get(0)?,pos:r.get(1)?,name:r.get(2)?,size:r.get(3)?,sender:r.get(4)?,address:r.get(5)?,account:r.get(6)?,time:r.get(7)?,kind:r.get(8)?,format:r.get(9)?}))?.collect::<std::result::Result<_,_>>()?;
        Ok(Page {
            items,
            total,
            counts,
        })
    }
    pub fn file(&self, id: &str, pos: u32) -> Result<File> {
        let mut f = self
            .message(id)?
            .files
            .into_iter()
            .nth(pos as usize)
            .ok_or(Error::Conflict)?;
        let data: Option<Vec<u8>> = self.0.query_row(
            "SELECT data FROM attachments WHERE id=? AND pos=?",
            params![id, pos],
            |r| r.get(0),
        )?;
        if let Some(bytes) = data {
            f.data = STANDARD.encode(bytes)
        } else {
            let remote = self.remote_file(id, pos)?;
            if remote.name != f.name || remote.size != f.size {
                return Err(Error::Conflict);
            }
            self.0.execute(
                "UPDATE attachments SET data=?,cachedAt=unixepoch() WHERE id=? AND pos=?",
                params![
                    STANDARD.decode(&remote.data).map_err(|_| Error::Conflict)?,
                    id,
                    pos
                ],
            )?;
            f = remote;
        }
        Ok(f)
    }
    pub fn change(&mut self, ids: Vec<String>, action: &str, value: &str) -> Result<()> {
        let update = match action {
            "unread" => "unread=(?1='1')",
            "starred" => "starred=(?1='1')",
            "todo" => "todo=(?1='1')",
            "label" => "label=?1",
            "move" if matches!(value, "archive" | "trash" | "inbox" | "spam") => {
                "prior=CASE WHEN ?1='trash' THEN CASE WHEN folder='trash' THEN prior ELSE folder END END,folder=?1"
            }
            "restore" => {
                "folder=CASE WHEN prior IN ('archive','sent','spam','drafts') THEN prior ELSE 'inbox' END,prior=NULL"
            }
            "cancel" => "folder='drafts',time=unixepoch(),prior=?1",
            "reject" => "folder='rejected',prior=?1",
            _ => return Err(Error::Invalid("不支持此操作")),
        };
        let guard = match action {
            "cancel" => "folder='later'",
            "reject" => "folder='pending'",
            "move" => "folder NOT IN ('pending','rejected','later','sending')",
            "restore" => "folder='trash'",
            _ => "folder!='sending'",
        };
        let tx = self.0.transaction()?;
        for id in ids {
            if tx.execute(
                &format!("UPDATE messages SET {update} WHERE id=?2 AND hidden=0 AND {guard}"),
                params![value, id],
            )? != 1
            {
                return Err(Error::Conflict);
            }
            if matches!(action, "move" | "starred" | "unread") {
                replica::enqueue(&tx, &id, action, value)?;
            } else if action == "restore" {
                let destination: String =
                    tx.query_row("SELECT folder FROM messages WHERE id=?", [&id], |r| {
                        r.get(0)
                    })?;
                replica::enqueue(&tx, &id, "move", &destination)?;
            }
            if action == "reject" {
                tx.execute("INSERT INTO audit(time,account,actor,action,target) SELECT unixepoch(),account,'本机用户','拒绝发信',id FROM messages WHERE id=?",[id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
