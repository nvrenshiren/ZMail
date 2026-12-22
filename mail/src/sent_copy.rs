//! Match QQ's SMTP-generated Sent copy when the provider replaces Message-ID.
//! Only relink a unique, verified copy. Never move or remove server mail here.
use super::*;

fn canonical(s: &str) -> String {
    s.trim_end_matches(['\r', '\n']).replace("\r\n", "\n")
}

fn addresses(input: &str) -> Vec<String> {
    input
        .split([',', ';', '，', '；'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<lettre::message::Mailbox>()
                .map_or_else(|_| s.to_lowercase(), |v| v.email.to_string().to_lowercase())
        })
        .collect()
}

fn same_content(local: &Mail, remote: &Mail) -> bool {
    remote.address.eq_ignore_ascii_case(&local.account)
        && remote.subject == local.subject
        && addresses(&remote.to) == addresses(&local.to)
        && addresses(&remote.cc) == addresses(&local.cc)
        && (remote.bcc.is_empty() || addresses(&remote.bcc) == addresses(&local.bcc))
        && canonical(&remote.body) == canonical(&local.body)
        && (local.meta.html.is_empty()
            || canonical(&local.meta.html) == canonical(&remote.meta.html))
        && remote.files.len() == local.files.len()
        && local
            .files
            .iter()
            .zip(&remote.files)
            .all(|(l, r)| l.name == r.name && l.size == r.size)
}

impl Store {
    pub(super) fn match_sent_copy(
        &mut self,
        s: &mut Session,
        a: &Account,
        j: &Job,
        target: &str,
    ) -> Result<bool> {
        let local = self.message(&j.id)?;
        if local.account != a.email || local.folder != "sent" || local.remote || j.dest.is_some() {
            return Ok(false);
        }
        // Exclude linked local submissions, including an earlier identical send.
        let rows = self
            .0
            .prepare(
                "SELECT m.id, m.remote FROM messages m
             WHERE m.account=? AND m.folder='sent' AND m.hidden=0
               AND m.time BETWEEN ? AND ? AND m.subject=? AND m.remote IS NOT NULL
               AND json_extract(m.remote,'$[0]')=?
               AND NOT EXISTS (SELECT 1 FROM audit WHERE target=m.id AND action='已提交发件服务器')
             LIMIT 4",
            )?
            .query_map(
                params![
                    a.email,
                    local.time - 120,
                    local.time + 120,
                    local.subject,
                    target
                ],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if rows.is_empty() {
            return Ok(false);
        }
        let uncertain =
            || Error::Invalid("无法唯一确认服务商的发件副本，已暂停补存，请核对已发送文件夹");
        if rows.len() >= 4 {
            return Err(uncertain());
        }
        let mut matched = None;
        for (id, raw) in &rows {
            let cached = self.message(id)?;
            if !same_content(&local, &cached) {
                continue;
            }
            if cached.pending_sync || matched.is_some() || !safe_id(&cached.meta.message_id) {
                return Err(uncertain());
            }
            let (_, validity, uid): Address = serde_json::from_str(raw)?;
            if s.examine(target).map_err(imap_error)?.uid_validity != Some(validity) {
                return Err(uncertain());
            }
            let mut full = a.clone();
            full.sync.files = "all".into();
            let received = sync::fetch(s, uid, &full, "sent")?.ok_or_else(uncertain)?;
            if received.meta.message_id != cached.meta.message_id
                || !same_content(&local, &received)
            {
                return Err(uncertain());
            }
            for (pos, attachment) in received.files.iter().enumerate() {
                if self.file(&j.id, pos as u32)?.data != attachment.data {
                    return Err(uncertain());
                }
            }
            matched = Some((cached, raw));
        }
        let Some((copy, raw)) = matched else {
            return Err(uncertain());
        };
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let repeats: i64 = tx.query_row(
            "SELECT count(*) FROM changes JOIN messages USING(id) WHERE upload='sent' AND account=?
             AND subject=? AND time BETWEEN ? AND ?",
            params![a.email, local.subject, copy.time - 120, copy.time + 120],
            |r| r.get(0),
        )?;
        if repeats != 1 {
            return Err(uncertain());
        }
        // Keep the original local id, audit trail, Bcc and attachments. The
        // imported duplicate remains hidden locally and has no server pointer.
        if tx.execute(
            "UPDATE messages SET hidden=1,remote=NULL WHERE id=? AND account=? AND remote=?
             AND hidden=0 AND folder='sent' AND NOT EXISTS(SELECT 1 FROM changes WHERE id=messages.id)",
             params![copy.id,a.email,raw])?!=1 {return Err(Error::Conflict)}
        let mut meta = local.meta.clone();
        meta.message_id = copy.meta.message_id;
        if tx.execute(
            "UPDATE messages SET remote=?,wire=?,threadKey=?,meta=?,label=CASE WHEN label='' THEN ? ELSE label END,
             todo=todo OR ?,unread=coalesce((SELECT unread FROM changes WHERE id=messages.id),?),
             starred=coalesce((SELECT starred FROM changes WHERE id=messages.id),?)
             WHERE id=? AND account=? AND wire=? AND folder='sent' AND remote IS NULL AND hidden=0",
             params![raw,meta.message_id,meta.root(),serde_json::to_string(&meta)?,copy.label,
                     copy.todo,copy.unread,copy.starred,j.id,a.email,local.meta.message_id])?!=1 {
            return Err(Error::Conflict)
        }
        if tx.execute(
            "UPDATE changes SET upload=NULL,phase='',issue='' WHERE id=? AND version=?
            AND phase=? AND upload='sent'",
            params![j.id, j.version, j.phase],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        tx.commit()?;
        Ok(true)
    }
}
