#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use zmail_core::{Account, Draft, Error, Prefs, Query, SendMode, Store};

#[derive(Default)]
struct Jobs {
    active: Mutex<HashSet<String>>,
    mcp_url: Mutex<Option<String>>,
    reconnect: AtomicBool,
    close_to_tray: AtomicBool,
}

fn start_mcp(app: AppHandle, path: std::path::PathBuf) {
    let Ok(server) = zmail_mcp::HttpServer::bind(zmail_mcp::DEFAULT_PORT) else {
        // Never direct newly issued credentials to another process occupying the port.
        return;
    };
    *app.state::<Jobs>()
        .mcp_url
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(server.url());
    tauri::async_runtime::spawn(async move {
        let _ = server.serve(path).await;
        *app.state::<Jobs>()
            .mcp_url
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
    });
}

fn mcp_url(app: &AppHandle) -> Option<String> {
    app.state::<Jobs>()
        .mcp_url
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}
fn store() -> zmail_core::Result<Store> {
    Store::open(&Store::location()?)
}
fn run_sync(app: &AppHandle, email: String) -> zmail_core::Result<Value> {
    let jobs = app.state::<Jobs>();
    if !jobs
        .active
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(email.clone())
    {
        return Err(Error::Invalid("该邮箱正在同步"));
    }
    let result = store().and_then(|mut db| db.sync(&email));
    jobs.active
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&email);
    let _=app.emit("sync-done",json!({"email":email,"added":result.as_ref().map_or(0,|s|s.new_inbox),"issues":result.as_ref().map_or(0,|s|s.errors),"error":result.as_ref().err().map(ToString::to_string)}));
    Ok(json!(result?))
}
fn start_workers(app: AppHandle) {
    let send = app.clone();
    std::thread::spawn(move || {
        loop {
            if !matches!(store().and_then(|mut db| db.dispatch_due()), Ok(false)) {
                let _ = send.emit("mail-changed", ());
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    });
    std::thread::spawn(move || {
        let mut startup = true;
        loop {
            if let Ok(db) = store()
                && let (Ok(p), Ok(accounts)) = (db.prefs(), db.accounts())
            {
                let jobs = app.state::<Jobs>();
                let online = jobs.reconnect.swap(false, Ordering::Relaxed);
                let visible = app.get_webview_window("main").is_some_and(|w| {
                    w.is_visible().unwrap_or(true) && !w.is_minimized().unwrap_or(false)
                });
                for a in accounts {
                    if (visible || p.tray)
                        && a.due(&p, startup, online)
                        && !jobs
                            .active
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .contains(&a.email)
                    {
                        let handle = app.clone();
                        std::thread::spawn(move || {
                            let _ = run_sync(&handle, a.email);
                        });
                    }
                }
                startup = false;
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}
#[derive(serde::Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Request {
    Settings,
    ClearCache,
    Rebuild,
    Diagnose {
        email: String,
    },
    KeepLocal {
        id: String,
    },
    Ask {
        id: String,
        question: String,
    },
    CancelQuestion {
        id: String,
    },
    ConfigureClient {
        provider: String,
        id: String,
        secret: String,
    },
    Notify {
        body: String,
        sound: bool,
    },
    Demo,
    Bind {
        account: Account,
        password: String,
        renew: bool,
    },
    Update {
        account: Account,
    },
    Remove {
        email: String,
    },
    SavePrefs {
        prefs: Prefs,
    },
    Sync {
        email: String,
    },
    Online,
    List {
        query: Query,
    },
    Read {
        id: String,
    },
    Files {
        query: Query,
    },
    File {
        id: String,
        pos: u32,
    },
    Download {
        id: String,
        pos: u32,
    },
    Change {
        ids: Vec<String>,
        action: String,
        value: String,
    },
    Submit {
        draft: Draft,
        mode: SendMode,
    },
    Grant {
        name: String,
        draft: bool,
    },
    Revoke {
        id: String,
    },
    Help {
        provider: String,
    },
    Exit,
}
fn handle(app: AppHandle, request: Request) -> zmail_core::Result<Value> {
    let mut db = store()?;
    match request {
        Request::Settings => {
            let mut settings = serde_json::to_value(db.settings()?)?;
            settings["mcpUrl"] = json!(mcp_url(&app));
            return Ok(settings);
        }
        Request::Diagnose { email } => return db.diagnose(&email),
        Request::Rebuild => db.rebuild()?,
        Request::KeepLocal { id } => db.keep_local(&id)?,
        Request::Ask { id, question } => return Ok(json!(db.ask(&id, &question)?)),
        Request::CancelQuestion { id } => db.cancel_question(&id)?,
        Request::ConfigureClient {
            provider,
            id,
            secret,
        } => zmail_core::configure_client(&provider, &id, &secret)?,
        Request::Notify { body, sound } => {
            let notification = app
                .notification()
                .builder()
                .title("ZMail")
                .body(body.chars().take(150).collect::<String>());
            let notification = if sound {
                notification
            } else {
                notification.silent()
            };
            notification
                .show()
                .map_err(|_| Error::Invalid("系统通知不可用，请检查通知权限"))?;
        }
        Request::ClearCache => return Ok(json!(db.clear_remote_cache()?)),
        Request::Demo => db.demo()?,
        Request::Bind {
            account,
            password,
            renew,
        } => db.bind(account, password, renew)?,
        Request::Update { account } => db.update(account)?,
        Request::Remove { email } => db.remove(&email)?,
        Request::SavePrefs { prefs } => {
            let close = prefs.options["closeToTray"].as_bool().unwrap_or(true);
            db.save_prefs(prefs)?;
            app.state::<Jobs>()
                .close_to_tray
                .store(close, Ordering::Relaxed)
        }
        Request::Sync { email } => return run_sync(&app, email),
        Request::Online => app.state::<Jobs>().reconnect.store(true, Ordering::Relaxed),
        Request::List { query } => return Ok(json!(db.list(query)?)),
        Request::Read { id } => return Ok(json!(db.message(&id)?)),
        Request::Files { query } => return Ok(json!(db.files(query)?)),
        Request::File { id, pos } => return Ok(json!(db.file(&id, pos)?)),
        Request::Download { id, pos } => {
            let f = db.file(&id, pos)?;
            let name: String = f
                .name
                .chars()
                .map(|c| {
                    if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                        '_'
                    } else {
                        c
                    }
                })
                .take(160)
                .collect();
            let name = name.trim_matches([' ', '.']);
            let Some(file) = app
                .dialog()
                .file()
                .set_file_name(if name.is_empty() { "attachment" } else { name })
                .blocking_save_file()
            else {
                return Ok(json!(false));
            };
            let path = file
                .into_path()
                .map_err(|_| Error::Invalid("请选择本地文件"))?;
            std::fs::write(path, STANDARD.decode(f.data).map_err(|_| Error::Conflict)?)
                .map_err(|_| Error::Invalid("无法保存附件"))?;
            return Ok(json!(true));
        }
        Request::Change { ids, action, value } => db.change(ids, &action, &value)?,
        Request::Submit { draft, mode } => return Ok(json!(db.submit(draft, mode)?)),
        Request::Grant { name, draft } => {
            if mcp_url(&app).is_none() {
                return Err(Error::Invalid(
                    "本机 MCP 服务未就绪，请检查端口占用后重启 ZMail",
                ));
            }
            return Ok(json!(db.grant(&name, draft)?));
        }
        Request::Revoke { id } => db.revoke(&id)?,
        Request::Help { provider } => {
            let vendors: Vec<Value> =
                serde_json::from_str(include_str!("../../src/providers.json"))?;
            let url = vendors
                .iter()
                .find(|v| v["id"] == provider)
                .and_then(|v| v["url"].as_str())
                .filter(|s| s.starts_with("https://"))
                .ok_or(Error::Invalid("未找到该平台的官方教程"))?;
            open::that(url).map_err(|_| Error::Invalid("无法打开浏览器"))?;
        }
        Request::Exit => app.exit(0),
    }
    Ok(Value::Null)
}
#[tauri::command]
async fn request(app: AppHandle, input: Request) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || handle(app, input))
        .await
        .map_err(|_| "后台任务异常".to_string())?
        .map_err(|e| e.to_string())
}
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(Jobs::default())
        .invoke_handler(tauri::generate_handler![request])
        .setup(|app| {
            let db = store()?;
            db.recover_outbox()?;
            db.prepare_startup()?;
            app.state::<Jobs>().close_to_tray.store(
                db.prefs()?.options["closeToTray"].as_bool().unwrap_or(true),
                Ordering::Relaxed,
            );
            let display = MenuItem::with_id(app, "open", "打开 ZMail", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "exit", "退出 ZMail", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&display, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("ZMail")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    if event.id.as_ref() == "exit" {
                        app.exit(0)
                    } else {
                        show(app)
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show(tray.app_handle())
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone())
            }
            tray.build(app)?;
            start_mcp(app.handle().clone(), Store::location()?);
            start_workers(app.handle().clone());
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && w.state::<Jobs>().close_to_tray.load(Ordering::Relaxed)
            {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
