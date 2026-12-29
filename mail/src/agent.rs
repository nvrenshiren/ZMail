use crate::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
pub enum AgentCommand {
    Accounts,
    Search(Query),
    Read(String),
    Files(Query),
    File(String, u32),
    Propose(Draft),
    Questions,
    Answer(String, String, Vec<String>),
}
fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}
impl Store {
    /// Check HTTP credentials without creating, migrating or writing the mail database.
    pub fn check_agent(path: &Path, token: &str) -> Result<()> {
        let db = Self(Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?);
        db.authenticated(token)?;
        Ok(())
    }

    pub fn grant(&self, name: &str, draft: bool) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.len() > 120 {
            return Err(Error::Invalid("请填写连接名称"));
        }
        let token = format!("zm_{}{}", unique(), unique());
        if self.0.execute(
            "INSERT OR IGNORE INTO agents(id,name,digest,draft) VALUES(?,?,?,?)",
            params![unique(), name, digest(&token), draft],
        )? != 1
        {
            return Err(Error::Invalid("连接名称已存在，请更换名称"));
        }
        Ok(token)
    }
    pub fn revoke(&mut self, id: &str) -> Result<()> {
        let tx = self.0.transaction()?;
        if tx.execute("DELETE FROM agents WHERE id=?", [id])? != 1 {
            return Err(Error::Conflict);
        }
        tx.execute("UPDATE messages SET folder='rejected',prior='连接已撤销' WHERE grantId=? AND folder='pending'",[id])?;
        tx.commit()?;
        Ok(())
    }
    pub fn authenticated(&self, token: &str) -> Result<Agent> {
        self.0
            .query_row(
                "SELECT id,name,draft FROM agents WHERE digest=?",
                [digest(token)],
                |r| {
                    Ok(Agent {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        draft: r.get(2)?,
                    })
                },
            )
            .optional()?
            .ok_or(Error::Denied)
    }
    pub fn agent(&mut self, token: &str, cmd: AgentCommand) -> Result<Value> {
        let agent = self.authenticated(token)?;
        let mut scope = String::new();
        let mut target = String::new();
        let (action, value) = match cmd {
            AgentCommand::Accounts => {
                let items = self
                    .accounts()?
                    .into_iter()
                    .map(|a| {
                        json!({
                            "email": a.email,
                            "name": a.name,
                            "provider": a.provider,
                            "synced": a.synced,
                            "folders": a.sync.folders
                        })
                    })
                    .collect();
                ("列出邮箱", Value::Array(items))
            }
            AgentCommand::Search(q) => {
                scope = q.account.clone();
                ("搜索邮件", serde_json::to_value(self.list(q)?)?)
            }
            AgentCommand::Files(q) => {
                scope = q.account.clone();
                ("检索附件", serde_json::to_value(self.files(q)?)?)
            }
            AgentCommand::Read(id) => {
                let mut m = self.message(&id)?;
                m.meta.html.clear();
                scope = m.account.clone();
                target = id;
                ("阅读邮件", serde_json::to_value(m)?)
            }
            AgentCommand::File(id, pos) => {
                scope = self.message(&id)?.account;
                target = id.clone();
                ("读取附件", serde_json::to_value(self.file(&id, pos)?)?)
            }
            AgentCommand::Questions => (
                "获取对话请求",
                serde_json::to_value(self.questions(Some(&agent.id))?)?,
            ),
            AgentCommand::Answer(id, answer, sources) => {
                if answer.trim().is_empty() || answer.len() > 65536 || sources.len() > 20 {
                    return Err(Error::Invalid("答复或关联邮件数量无效"));
                }
                let tx = self
                    .0
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                for source in &sources {
                    if !tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM messages WHERE id=? AND hidden=0)",
                        [source],
                        |r| r.get::<_, bool>(0),
                    )? {
                        return Err(Error::Conflict);
                    }
                }
                if tx.execute("UPDATE conversations SET answer=?, sources=? WHERE id=? AND agent=? AND answer IS NULL",
                    params![answer,serde_json::to_string(&sources)?,id,agent.id])?!=1{return Err(Error::Denied)}
                tx.execute("INSERT INTO audit(time,account,actor,action,target) SELECT unixepoch(),email,?,'答复邮件助手','' FROM accounts",[&agent.name])?;
                tx.commit()?;
                return Ok(json!({"status":"answered"}));
            }
            AgentCommand::Propose(d) => {
                if !agent.draft
                    || !d.id.is_empty()
                    || !d.files.is_empty()
                    || d.when != 0
                    || !d.bcc.is_empty()
                    || !d.cc.is_empty()
                {
                    return Err(Error::Denied);
                }
                let (account, _) = self.account(&d.account)?;
                let m = send::prepare(d, &account, "pending", agent.name.clone())?;
                let tx = self
                    .0
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM agents WHERE id=? AND draft=1)",
                    [&agent.id],
                    |r| r.get::<_, bool>(0),
                )? {
                    return Err(Error::Denied);
                }
                store::insert(&tx, &m, None, Some(&agent.id))?;
                store::log(&tx, &m.account, &agent.name, "提交拟稿", &m.id)?;
                tx.commit()?;
                return Ok(json!({"id":m.id,"status":"pending"}));
            }
        };
        let accounts = self.accounts()?;
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM agents WHERE id=?)",
            [agent.id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Denied);
        }
        for a in accounts
            .iter()
            .filter(|a| scope.is_empty() || a.email == scope)
        {
            store::log(&tx, &a.email, &agent.name, action, &target)?
        }
        tx.commit()?;
        Ok(value)
    }
}

impl Store {
    pub fn ask(&self, id: &str, question: &str) -> Result<String> {
        let request = unique();
        let q = question.trim();
        if q.is_empty() || q.len() > 8192 {
            return Err(Error::Invalid("请填写有效的问题"));
        }
        if self.0.execute("INSERT INTO conversations(id,agent,question,time) SELECT ?,id,?,unixepoch() FROM agents WHERE id=?",
            params![request,q,id])?!=1{return Err(Error::Denied)}
        Ok(request)
    }
    pub fn cancel_question(&self, id: &str) -> Result<()> {
        if self.0.execute(
            "DELETE FROM conversations WHERE id=? AND answer IS NULL",
            [id],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    pub(crate) fn questions(&self, id: Option<&str>) -> Result<Vec<Conversation>> {
        let mut stmt=self.0.prepare("SELECT id,agent,question,answer,sources,time FROM conversations WHERE ?1 IS NULL OR (agent=?1 AND answer IS NULL) ORDER BY time DESC,rowid DESC LIMIT 60")?;
        let mut rows = stmt.query([id])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(Conversation {
                id: r.get(0)?,
                agent: r.get(1)?,
                question: r.get(2)?,
                answer: r.get(3)?,
                sources: serde_json::from_str(&r.get::<_, String>(4)?)?,
                time: r.get(5)?,
            });
        }
        Ok(out)
    }
}
