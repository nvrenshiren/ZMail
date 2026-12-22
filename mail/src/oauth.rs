use crate::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
use url::Url;

struct Provider {
    id: String,
    scope: &'static str,
    auth: &'static str,
    token: &'static str,
    google: bool,
    secret: String,
}
fn local(provider: &str) -> Option<(String, String)> {
    let key = if provider == "gmail" {
        "ZMAIL_GOOGLE_CLIENT_ID"
    } else {
        "ZMAIL_MICROSOFT_CLIENT_ID"
    };
    if let Ok(id) = std::env::var(key)
        && !id.trim().is_empty()
    {
        return Some((
            id,
            if provider == "gmail" {
                std::env::var("ZMAIL_GOOGLE_CLIENT_SECRET").unwrap_or_default()
            } else {
                String::new()
            },
        ));
    }
    let key = store::credential(&format!("oauth-app-{provider}"))
        .ok()?
        .get_password()
        .ok()?;
    serde_json::from_str(&key).ok()
}
pub fn configure_client(provider: &str, id: &str, secret: &str) -> Result<()> {
    if !matches!(provider, "gmail" | "outlook")
        || id.trim().is_empty()
        || id.len() > 512
        || secret.len() > 512
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        || provider == "outlook" && !secret.is_empty()
    {
        return Err(Error::Invalid("请检查桌面客户端 ID 和配置"));
    }
    store::credential(&format!("oauth-app-{provider}"))?
        .set_password(&serde_json::to_string(&(id, secret))?)
        .map_err(|_| Error::Credential)
}
pub fn configured() -> Vec<String> {
    ["gmail", "outlook"]
        .into_iter()
        .filter(|p| local(p).is_some())
        .map(String::from)
        .collect()
}
fn provider(a: &Account) -> Result<Provider> {
    let google = match (a.provider.as_str(), a.imap.as_str(), a.smtp.as_str()) {
        ("gmail", "imap.gmail.com", "smtp.gmail.com") => true,
        ("outlook", "outlook.office365.com", "smtp-mail.outlook.com" | "smtp.office365.com") => {
            false
        }
        _ => return Err(Error::Invalid("不允许向自定义服务器发送 OAuth 凭据")),
    };
    let (id, secret) = local(&a.provider).ok_or(Error::Invalid("请先配置桌面 OAuth 客户端 ID"))?;
    Ok(if google {
        Provider {
            id,
            google,
            secret,
            scope: "https://mail.google.com/",
            auth: "https://accounts.google.com/o/oauth2/v2/auth",
            token: "https://oauth2.googleapis.com/token",
        }
    } else {
        Provider {
            id,
            google,
            secret,
            scope: "offline_access https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send",
            auth: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            token: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
        }
    })
}
#[derive(serde::Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
}
impl Provider {
    fn exchange(&self, mut args: Vec<(&str, String)>) -> Result<Tokens> {
        args.push(("client_id", self.id.clone()));
        if self.google && !self.secret.is_empty() {
            args.push(("client_secret", self.secret.clone()))
        }
        let res = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(25))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| Error::Network)?
            .post(self.token)
            .form(&args)
            .send()
            .map_err(|_| Error::Network)?;
        if res.status().is_server_error() {
            return Err(Error::Network);
        }
        if !res.status().is_success() {
            return Err(Error::Auth);
        }
        res.json().map_err(|_| Error::Auth)
    }
}
pub(crate) fn access(a: &Account, key: &str) -> Result<String> {
    let entry = store::credential(key)?;
    let refresh = entry.get_password().map_err(|_| Error::Credential)?;
    if !a.oauth {
        return Ok(refresh);
    }
    let tokens = provider(a)?.exchange(vec![
        ("grant_type", "refresh_token".into()),
        ("refresh_token", refresh),
    ])?;
    if let Some(next) = tokens.refresh_token {
        entry.set_password(&next).map_err(|_| Error::Credential)?
    }
    Ok(tokens.access_token)
}
pub fn authorize(a: &Account) -> Result<(String, String)> {
    let p = provider(a)?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| Error::Network)?;
    listener.set_nonblocking(true).map_err(|_| Error::Network)?;
    let redirect = format!(
        "http://{}/",
        listener.local_addr().map_err(|_| Error::Network)?
    );
    let verifier = format!("{}{}", unique(), unique());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = unique();
    let mut url = Url::parse(p.auth).map_err(|_| Error::Auth)?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", p.id.as_str()),
        ("scope", p.scope),
        ("redirect_uri", &redirect),
        ("response_type", "code"),
        ("login_hint", &a.email),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]);
    if p.google {
        url.query_pairs_mut()
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
    }
    open::that(url.as_str()).map_err(|_| Error::Invalid("无法打开默认浏览器"))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(180) {
        let (mut stream, _) = match listener.accept() {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            Err(_) => return Err(Error::Network),
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .map_err(|_| Error::Network)?;
        let mut buf = [0; 16384];
        let mut n = 0;
        while n < buf.len() && !buf[..n].contains(&b'\n') {
            match stream.read(&mut buf[n..]) {
                Ok(0) | Err(_) => break,
                Ok(k) => n += k,
            }
        }
        let request = String::from_utf8_lossy(&buf[..n]);
        let Some(path) = request
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.strip_prefix("/?"))
        else {
            continue;
        };
        let args = url::form_urlencoded::parse(path.as_bytes())
            .collect::<std::collections::HashMap<_, _>>();
        if args.get("state").map(|v| v.as_ref()) != Some(&state) {
            continue;
        }
        let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nReturn to ZMail to view the result.");
        drop(stream);
        let code = args.get("code").ok_or(Error::Auth)?;
        let t = p.exchange(vec![
            ("code", code.to_string()),
            ("code_verifier", verifier),
            ("redirect_uri", redirect),
            ("grant_type", "authorization_code".into()),
        ])?;
        return Ok((t.refresh_token.ok_or(Error::Auth)?, t.access_token));
    }
    Err(Error::Invalid("授权超时，请重试"))
}
