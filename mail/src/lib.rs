mod agent;
mod folders;
mod model;
mod network;
mod oauth;
mod query;
mod replica;
mod send;
mod store;
mod sync;
pub use agent::AgentCommand;
pub use model::*;
pub use oauth::{authorize, configure_client};
use rusqlite::Connection;
pub use send::SendMode;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("本地邮件库操作失败，请检查磁盘空间或稍后重试")]
    Db(#[from] rusqlite::Error),
    #[error("邮件数据格式无效")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(&'static str),
    #[error("未获授权或授权已撤销")]
    Denied,
    #[error("邮件不存在或状态已变更，请刷新后重试")]
    Conflict,
    #[error("系统凭据库不可用，请检查凭据管理器或重新添加邮箱")]
    Credential,
    #[error("授权失效，请检查账号和授权码或重新授权")]
    Auth,
    #[error("无法连接收件服务器，请检查网络、IMAP 地址和加密方式")]
    Network,
    #[error("服务器未准备好接收邮件副本，已中止写入，请检查文件夹设置")]
    AppendNotReady,
    #[error("发件服务器验证失败，请检查 SMTP 设置和发信权限")]
    Smtp,
    #[error("邮件提交失败或结果未知，请先检查已发送文件夹再决定是否重试")]
    Uncertain,
}
pub type Result<T> = std::result::Result<T, Error>;
pub struct Store(Connection);

impl Store {
    pub fn location() -> Result<PathBuf> {
        if let Some(root) = std::env::var_os("ZMAIL_HOME") {
            let root = PathBuf::from(root);
            if !root.is_absolute() {
                return Err(Error::Invalid("ZMAIL_HOME 必须是绝对路径"));
            }
            return Ok(root.join("mail.sqlite3"));
        }
        Ok(dirs::data_local_dir()
            .ok_or(Error::Invalid("无法定位用户数据目录"))?
            .join("com.whzhuke.zmail")
            .join("mail.sqlite3"))
    }
    pub fn open(path: &Path) -> Result<Self> {
        let parent = path.parent().ok_or(Error::Invalid("邮件库路径无效"))?;
        std::fs::create_dir_all(parent).map_err(|_| Error::Invalid("无法创建本地数据目录"))?;
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON;PRAGMA secure_delete=ON;")?;
        if db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? != 4 {
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let version = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))?;
            if version > 4 {
                return Err(Error::Invalid("本地邮件库版本较新，请更新 ZMail"));
            }
            if version == 0 {
                tx.execute_batch(include_str!("schema.sql"))?
            }
            if version < 2 {
                tx.execute_batch(include_str!("upgrade.sql"))?
            }
            if version < 3 {
                tx.execute_batch(include_str!("replica.sql"))?
            }
            if version < 4 {
                tx.execute_batch(include_str!("search.sql"))?
            }
            tx.commit()?;
        }
        Ok(Self(db))
    }
}
