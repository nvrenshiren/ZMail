use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub(crate) fn unique() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub const DEMO: &str = "demo@zmail.example";

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Policy {
    pub mode: String,
    pub server_sent: bool,
    pub mapping: std::collections::BTreeMap<String, String>,
    pub period: u16,
    pub days: u16,
    pub files: String,
    pub folders: Vec<String>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            mode: "default".into(),
            server_sent: false,
            mapping: Default::default(),
            period: 5,
            days: 90,
            files: "demand".into(),
            folders: ["inbox", "sent", "drafts", "archive", "trash"]
                .map(String::from)
                .to_vec(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    pub email: String,
    pub name: String,
    pub provider: String,
    pub imap: String,
    pub imap_port: u16,
    pub smtp: String,
    pub smtp_port: u16,
    pub start_tls: bool,
    pub imap_start_tls: bool,
    pub signature: String,
    pub sync: Policy,
    pub oauth: bool,
    pub synced: i64,
    pub next_at: i64,
    pub error: String,
    pub retries: u32,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct File {
    pub name: String,
    pub size: usize,
    pub data: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Mail {
    pub id: String,
    pub meta: Metadata,
    pub pending_sync: bool,
    pub remote: bool,
    pub account: String,
    pub folder: String,
    pub sender: String,
    pub address: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub time: i64,
    pub unread: bool,
    pub starred: bool,
    pub todo: bool,
    pub label: String,
    pub agent: String,
    pub files: Vec<File>,
    pub count: u32,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    pub meta: Metadata,
    pub account: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<File>,
    pub when: i64,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Query {
    pub account: String,
    pub folder: String,
    pub text: String,
    pub filter: String,
    pub offset: u32,
    pub sender: String,
    pub recipient: String,
    pub after: i64,
    pub before: i64,
    pub label: String,
    pub unread: bool,
    pub starred: bool,
    pub files: bool,
    pub kind: String,
    pub format: String,
    pub thread: String,
}
#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u32,
    pub counts: std::collections::HashMap<String, u32>,
}
#[derive(Serialize)]
pub struct Attachment {
    pub id: String,
    pub pos: u32,
    pub name: String,
    pub size: i64,
    pub sender: String,
    pub address: String,
    pub account: String,
    pub time: i64,
    pub kind: String,
    pub format: String,
}
#[derive(Serialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub draft: bool,
}
#[derive(Serialize)]
pub struct Event {
    pub time: i64,
    pub account: String,
    pub actor: String,
    pub action: String,
    pub target: String,
}
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Rule {
    pub name: String,
    pub account: String,
    pub condition: String,
    pub stop: bool,
    pub field: String,
    pub keyword: String,
    pub action: String,
    pub label: String,
    pub enabled: bool,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub enabled: bool,
    pub period: u16,
    pub startup: bool,
    pub tray: bool,
    pub reconnect: bool,
    pub retry: u32,
    pub rules: Vec<Rule>,
    pub labels: Vec<String>,
    pub options: serde_json::Value,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            enabled: true,
            period: 5,
            startup: true,
            tray: true,
            reconnect: true,
            retry: 3,
            rules: vec![],
            labels: ["项目协作", "客户往来", "财务票据", "订阅资讯"]
                .map(String::from)
                .to_vec(),
            options: serde_json::json!({}),
        }
    }
}
#[derive(Serialize)]
pub struct Settings {
    pub accounts: Vec<Account>,
    pub agents: Vec<Agent>,
    pub audit: Vec<Event>,
    pub executable: String,
    pub home: Option<String>,
    pub changes: Vec<PendingChange>,
    pub conversations: Vec<Conversation>,
    pub prefs: Prefs,
    pub storage: [i64; 3],
    pub oauth: Vec<String>,
}
#[derive(Serialize, Default)]
pub struct SyncResult {
    #[serde(skip)]
    pub(crate) disappeared: std::collections::HashSet<String>,
    pub added: u32,
    pub skipped: u32,
    pub more: bool,
    pub updated: u32,
    pub removed: u32,
    pub pushed: u32,
    pub errors: u32,
    pub new_inbox: u32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Metadata {
    pub message_id: String,
    pub references: Vec<String>,
    pub reply_to: String,
    pub html: String,
}
impl Metadata {
    pub fn root(&self) -> &str {
        self.references.first().unwrap_or(&self.message_id)
    }
}
#[derive(Serialize)]
pub struct PendingChange {
    pub account: String,
    pub id: String,
    pub subject: String,
    pub issue: String,
}

#[derive(Serialize)]
pub struct Conversation {
    pub id: String,
    pub agent: String,
    pub question: String,
    pub answer: Option<String>,
    pub sources: Vec<String>,
    pub time: i64,
}
