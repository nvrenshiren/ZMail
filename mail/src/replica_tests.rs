//! Isolated IMAP wire fixtures. No real account or system credentials are used.
use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

fn fixture(
    mut respond: impl FnMut(&str, Option<&[u8]>) -> String + Send + 'static,
) -> (Session, thread::JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let mut lines = BufReader::new(stream.try_clone().unwrap());
        stream.write_all(b"* OK fixture\r\n").unwrap();
        loop {
            let mut line = String::new();
            if lines.read_line(&mut line).unwrap() == 0 {
                break;
            }
            let (tag, cmd) = line.trim_end().split_once(' ').unwrap();
            let mut literal = None;
            if cmd.starts_with("APPEND") {
                let size = cmd
                    .rsplit_once('{')
                    .unwrap()
                    .1
                    .trim_end_matches('}')
                    .parse::<usize>()
                    .unwrap();
                stream.write_all(b"+ send\r\n").unwrap();
                let mut bytes = vec![0; size + 2];
                lines.read_exact(&mut bytes).unwrap();
                literal = Some(bytes);
            }
            let reply = if cmd.starts_with("LOGIN") || cmd == "LOGOUT" {
                String::new()
            } else {
                respond(cmd, literal.as_deref())
            };
            if reply.starts_with('[') {
                write!(stream, "{tag} OK {reply}\r\n").unwrap()
            } else {
                write!(stream, "{reply}{tag} OK completed\r\n").unwrap()
            }
            if cmd == "LOGOUT" {
                break;
            }
        }
    });
    let tcp = TcpStream::connect(addr).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    let mut c = imap::Client::<imap::Connection>::new(Box::new(tcp));
    c.read_greeting().unwrap();
    (c.login("fixture", "fixture").unwrap(), handle)
}
fn setup() -> (tempfile::TempDir, Store, Account, Folders) {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::open(&dir.path().join("test.sqlite3")).unwrap();
    let a = Account {
        email: "sync@example.org".into(),
        ..Default::default()
    };
    db.0.execute(
        "INSERT INTO accounts(email,config,credential) VALUES(?,?,'fixture')",
        params![a.email, serde_json::to_string(&a).unwrap()],
    )
    .unwrap();
    let m = Mail {
        id: "one".into(),
        account: a.email.clone(),
        folder: "inbox".into(),
        unread: true,
        meta: Metadata {
            message_id: "one@example.org".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    store::insert(&db.0, &m, Some(r#"["INBOX",12,42]"#), None).unwrap();
    (
        dir,
        db,
        a,
        Folders::from([
            ("inbox".into(), "INBOX".into()),
            ("archive".into(), "Archive".into()),
            ("drafts".into(), "Drafts".into()),
            ("sent".into(), "Sent".into()),
        ]),
    )
}
fn selected(validity: u32) -> String {
    format!("* 1 EXISTS\r\n* OK [UIDVALIDITY {validity}] valid\r\n")
}
fn header(uid: u32, wire: &str) -> String {
    let h = format!("Message-ID: <{wire}>\r\n\r\n");
    format!(
        "* 1 FETCH (UID {uid} BODY[HEADER] {{{}}}\r\n{h})\r\n",
        h.len()
    )
}

#[test]
fn offline_changes_survive_restart_move_and_rebind() {
    let (dir, mut db, a, map) = setup();
    for (action, value) in [("unread", "0"), ("starred", "1"), ("move", "archive")] {
        db.change(vec!["one".into()], action, value).unwrap();
    }
    drop(db);
    let mut db = Store::open(&dir.path().join("test.sqlite3")).unwrap();
    let (mut seen, mut star, mut moved) = (false, false, false);
    let (mut session, server) = fixture(move |cmd, _| {
        if cmd.starts_with("SELECT ") {
            return selected(12);
        }
        if cmd.starts_with("EXAMINE ") {
            return selected(21);
        }
        if cmd.starts_with("UID STORE 42 +FLAGS.SILENT") {
            if cmd.contains("Seen") {
                seen = true
            } else if cmd.contains("Flagged") {
                star = true
            } else {
                panic!("{cmd}")
            }
            return String::new();
        }
        if cmd.starts_with("UID FETCH 42") {
            if moved {
                return String::new();
            }
            return if seen && star {
                "* 1 FETCH (UID 42 FLAGS (\\Seen \\Flagged))\r\n".into()
            } else {
                "* 1 FETCH (UID 42 FLAGS ())\r\n".into()
            };
        }
        if cmd == "CAPABILITY" {
            return "* CAPABILITY IMAP4rev1 MOVE UIDPLUS\r\n".into();
        }
        if cmd.starts_with("UID MOVE 42 ") {
            assert!(seen && star && !moved);
            moved = true;
            return String::new();
        }
        if cmd.starts_with("UID SEARCH") {
            assert!(moved);
            return "* SEARCH 81\r\n".into();
        }
        if cmd.starts_with("UID FETCH 81") {
            return header(81, "one@example.org");
        }
        panic!("{cmd}")
    });
    let mut results = SyncResult::default();
    db.push(&mut session, &a, "fixture", &map, &mut results)
        .unwrap();
    assert_eq!(
        results.pushed,
        1,
        "{:?}",
        db.pending_changes().unwrap().first().map(|c| &c.issue)
    );
    assert_eq!(
        db.0.query_row("SELECT remote FROM messages WHERE id='one'", [], |r| r
            .get::<_, String>(
            0
        ))
        .unwrap(),
        r#"["Archive",21,81]"#
    );
    assert!(db.pending_changes().unwrap().is_empty());
    session.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn changed_validity_blocks_writes_and_server_removal_hides_clean_rows() {
    let (_dir, mut db, a, map) = setup();
    db.change(vec!["one".into()], "move", "archive").unwrap();
    let (mut s, server) = fixture(|cmd, _| {
        assert!(cmd.starts_with("SELECT"));
        selected(13)
    });
    let mut out = SyncResult::default();
    db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
    db.reconcile(&mut s, &a, "INBOX", 13, &mut out).unwrap();
    assert_eq!(out.errors, 1);
    assert!(db.message("one").unwrap().pending_sync);
    db.keep_local("one").unwrap();
    assert!(!db.message("one").unwrap().remote);
    s.logout().unwrap();
    server.join().unwrap();
    let (_dir, mut db, a, _) = setup();
    let (mut s, server) = fixture(|cmd, _| {
        if cmd.starts_with("UID SEARCH") {
            return "* SEARCH\r\n".into();
        }
        assert!(cmd.starts_with("UID FETCH"));
        String::new()
    });
    db.reconcile(&mut s, &a, "INBOX", 12, &mut out).unwrap();
    assert_eq!(out.removed, 1);
    assert_eq!(db.list(Query::default()).unwrap().total, 0);
    assert!(db.message("one").is_err());
    s.logout().unwrap();
    server.join().unwrap();
}
#[test]
fn draft_appenduid_and_outgoing_sent_copy_are_idempotent() {
    let (_dir, mut db, a, map) = setup();
    let draft = Draft {
        account: a.email.clone(),
        body: "unsent".into(),
        meta: Metadata {
            html: "<p><strong>unsent</strong></p>".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = db.submit(draft, SendMode::Draft).unwrap();
    let wire = db.message(&id).unwrap().meta.message_id;
    let expected = wire.clone();
    let (mut s, server) = fixture(move |cmd, data| {
        if cmd.starts_with("EXAMINE") {
            return selected(4);
        }
        if cmd.starts_with("UID SEARCH") {
            return "* SEARCH\r\n".into();
        }
        assert!(cmd.starts_with("APPEND ") && cmd.contains("\\Draft"));
        let copy = String::from_utf8_lossy(data.unwrap());
        assert!(
            copy.contains(&expected)
                && copy.contains("multipart/alternative")
                && !copy.contains("draft@zmail.invalid")
        );
        "[APPENDUID 4 77] done".into()
    });
    let mut out = SyncResult::default();
    db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
    assert_eq!(out.pushed, 1);
    assert!(db.message(&id).unwrap().remote);
    s.logout().unwrap();
    server.join().unwrap();
    db.0.execute(
        "UPDATE messages SET remote=NULL,folder='sent',time=0 WHERE id=?",
        [&id],
    )
    .unwrap();
    upload(&db.0, &id, "sent").unwrap();
    let (mut s, server) = fixture(move |cmd, _| {
        if cmd.starts_with("EXAMINE") {
            return selected(5);
        }
        if cmd.starts_with("UID SEARCH") {
            return "* SEARCH 92\r\n".into();
        }
        if cmd.starts_with("UID FETCH 92") {
            return header(92, &wire);
        }
        panic!("No duplicate APPEND expected: {cmd}")
    });
    db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
    assert_eq!(out.pushed, 2);
    assert!(db.message(&id).unwrap().remote);
    s.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn migration_preserves_v2_local_drafts_without_replaying_old_actions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite3");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(include_str!("schema.sql")).unwrap();
    old.execute_batch(include_str!("upgrade.sql")).unwrap();
    let address = "user@example.org";
    old.execute(
        "INSERT INTO accounts(email,config,credential) VALUES(?,?,'unused')",
        params![
            address,
            serde_json::json!({"email":address,"sync":{"period":10}}).to_string()
        ],
    )
    .unwrap();
    old.execute("INSERT INTO messages(id,account,folder,sender,address,recipient,cc,bcc,subject,body,time,unread,starred,todo,label,agent) VALUES('draft',?,'drafts','','','','','','草稿','本地内容',10,0,1,0,'','')",[address]).unwrap();
    old.execute("INSERT INTO attachments(id,pos,name,data,size,kind,format) VALUES('draft',0,'a.txt',x'4142',2,'doc','text')",[]).unwrap();
    drop(old);
    for _ in 0..2 {
        let db = Store::open(&path).unwrap();
        assert!(db.message("draft").unwrap().starred);
        assert_eq!(db.file("draft", 0).unwrap().data, "QUI=");
        assert_eq!(db.accounts().unwrap()[0].sync.period, 10);
        assert!(db.pending_changes().unwrap().is_empty());
        assert_eq!(
            db.0.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
    }
}

#[test]
fn copyuid_only_accepts_a_single_matching_source() {
    assert_eq!(
        copy_uid(
            b"* OK [COPYUID 50 89 102] copied\r\na5 OK done\r\n",
            89,
            "Trash"
        ),
        Some(("Trash".into(), 50, 102))
    );
    assert_eq!(
        copy_uid(b"a5 OK [COPYUID 40 19 444] copied\r\n", 89, "Trash"),
        None
    );
}

#[test]
fn literal_search_rebuild_and_draft_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Store::open(&dir.path().join("index.sqlite3")).unwrap();
    db.demo().unwrap();
    let draft = Draft {
        account: DEMO.into(),
        body: "资料表格".into(),
        ..Default::default()
    };
    let id = db.submit(draft.clone(), SendMode::Draft).unwrap();
    let query = |text: &str| Query {
        text: text.into(),
        ..Default::default()
    };
    assert_eq!(db.list(query("资料表格")).unwrap().total, 1);
    db.submit(
        Draft {
            id,
            body: "修改后的草稿".into(),
            ..draft
        },
        SendMode::Draft,
    )
    .unwrap();
    assert_eq!(db.list(query("资料表格")).unwrap().total, 0);
    db.rebuild().unwrap();
    assert_eq!(db.list(query("后的草稿")).unwrap().total, 1);
    assert_eq!(db.list(query("修改")).unwrap().total, 1);
    assert_eq!(db.list(query("abc\"xyz")).unwrap().total, 0);
}

#[test]
fn uncertain_append_is_not_repeated_after_reopening() {
    let (dir, mut db, a, map) = setup();
    let id = db
        .submit(
            Draft {
                account: a.email.clone(),
                body: "keep me".into(),
                ..Default::default()
            },
            SendMode::Draft,
        )
        .unwrap();
    db.0.execute("UPDATE changes SET phase='append' WHERE id=?", [&id])
        .unwrap();
    drop(db);
    let mut db = Store::open(&dir.path().join("test.sqlite3")).unwrap();
    let (mut s, server) = fixture(|cmd, _| {
        if cmd.starts_with("EXAMINE") {
            return selected(5);
        }
        if cmd.starts_with("UID SEARCH") {
            return "* SEARCH\r\n".into();
        }
        panic!("unconfirmed APPEND must not be retried: {cmd}")
    });
    let mut out = SyncResult::default();
    db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
    assert_eq!(out.errors, 1);
    assert!(
        db.pending_changes().unwrap()[0]
            .issue
            .contains("暂停重复上传")
    );
    assert_eq!(db.message(&id).unwrap().body, "keep me");
    s.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn uidplus_fallback_copies_before_removing_only_the_selected_uid() {
    check_uidplus_copy(true);
}
#[test]
fn uidplus_mismatched_copy_never_marks_or_expunge_source() {
    check_uidplus_copy(false);
}
fn check_uidplus_copy(intact: bool) {
    let (_dir, mut db, a, map) = setup();
    db.change(vec!["one".into()], "move", "archive").unwrap();
    let (mut copied, mut marked, mut gone) = (false, false, false);
    let (mut s, server) = fixture(move |cmd, _| {
        if cmd.starts_with("EXAMINE") {
            return selected(31);
        }
        if cmd.starts_with("SELECT") {
            return selected(12);
        }
        if cmd == "CAPABILITY" {
            return "* CAPABILITY IMAP4rev1 UIDPLUS\r\n".into();
        }
        if cmd.starts_with("UID SEARCH") {
            return if copied {
                "* SEARCH 37\r\n".into()
            } else {
                "* SEARCH\r\n".into()
            };
        }
        if cmd.starts_with("UID FETCH 37")
            || cmd.starts_with("UID FETCH 42")
                && (cmd.contains("RFC822.SIZE") || cmd.contains("PEEK[]"))
        {
            let uid = if cmd.starts_with("UID FETCH 42") {
                42
            } else {
                37
            };
            let body = if intact || uid == 42 {
                "unchanged"
            } else {
                "wrong"
            };
            let data = format!("Subject: \r\nMessage-ID: <one@example.org>\r\n\r\n{body}");
            if cmd.contains("RFC822.SIZE") {
                return format!("* 1 FETCH (UID {uid} RFC822.SIZE {})\r\n", data.len());
            }
            if cmd.contains("PEEK[]") {
                return format!(
                    "* 1 FETCH (UID {uid} FLAGS () BODY[] {{{}}}\r\n{data})\r\n",
                    data.len()
                );
            }
            return header(37, "one@example.org");
        }
        if cmd.starts_with("UID FETCH 42") {
            return if gone {
                String::new()
            } else {
                "* 1 FETCH (UID 42 FLAGS ())\r\n".into()
            };
        }
        if cmd.starts_with("UID COPY 42 ") {
            assert!(!copied);
            copied = true;
            return String::new();
        }
        if cmd == r"UID STORE 42 +FLAGS.SILENT (\Deleted)" {
            assert!(copied && intact);
            marked = true;
            return String::new();
        }
        if cmd == "UID EXPUNGE 42" {
            assert!(marked);
            gone = true;
            return "* 1 EXPUNGE\r\n".into();
        }
        panic!("unexpected operation {cmd}")
    });
    let mut out = SyncResult::default();
    db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
    assert_eq!(out.pushed, u32::from(intact));
    assert_eq!(out.errors, u32::from(!intact));
    assert_eq!(db.message("one").unwrap().pending_sync, !intact);
    if !intact {
        assert!(
            db.pending_changes().unwrap()[0]
                .issue
                .contains("未删除原件")
        );
    }
    assert_eq!(db.message("one").unwrap().folder, "archive");
    s.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn qq_rewritten_sent_copy_requires_one_verified_match() {
    for collision in [false, true] {
        let (_dir, mut db, mut a, map) = setup();
        a.provider = "qq".into();
        db.0.execute(
            "UPDATE accounts SET config=?",
            [serde_json::to_string(&a).unwrap()],
        )
        .unwrap();
        let mut m = Mail {
            account: a.email.clone(),
            address: a.email.clone(),
            to: "to@example.org".into(),
            id: "local".into(),
            folder: "sent".into(),
            subject: "QQ copy".into(),
            body: "verification".into(),
            time: now(),
            meta: Metadata {
                message_id: "original@example.org".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        store::insert(&db.0, &m, None, None).unwrap();
        upload(&db.0, "local", "sent").unwrap();
        db.0.execute("UPDATE changes SET phase='append' WHERE id='local'", [])
            .unwrap();
        m.meta.message_id = "new@example.org".into();
        m.id = "imported".into();
        store::insert(&db.0, &m, Some(r#"["Sent",8,71]"#), None).unwrap();
        if collision {
            m.id = "other".into();
            store::insert(&db.0, &m, Some(r#"["Sent",8,72]"#), None).unwrap();
        }
        let (mut s, server) = fixture(|cmd, _| {
            if cmd.starts_with("EXAMINE") {
                return selected(8);
            }
            if cmd.starts_with("UID FETCH") {
                let data = "From: sync@example.org\r\nTo: to@example.org\r\nSubject: QQ copy\r\nMessage-ID: <new@example.org>\r\n\r\nverification";
                if cmd.contains("RFC822.SIZE") {
                    return format!("* 1 FETCH (UID 71 RFC822.SIZE {})\r\n", data.len());
                }
                return format!(
                    "* 1 FETCH (UID 71 FLAGS (\\Seen) BODY[] {{{}}}\r\n{data})\r\n",
                    data.len()
                );
            }
            panic!("must not mutate the server: {cmd}")
        });
        let mut out = SyncResult::default();
        db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
        s.logout().unwrap();
        server.join().unwrap();
        let local = db.message("local").unwrap();
        if collision {
            assert_eq!(out.errors, 1);
            assert!(local.pending_sync && !local.remote);
            assert!(db.message("imported").unwrap().remote);
        } else {
            assert_eq!(out.pushed, 1);
            assert!(!local.pending_sync && local.remote);
            assert_eq!(local.meta.message_id, "new@example.org");
            assert!(db.message("imported").is_err());
            assert!(db.message("one").unwrap().remote);
        }
    }
}

#[test]
fn qq_empty_search_checks_exact_recent_ids_without_reading_bodies() {
    let (mut s, server) = fixture(|cmd, _| {
        if cmd.starts_with("EXAMINE") {
            return "* 47 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\n".into();
        }
        if cmd.starts_with("UID SEARCH HEADER Message-ID") {
            return "* SEARCH\r\n".into();
        }
        if cmd == "FETCH 16:47 (UID FLAGS BODY.PEEK[HEADER.FIELDS (MESSAGE-ID)])" {
            return format!(
                "{}{}",
                header(34, "prefix-test@example.org"),
                header(73, "test@example.org")
            )
            .replace("BODY[HEADER]", "BODY[HEADER.FIELDS (MESSAGE-ID)]");
        }
        if cmd == "UID FETCH 73 (UID FLAGS BODY.PEEK[HEADER])" {
            return header(73, "test@example.org");
        }
        panic!("unexpected {cmd}");
    });
    assert_eq!(
        find(&mut s, "Sent", "test@example.org", true).unwrap(),
        Some(("Sent".to_owned(), 7, 73))
    );
    s.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn standalone_header_search_does_not_accept_deleted_rows() {
    let (mut s, server) = fixture(|cmd, _| {
        if cmd.starts_with("EXAMINE") {
            return selected(26);
        }
        if cmd.starts_with("UID SEARCH HEADER Message-ID") {
            return "* SEARCH 54\r\n".into();
        }
        if cmd == "UID FETCH 54 (UID FLAGS BODY.PEEK[HEADER])" {
            return header(54, "test@example.org").replace("UID 54", "UID 54 FLAGS (\\Deleted)");
        }
        panic!("unexpected {cmd}");
    });
    assert!(matches!(
        find(&mut s, "Sent", "test@example.org", false),
        Err(Error::Invalid(_))
    ));
    s.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn qq_move_rechecks_destination_epoch_instead_of_trusting_copyuid() {
    let (_dir, mut db, mut a, map) = setup();
    a.provider = "qq".into();
    db.change(vec!["one".into()], "move", "archive").unwrap();
    let mut moved = false;
    let (mut s, server) = fixture(move |cmd, _| {
        if cmd.starts_with("SELECT ") {
            return selected(12);
        }
        if cmd.starts_with("EXAMINE ") {
            return selected(21);
        }
        if cmd.starts_with("UID FETCH 42") {
            return if moved {
                String::new()
            } else {
                "* 1 FETCH (UID 42 FLAGS ())\r\n".into()
            };
        }
        if cmd == "CAPABILITY" {
            return "* CAPABILITY IMAP4rev1 MOVE UIDPLUS\r\n".into();
        }
        if cmd.starts_with("UID MOVE 42 ") {
            assert!(!moved);
            moved = true;
            return "[COPYUID 12 42 81] moved".into();
        }
        if cmd.starts_with("UID FETCH 81") {
            assert!(moved);
            return header(81, "one@example.org");
        }
        panic!("{cmd}")
    });
    let mut out = SyncResult::default();
    db.push(&mut s, &a, "fixture", &map, &mut out).unwrap();
    assert_eq!((out.pushed, out.errors), (1, 0));
    let remote: String =
        db.0.query_row("SELECT remote FROM messages WHERE id='one'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(remote, r#"["Archive",21,81]"#);
    s.logout().unwrap();
    server.join().unwrap();
}

#[test]
fn trash_restores_previous_folder_and_queues_the_actual_destination() {
    let (_dir, mut db, a, _) = setup();
    assert!(bound(&a, "trash") && bound(&a, "archive"));
    for previous in ["archive", "inbox", "spam"] {
        db.change(vec!["one".into()], "move", previous).unwrap();
        for _ in 0..2 {
            db.change(vec!["one".into()], "move", "trash").unwrap();
        }
        db.change(vec!["one".into()], "restore", "").unwrap();
        let (folder, dest, prior): (String, String, Option<String>) =
            db.0.query_row(
                "SELECT folder,dest,prior FROM messages JOIN changes USING(id) WHERE id='one'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(folder, previous);
        assert_eq!(dest, previous);
        assert!(prior.is_none());
        assert!(db.change(vec!["one".into()], "restore", "").is_err());
    }
}

#[test]
fn remote_restore_keeps_identity_without_reapplying_inbox_rules() {
    for provider in ["qq", "net", "net2"] {
        for delayed in [false, true] {
            let (_dir, mut db, mut a, _) = setup();
            a.provider = provider.into();
            a.sync.folders = vec!["inbox".into(), "trash".into()];
            db.0.execute(
                "UPDATE accounts SET config=?",
                [serde_json::to_string(&a).unwrap()],
            )
            .unwrap();
            db.0.execute("UPDATE messages SET remote='[\"Trash\",3,42]',folder='trash',label='work',todo=1,hidden=?",[delayed]).unwrap();
            db.0.execute(
                "INSERT INTO cursors(account,box,validity,uid) VALUES(?,'INBOX',12,80)",
                [&a.email],
            )
            .unwrap();
            let mut prefs = Prefs::default();
            prefs.rules.push(Rule {
                keyword: "probe".into(),
                field: "subject".into(),
                enabled: true,
                action: "archive".into(),
                ..Default::default()
            });
            db.0.execute("UPDATE messages SET subject='probe'", [])
                .unwrap();
            let mut inbox = false;
            let (session, server) = fixture(move |cmd, _| {
                if cmd.starts_with("LIST ") {
                    return "* LIST (\\Trash) \"/\" \"Trash\"\r\n".into();
                }
                if cmd.starts_with("EXAMINE ") {
                    inbox = cmd.contains("INBOX");
                    return if inbox {
                        format!("{}* OK [UIDNEXT 81] next\r\n", selected(12))
                    } else {
                        "* 0 EXISTS\r\n* OK [UIDVALIDITY 3] valid\r\n".into()
                    };
                }
                if !inbox && cmd.starts_with("UID FETCH 42") {
                    return String::new();
                }
                if !inbox && cmd.starts_with("UID SEARCH UID 42 ") {
                    return "* SEARCH\r\n".into();
                }
                if inbox && cmd.starts_with("UID SEARCH UID 81:*") {
                    return "* SEARCH 81\r\n".into();
                }
                if inbox && cmd.starts_with("UID FETCH 81") {
                    let data = "Subject: probe\r\nMessage-ID: <one@example.org>\r\n\r\n";
                    if cmd.contains("RFC822.SIZE") {
                        return format!("* 1 FETCH (UID 81 RFC822.SIZE {})\r\n", data.len());
                    }
                    return format!(
                        "* 1 FETCH (UID 81 FLAGS () BODY[] {{{}}}\r\n{data})\r\n",
                        data.len()
                    );
                }
                panic!("unexpected: {cmd}")
            });
            let result = db.import_session(&a, "fixture", &prefs, session).unwrap();
            server.join().unwrap();
            assert_eq!(
                (
                    result.added,
                    result.updated,
                    result.removed,
                    result.new_inbox
                ),
                (0, 1, 0, 0)
            );
            let m = db.message("one").unwrap();
            assert_eq!(m.folder, "inbox");
            assert_eq!(m.label, "work");
            assert!(m.todo && !m.pending_sync);
        }
    }
}

#[test]
fn create_missing_archive_on_demand_and_respect_custom_mapping() {
    let mut a = Account {
        provider: "net".into(),
        ..Default::default()
    };
    let mut map = Folders::new();
    let mut created = false;
    let (mut session, server) = fixture(move |cmd, _| {
        if cmd.starts_with("CREATE ") {
            assert!(cmd.contains("&kK5O9l9SaGM-") && !created);
            created = true;
            return String::new();
        }
        assert!(created && cmd.starts_with("LIST "));
        "* LIST () \"/\" \"&kK5O9l9SaGM-\"\r\n".into()
    });
    a.sync.mapping.insert("archive".into(), "Custom".into());
    folders::ensure_archive(&mut session, &a, &mut map).unwrap();
    assert!(map.is_empty());
    a.sync.mapping.clear();
    folders::ensure_archive(&mut session, &a, &mut map).unwrap();
    assert_eq!(map["archive"], "&kK5O9l9SaGM-");
    folders::ensure_archive(&mut session, &a, &mut map).unwrap();
    session.logout().unwrap();
    server.join().unwrap();
}
