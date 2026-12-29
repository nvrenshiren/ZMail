//! Exercise the real HTTP listener with two grants in an isolated, temporary mailbox.
use reqwest::{Client, RequestBuilder, StatusCode, header, redirect};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};
use zmail_core::{DEMO, Store};

const TIMEOUT: Duration = Duration::from_secs(15);
const VERSION: &str = "2025-06-18";

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Endpoint {
    _server: Server,
    url: String,
    client: Client,
}

impl Endpoint {
    fn start(exe: &Path, home: &Path) -> Self {
        let mut server = Server(
            Command::new(exe)
                .args(["--http", "0"])
                .env("ZMAIL_HOME", home)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let stdout = server.0.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(BufReader::new(stdout).lines().next());
        });
        let url = rx
            .recv_timeout(TIMEOUT)
            .expect("HTTP listener startup timed out")
            .expect("MCP server exited before reporting its URL")
            .unwrap();
        let port = url
            .strip_prefix("http://127.0.0.1:")
            .and_then(|s| s.strip_suffix("/mcp"))
            .and_then(|s| s.parse::<u16>().ok())
            .expect("expected a loopback MCP endpoint");
        assert_ne!(port, 0);
        Self {
            _server: server,
            url,
            client: Client::builder()
                .no_proxy()
                .redirect(redirect::Policy::none())
                .timeout(TIMEOUT)
                .build()
                .unwrap(),
        }
    }

    fn post(&self, method: &str, params: Value) -> RequestBuilder {
        let mut body = json!({"jsonrpc":"2.0", "method":method, "params":params});
        if !method.starts_with("notifications/") {
            body["id"] = 1.into();
        }
        self.client
            .post(&self.url)
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("MCP-Protocol-Version", VERSION)
            .json(&body)
    }

    async fn rpc(&self, token: &str, method: &str, params: Value) -> Value {
        let response = self
            .post(method, params)
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(!response.headers().contains_key("Mcp-Session-Id"));
        let msg = response.json::<Value>().await.unwrap();
        assert_eq!(msg["id"], 1);
        msg
    }

    async fn initialize(&self, token: &str) {
        let init = self
            .rpc(
                token,
                "initialize",
                json!({
                    "protocolVersion": VERSION,
                    "capabilities": {},
                    "clientInfo": {"name":"test", "version":"1"}
                }),
            )
            .await;
        assert!(init["result"]["capabilities"]["tools"].is_object());
        let notification = self
            .post("notifications/initialized", json!({}))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(notification.status(), StatusCode::ACCEPTED);
        let tools = self.rpc(token, "tools/list", json!({})).await;
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 8);
    }

    async fn call(&self, token: &str, name: &str, args: Value) -> Value {
        let result = self
            .rpc(
                token,
                "tools/call",
                json!({"name": name, "arguments": args}),
            )
            .await;
        serde_json::from_str(result["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    async fn denied(&self, token: &str, name: &str, args: &Value) {
        let result = self
            .rpc(
                token,
                "tools/call",
                json!({"name": name, "arguments": args}),
            )
            .await;
        assert!(result["error"].is_object());
    }

    async fn revoked(&self, token: &str) {
        let response = self
            .post(
                "tools/call",
                json!({"name":"list_accounts", "arguments":{}}),
            )
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(!response.text().await.unwrap().contains(DEMO));
    }
}

#[tokio::test]
async fn http_grants_and_revocation() {
    exercise_http(Path::new(env!("CARGO_BIN_EXE_zmail-mcp"))).await;
}

#[cfg(windows)]
#[tokio::test]
#[ignore = "requires the versioned local preview from scripts/local-preview.ps1"]
async fn versioned_windows_preview() {
    let target = Path::new(env!("CARGO_BIN_EXE_zmail-mcp"))
        .ancestors()
        .find(|dir| dir.ends_with("debug") || dir.ends_with("release"))
        .and_then(Path::parent)
        .expect("missing Cargo profile directory");
    let exe = target
        .join("release")
        .join(format!("zmail-mcp-v{}.exe", env!("CARGO_PKG_VERSION")));
    exercise_http(&exe).await;
}

async fn exercise_http(exe: &Path) {
    let home = tempfile::tempdir().unwrap();
    let mut db = Store::open(&home.path().join("mail.sqlite3")).unwrap();
    let read = db.grant("只读测试", false).unwrap();
    let writer = db.grant("拟稿测试", true).unwrap();
    let endpoint = Endpoint::start(exe, home.path());
    let list = || endpoint.post("tools/list", json!({}));
    for request in [list(), list().bearer_auth("invalid")] {
        let response = request.send().await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    for (name, value) in [
        (header::HOST, "example.org"),
        (header::ORIGIN, "https://example.org"),
    ] {
        let response = list()
            .bearer_auth(&read)
            .header(name, value)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    for token in [&read, &writer] {
        endpoint.initialize(token).await;
        assert_eq!(
            endpoint.call(token, "list_accounts", json!({})).await,
            json!([])
        );
    }
    db.demo().unwrap();
    for token in [&read, &writer] {
        let accounts = endpoint.call(token, "list_accounts", json!({})).await;
        assert_eq!(accounts[0]["email"], DEMO);
        let text = accounts.to_string();
        assert!(!text.contains("credential") && !text.contains("digest"));
        let messages = endpoint
            .call(token, "search_mail", json!({"text":"春季发布会"}))
            .await;
        let id = &messages["items"][0]["id"];
        let mail = endpoint.call(token, "read_mail", json!({"id":id})).await;
        assert!(mail["body"].as_str().unwrap().contains("周四"));
        assert!(db.message(id.as_str().unwrap()).unwrap().unread);
        let files = endpoint
            .call(token, "list_attachments", json!({"kind":"image"}))
            .await;
        assert_eq!(files["items"][0]["name"], "逐科标志.png");
        let file = endpoint
            .call(token, "read_attachment", json!({"id":id, "pos":0}))
            .await;
        assert!(file["data"].as_str().unwrap().starts_with("SXRl"));
    }

    let draft =
        json!({"account":DEMO, "to":"example@example.org", "subject":"测试", "body":"仅审批"});
    endpoint.denied(&read, "propose_draft", &draft).await;
    let proposal = endpoint.call(&writer, "propose_draft", draft).await;
    assert_eq!(proposal["status"], "pending");

    let reader_id = db.authenticated(&read).unwrap().id;
    let question = db.ask(&reader_id, "核对清单").unwrap();
    let questions = endpoint.call(&read, "list_questions", json!({})).await;
    assert_eq!(questions[0]["id"], question);
    assert_eq!(
        endpoint.call(&writer, "list_questions", json!({})).await,
        json!([])
    );
    let answer = json!({"id":question, "answer":"收到"});
    endpoint.denied(&writer, "answer_question", &answer).await;
    assert_eq!(
        endpoint
            .call(&read, "answer_question", answer.clone())
            .await["status"],
        "answered"
    );
    endpoint.denied(&read, "answer_question", &answer).await;

    db.revoke(&reader_id).unwrap();
    endpoint.revoked(&read).await;
    let accounts = endpoint.call(&writer, "list_accounts", json!({})).await;
    assert_eq!(accounts[0]["email"], DEMO);
    let writer_id = db.authenticated(&writer).unwrap().id;
    db.revoke(&writer_id).unwrap();
    endpoint.revoked(&writer).await;
    assert_eq!(
        db.message(proposal["id"].as_str().unwrap()).unwrap().folder,
        "rejected"
    );
}
