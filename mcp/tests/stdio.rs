//! Local integration test. Requires spawning the Cargo-built MCP binary. Uses only a temporary database.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};
use zmail_core::{DEMO, Store};

struct Client {
    child: Child,
    writer: ChildStdin,
    reader: BufReader<ChildStdout>,
    seq: u32,
}
impl Client {
    fn start(exe: &Path, home: &Path, token: &str) -> Self {
        let mut child = Command::new(exe)
            .env("ZMAIL_HOME", home)
            .env("ZMAIL_TOKEN", token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut client = Client {
            writer: child.stdin.take().unwrap(),
            reader: BufReader::new(child.stdout.take().unwrap()),
            child,
            seq: 0,
        };
        client.initialize();
        client
    }

    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.seq += 1;
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if !method.starts_with("notifications") {
            msg["id"] = self.seq.into()
        }
        writeln!(self.writer, "{msg}").unwrap();
        if method.starts_with("notifications") {
            return Value::Null;
        }
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn initialize(&mut self) {
        let init = self.rpc(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}),
        );
        assert!(
            init["result"]["capabilities"]["tools"].is_object(),
            "{init}"
        );
        self.rpc("notifications/initialized", json!({}));
        let tools = self.rpc("tools/list", json!({}));
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 8);
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.rpc("tools/call", json!({"name":name,"arguments":args}))
    }

    fn finish(mut self) {
        drop(self.writer);
        assert!(self.child.wait().unwrap().success());
    }
}

#[test]
fn two_clients_read_and_revocation() {
    exercise_clients(Path::new(env!("CARGO_BIN_EXE_zmail-mcp")));
}

#[cfg(windows)]
#[test]
#[ignore = "requires the versioned local preview from scripts/local-preview.ps1"]
fn versioned_windows_preview() {
    let bin = Path::new(env!("CARGO_BIN_EXE_zmail-mcp"));
    let target = bin
        .ancestors()
        .find(|dir| dir.ends_with("debug") || dir.ends_with("release"))
        .and_then(Path::parent)
        .expect("missing Cargo profile directory");
    let exe = target
        .join("release")
        .join(format!("zmail-mcp-v{}.exe", env!("CARGO_PKG_VERSION")));
    assert!(exe.is_file(), "build the local preview before testing");
    exercise_clients(&exe);
}

fn exercise_clients(exe: &Path) {
    let home = tempfile::tempdir().unwrap();
    let mut db = Store::open(&home.path().join("mail.sqlite3")).unwrap();
    let read = db.grant("只读测试", false).unwrap();
    let propose = db.grant("拟稿测试", true).unwrap();
    let mut reader = Client::start(exe, home.path(), &read);
    let mut writer = Client::start(exe, home.path(), &propose);
    for client in [&mut reader, &mut writer] {
        let before = client.call("list_accounts", json!({}));
        assert_eq!(before["result"]["content"][0]["text"], "[]");
    }
    db.demo().unwrap();
    for (client, can_draft) in [(&mut reader, false), (&mut writer, true)] {
        let mut call = |name: &str, args: Value| client.call(name, args);
        let list = call("list_accounts", json!({})).to_string();
        assert!(list.contains(DEMO) && !list.contains("credential") && !list.contains("digest"));
        let search = call("search_mail", json!({"text":"春季发布会"}));
        let data: Value =
            serde_json::from_str(search["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let id = &data["items"][0]["id"];
        assert!(
            call("read_mail", json!({"id":id}))
                .to_string()
                .contains("周四")
        );
        assert!(
            call("list_attachments", json!({"kind":"image"}))
                .to_string()
                .contains("逐科标志")
        );
        assert!(
            call("read_attachment", json!({"id":id,"pos":0}))
                .to_string()
                .contains("SXRl")
        );
        let result = call(
            "propose_draft",
            json!({"account":DEMO,"to":"example@example.org","subject":"测试","body":"仅审批"}),
        );
        assert_eq!(
            result.to_string().contains("pending"),
            can_draft,
            "{result}"
        );
    }

    let id = db.authenticated(&read).unwrap().id;
    db.ask(&id, "列出待确认事项").unwrap();
    let q = db.settings().unwrap().conversations.remove(0);
    assert!(
        reader
            .call("list_questions", json!({}))
            .to_string()
            .contains("列出待确认事项")
    );
    assert!(
        !writer
            .call("list_questions", json!({}))
            .to_string()
            .contains("列出待确认事项")
    );
    let args = json!({"id":q.id,"answer":"核对清单"});
    assert!(writer.call("answer_question", args.clone())["error"].is_object());
    assert!(
        reader
            .call("answer_question", args.clone())
            .to_string()
            .contains("answered")
    );
    assert!(reader.call("answer_question", args)["error"].is_object());
    db.revoke(&id).unwrap();
    let revoked = reader.call("list_accounts", json!({}));
    assert!(revoked["error"].is_object() && !revoked.to_string().contains(DEMO));
    assert!(
        writer
            .call("list_accounts", json!({}))
            .to_string()
            .contains(DEMO)
    );
    let id = db.authenticated(&propose).unwrap().id;
    db.revoke(&id).unwrap();
    assert!(writer.call("list_accounts", json!({}))["error"].is_object());
    reader.finish();
    writer.finish();
}
