use crate::*;
use imap::extensions::idle::SetReadTimeout;
use lettre::{
    SmtpTransport,
    transport::smtp::authentication::{Credentials, Mechanism},
};
use std::time::Duration;
pub(crate) type Session = imap::Session<imap::Connection>;
struct Bearer(String);
impl imap::Authenticator for Bearer {
    type Response = String;
    fn process(&self, challenge: &[u8]) -> String {
        if challenge.is_empty() {
            self.0.clone()
        } else {
            String::new()
        }
    }
}
pub(crate) fn connect(a: &Account, access: &str) -> Result<Session> {
    let mode = if a.imap_start_tls {
        imap::ConnectionMode::StartTls
    } else {
        imap::ConnectionMode::Tls
    };
    let mut stream = imap::ClientBuilder::new(&a.imap, a.imap_port)
        .mode(mode)
        .connect()
        .and_then(|c| c.into_inner())
        .map_err(|_| Error::Network)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(40)))
        .map_err(|_| Error::Network)?;
    let client = imap::Client::new(stream);
    let result = if a.oauth {
        client.authenticate(
            "XOAUTH2",
            &Bearer(format!(
                "user={}\x01auth=Bearer {}\x01\x01",
                a.email, access
            )),
        )
    } else {
        client.login(&a.email, access)
    };
    let mut session = result.map_err(|(err, _)| match err {
        imap::Error::No(_) => Error::Auth,
        _ => Error::Network,
    })?;
    if matches!(a.provider.as_str(), "net" | "net2")
        || matches!(a.imap.as_str(), "imap.163.com" | "imap.126.com")
    {
        // Some NetEase accounts require client identification before SELECT/EXAMINE.
        let info = format!(
            r#"ID ("name" "ZMail" "version" "{}" "vendor" "whzhuke")"#,
            env!("CARGO_PKG_VERSION")
        );
        if let Err(e) = session.run_command_and_check_ok(info)
            && !matches!(e, imap::Error::Bad(_) | imap::Error::No(_))
        {
            return Err(Error::Network);
        }
    }
    Ok(session)
}
pub(crate) fn smtp(a: &Account, access: &str) -> Result<SmtpTransport> {
    let mut builder = if a.start_tls {
        SmtpTransport::starttls_relay(&a.smtp)
    } else {
        SmtpTransport::relay(&a.smtp)
    }
    .map_err(|_| Error::Smtp)?;
    if a.oauth {
        builder = builder.authentication(vec![Mechanism::Xoauth2])
    }
    Ok(builder
        .port(a.smtp_port)
        .credentials(Credentials::new(a.email.clone(), access.into()))
        .timeout(Some(Duration::from_secs(35)))
        .build())
}
pub(crate) fn verify(a: &Account, access: &str) -> Result<()> {
    let mut s = connect(a, access)?;
    s.examine("INBOX")
        .map_err(|_| Error::Invalid("无法读取收件箱，请确认 IMAP 已开启"))?;
    let _ = s.logout();
    if !smtp(a, access)?
        .test_connection()
        .map_err(|_| Error::Smtp)?
    {
        return Err(Error::Smtp);
    }
    Ok(())
}

impl Store {
    /// Check both authenticated services without submitting a message or selecting any folder for writing.
    pub fn diagnose(&self, email: &str) -> Result<serde_json::Value> {
        let (a, key) = self.account(email)?;
        if a.email == DEMO {
            return Err(Error::Invalid("示例邮箱只在本地运行"));
        }
        let access = oauth::access(&a, &key)?;
        let mut info = serde_json::json!({"imap":"未检查","smtp":"未检查","folders":{},"names":{}});
        let incoming = (|| -> Result<()> {
            let mut s = connect(&a, &access)?;
            let meta = s
                .examine("INBOX")
                .map_err(|_| Error::Invalid("已登录，无法读取收件箱"))?;
            let caps = s.capabilities().map_err(|_| Error::Network)?;
            let (map, names) = folders::catalog(&mut s, &a, true)?;
            info["folders"] = serde_json::to_value(map)?;
            info["names"] = serde_json::to_value(names)?;
            info["imap"] = serde_json::json!(format!(
                "已认证 · 收件箱 {} 封 · {}",
                meta.exists,
                if caps.has_str("MOVE") || caps.has_str("IMAP4rev2") {
                    "支持 MOVE"
                } else if caps.has_str("UIDPLUS") {
                    "支持 UIDPLUS"
                } else {
                    "移动能力受限"
                }
            ));
            let _ = s.logout();
            Ok(())
        })();
        if let Err(e) = incoming {
            info["imap"] = serde_json::json!(e.to_string());
        }
        info["smtp"] = serde_json::json!(match smtp(&a, &access)?.test_connection() {
            Ok(true) => "已认证 · 连接正常",
            _ => "未通过验证，请检查 SMTP 服务与授权",
        });
        Ok(info)
    }
}
