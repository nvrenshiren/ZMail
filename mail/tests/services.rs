//! Opt-in transport check. Requires direct access to public mail endpoints.
//! Sends no AUTH, MAIL, RCPT or DATA commands and opens no local mail database.
use lettre::SmtpTransport;
use serde::Deserialize;
use std::{collections::HashSet, thread, time::Duration};

#[derive(Deserialize)]
struct Provider {
    id: String,
    imap: String,
    smtp: String,
    port: u16,
}

#[test]
#[ignore = "explicit network test of the eight supported mail services, no account required"]
fn preset_tls() {
    let mut providers: Vec<Provider> =
        serde_json::from_str(include_str!("../../src/providers.json")).unwrap();
    // Account variants from the provider selector. Microsoft 365 shares the
    // Outlook.com IMAP endpoint. Check the shared hostname only once.
    providers.extend([
        Provider {
            id: "ali-personal".into(),
            imap: "imap.aliyun.com".into(),
            smtp: "smtp.aliyun.com".into(),
            port: 465,
        },
        Provider {
            id: "microsoft365".into(),
            imap: "outlook.office365.com".into(),
            smtp: "smtp.office365.com".into(),
            port: 587,
        },
    ]);
    let mut incoming = HashSet::new();
    let mut workers = Vec::new();
    for provider in providers.into_iter().filter(|p| p.id != "other") {
        if incoming.insert(provider.imap.clone()) {
            let name = provider.id.clone();
            workers.push(thread::spawn(move || {
                let ok = imap::ClientBuilder::new(&provider.imap, 993)
                    .mode(imap::ConnectionMode::Tls)
                    .connect()
                    .and_then(|mut c| c.capabilities())
                    .is_ok();
                (name, "IMAP", ok)
            }));
        }
        workers.push(thread::spawn(move || {
            let build = if provider.port == 587 {
                SmtpTransport::starttls_relay(&provider.smtp)
            } else {
                SmtpTransport::relay(&provider.smtp)
            };
            let ok = build
                .and_then(|builder| {
                    builder
                        .port(provider.port)
                        .timeout(Some(Duration::from_secs(12)))
                        .build()
                        .test_connection()
                })
                .unwrap_or(false);
            (provider.id, "SMTP", ok)
        }));
    }
    assert_eq!(workers.len(), 19);
    let mut passed = 0;
    for task in workers {
        let (name, protocol, ok) = task.join().unwrap();
        println!(
            "{name} {protocol} TLS {}",
            if ok { "OK" } else { "unavailable" }
        );
        passed += usize::from(ok);
    }
    assert_eq!(passed, 19, "TLS connectivity needs a direct network path");
}
