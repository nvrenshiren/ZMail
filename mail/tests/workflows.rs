use zmail_core::*;
#[test]
fn mailbox_and_agent_flow() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("isolated.sqlite3");
    let mut db = Store::open(&path).unwrap();
    assert!(db.settings().unwrap().accounts.is_empty());
    let token = db.grant("tester", true).unwrap();
    db.demo().unwrap();
    db.demo().unwrap();
    let mut a = db.accounts().unwrap().remove(0);
    assert_eq!(a.email, DEMO);
    a.sync.mode = "custom".into();
    a.sync.period = 10;
    db.update(a).unwrap();
    let mut p = db.prefs().unwrap();
    p.period = 30;
    db.save_prefs(p).unwrap();
    let mut db = Store::open(&path).unwrap();
    assert_eq!(db.accounts().unwrap()[0].period(&db.prefs().unwrap()), 600);
    let page = db
        .list(Query {
            folder: "inbox".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(page.total, 8);
    let id = page.items[0].id.clone();
    let initial = db.message(&id).unwrap();
    assert_eq!(initial.files.len(), 2);
    assert!(
        db.change(vec![id.clone(), "bad-id".into()], "move", "trash")
            .is_err()
    );
    assert_eq!(db.message(&id).unwrap().folder, "inbox");
    db.change(vec![id.clone()], "move", "archive").unwrap();
    assert_eq!(db.message(&id).unwrap().folder, "archive");
    let files = db
        .files(Query {
            kind: "doc".into(),
            format: "sheet".into(),
            text: "陈予安".into(),
            account: DEMO.into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(files.total, 1);
    assert_eq!(files.items[0].id, id);
    let draft = Draft {
        account: DEMO.into(),
        to: "recipient@example.org".into(),
        subject: "测试".into(),
        body: "内容".into(),
        files: vec![db.file(&id, 0).unwrap()],
        ..Default::default()
    };
    let result = db.submit(draft.clone(), SendMode::Send).unwrap();
    assert_eq!(db.message(&result).unwrap().folder, "sent");
    let mut delayed = Draft {
        when: 4102444800,
        ..draft.clone()
    };
    let scheduled = db.submit(delayed.clone(), SendMode::Schedule).unwrap();
    assert!(!db.dispatch_due().unwrap());
    db.change(vec![scheduled.clone()], "cancel", "").unwrap();
    assert_eq!(db.message(&scheduled).unwrap().folder, "drafts");
    delayed.id = scheduled;
    db.submit(delayed, SendMode::Send).unwrap();
    let mut proposal = Draft {
        files: vec![],
        ..draft
    };
    let result = db
        .agent(&token, AgentCommand::Propose(proposal.clone()))
        .unwrap();
    proposal.id = result["id"].as_str().unwrap().into();
    assert!(db.submit(proposal.clone(), SendMode::Send).is_err());
    let sent = db.submit(proposal.clone(), SendMode::Approve).unwrap();
    assert!(db.submit(proposal, SendMode::Approve).is_err());
    assert_eq!(db.message(&sent).unwrap().folder, "sent");
    db.remove(DEMO).unwrap();
    assert_eq!(db.files(Query::default()).unwrap().total, 0);
    assert!(db.message(&sent).is_err());
}
#[test]
fn same_provider_different_addresses_cross_account_query() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.sqlite");
    let mut db = Store::open(&path).unwrap();
    let session = db.grant("test", false).unwrap();
    let seed = rusqlite::Connection::open(&path).unwrap();
    for i in 0..2 {
        let email = format!("same{i}@example.org");
        let a = Account {
            email: email.clone(),
            name: format!("test{i}"),
            provider: "qq".into(),
            ..Default::default()
        };
        seed.execute(
            "INSERT INTO accounts(email,config,credential) VALUES(?,?,?)",
            rusqlite::params![
                email,
                serde_json::to_string(&a).unwrap(),
                format!("test-key-{i}")
            ],
        )
        .unwrap();
        db.submit(
            Draft {
                account: email,
                subject: format!("draft{i}"),
                ..Default::default()
            },
            SendMode::Draft,
        )
        .unwrap();
    }
    let accounts = db.agent(&session, AgentCommand::Accounts).unwrap();
    assert_eq!(accounts.as_array().unwrap().len(), 2);
    assert!(!accounts.to_string().contains("test-key-"));
    assert_eq!(
        db.agent(&session, AgentCommand::Search(Query::default()))
            .unwrap()["total"],
        2
    );
    assert_eq!(
        db.agent(
            &session,
            AgentCommand::Search(Query {
                account: "same1@example.org".into(),
                ..Default::default()
            })
        )
        .unwrap()["total"],
        1
    );
}
