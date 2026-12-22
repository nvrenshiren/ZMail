use crate::{Account, Error, Result, network::Session};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use imap_proto::types::NameAttribute as Attr;
use std::collections::BTreeMap;

// Decode modified UTF-7 only for matching. Commands use the exact wire name from LIST.
pub(crate) fn display(raw: &str) -> String {
    let mut part = raw;
    let mut result = String::new();
    while let Some((prefix, encoded)) = part.split_once('&') {
        result.push_str(prefix);
        let Some((data, tail)) = encoded.split_once('-') else {
            return raw.to_owned();
        };
        if data.is_empty() {
            result.push('&');
        } else {
            let Ok(bytes) = STANDARD_NO_PAD.decode(data.replace(',', "/")) else {
                return raw.to_owned();
            };
            if !bytes.len().is_multiple_of(2) {
                return raw.to_owned();
            }
            let wide = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_be_bytes([b[0], b[1]]))
                .collect::<Vec<_>>();
            let Ok(text) = String::from_utf16(&wide) else {
                return raw.to_owned();
            };
            result.push_str(&text);
        }
        part = tail;
    }
    result.push_str(part);
    result
}

fn role(name: &str, attrs: &[Attr<'_>], gmail: bool) -> Option<(&'static str, bool)> {
    if attrs.contains(&Attr::NoSelect) {
        return None;
    }
    for (attr, kind) in [
        (Attr::Sent, "sent"),
        (Attr::Trash, "trash"),
        (Attr::Drafts, "drafts"),
        (Attr::Junk, "spam"),
        (Attr::Archive, "archive"),
    ] {
        if attrs.contains(&attr) {
            return Some((kind, true));
        }
    }
    if gmail && attrs.contains(&Attr::All) {
        return Some(("archive", true));
    }
    let decoded = display(name).to_lowercase();
    let short = decoded
        .strip_prefix("inbox.")
        .or_else(|| decoded.strip_prefix("inbox/"))
        .or_else(|| decoded.strip_prefix("[gmail]/"))
        .unwrap_or(&decoded);
    Some((
        match short {
            "sent" | "sent items" | "sent messages" | "sent mail" | "已发送" | "已发邮件"
            | "已发送邮件" | "发件箱" | "已傳送" => "sent",
            "draft" | "drafts" | "草稿箱" | "草稿" => "drafts",
            "deleted messages" | "trash" | "deleted items" | "已删除" | "已删除邮件" | "回收站"
            | "废纸篓" | "已刪除" => "trash",
            "junk" | "spam" | "junk email" | "junk e-mail" | "垃圾邮件" | "垃圾箱" | "广告邮件" => {
                "spam"
            }
            "archive"
            | "archives"
            | "archive mail"
            | "archived"
            | "归档"
            | "已归档"
            | "存档"
            | "邮件归档"
            | "归档邮件"
            | "已归档邮件"
            | "已存档"
            | "歸檔"
            | "封存"
            | "已封存"
            | "其他文件夹/邮件归档"
            | "其他文件夹/归档"
            | "其他文件夹/archive" => "archive",
            "all mail" | "所有邮件" if gmail => "archive",
            _ => return None,
        },
        false,
    ))
}

pub type Folders = BTreeMap<String, String>;
pub fn discover(s: &mut Session, a: &Account, pending: bool) -> Result<Folders> {
    Ok(catalog(s, a, pending)?.0)
}

// Do not create mailboxes on login, diagnostics, or read-only polling. A
// user-selected mapping that disappeared must be fixed by the user.
pub(crate) fn ensure_archive(s: &mut Session, a: &Account, map: &mut Folders) -> Result<()> {
    if map.contains_key("archive")
        || a.sync.mapping.contains_key("archive")
        || !a.sync.folders.iter().any(|v| v == "archive")
        || a.provider == "gmail"
    {
        return Ok(());
    }
    let name = match a.provider.as_str() {
        // IMAP modified UTF-7 for 邮件归档.
        "net" | "net2" | "qq" | "tencent" | "ali" => "&kK5O9l9SaGM-",
        _ => "Archive",
    };
    if a.sync.mapping.values().any(|v| v == name) {
        return Ok(());
    }
    // A concurrent client can create the folder first. LIST is authoritative.
    match s.create(name) {
        Ok(()) | Err(imap::Error::No(_) | imap::Error::Bad(_)) => (),
        Err(_) => return Err(Error::Network),
    }
    *map = discover(s, a, true)?;
    Ok(())
}
pub(crate) fn catalog(s: &mut Session, a: &Account, pending: bool) -> Result<(Folders, Folders)> {
    let mut names = Folders::new();
    let mut map = Folders::from([("inbox".into(), "INBOX".into())]);
    if pending || a.sync.folders.iter().any(|f| f != "inbox") {
        for m in s
            .list(Some(""), Some("*"))
            .map_err(|_| Error::Network)?
            .iter()
        {
            let name = m.name();
            if name.contains(['\r', '\n', '\0', '"', '\\']) {
                continue;
            }
            if m.attributes().contains(&Attr::NoSelect) {
                continue;
            }
            names.insert(name.to_owned(), display(name));
            if let Some((kind, prefer)) = role(name, m.attributes(), a.provider == "gmail")
                && (prefer || !map.contains_key(kind))
            {
                map.insert(kind.into(), name.to_owned());
            }
        }
    }
    for (kind, name) in &a.sync.mapping {
        if names.contains_key(name) {
            map.retain(|_, v| v != name);
            map.insert(kind.clone(), name.clone());
        } else {
            map.remove(kind);
        }
    }
    Ok((map, names))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn special_use_and_chinese_folders() {
        for (name, expected) in [
            ("已发送", "sent"),
            ("草稿箱", "drafts"),
            ("垃圾邮件", "spam"),
            ("已删除", "trash"),
            ("归档", "archive"),
        ] {
            let bytes = name
                .encode_utf16()
                .flat_map(u16::to_be_bytes)
                .collect::<Vec<_>>();
            let raw = format!("&{}-", STANDARD_NO_PAD.encode(bytes).replace('/', ","));
            assert_eq!(role(&raw, &[], false), Some((expected, false)));
        }
        assert_eq!(role("anything", &[Attr::Sent], false), Some(("sent", true)));
        assert_eq!(role("all", &[Attr::All], false), None);
        assert_eq!(role("all", &[Attr::All], true), Some(("archive", true)));
        assert_eq!(role("Personal/Trash", &[], false), None);
        assert_eq!(
            role("&UXZO1mWHTvZZOQ-/&kK5O9l9SaGM-", &[], false),
            Some(("archive", false))
        );
        assert_eq!(role("&kK5O9l9SaGM-", &[], false), Some(("archive", false)));
        assert_eq!(role("Projects/Archive", &[], false), None);
    }
}
