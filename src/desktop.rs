#![windows_subsystem = "windows"]
mod windows;
use anyhow::{Context, Result, bail, ensure};
use codex_timeline::*;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowExtWindows},
    window::{Icon, WindowBuilder},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};
use windows::Instance;
use wry::WebViewExtWindows;
use wry::{NewWindowResponse, WebContext, WebViewBuilder, http::Response};

fn request(db: &mut Db, req: &Value) -> Result<Value> {
    let id = req["id"].as_i64().unwrap_or(0);
    let thread = req["thread"].as_str().unwrap_or("").trim();
    let thread = thread.strip_prefix("codex://threads/").unwrap_or(thread);
    match req["action"].as_str().context("缺少操作")? {
        "load" => {
            let version = db.version()?;
            if req["known"].as_i64() == Some(version) {
                return Ok(Value::Null);
            }
            let mut data = db.snapshot(None)?;
            data["generation"] = json!(version);
            return Ok(data);
        }
        "backup" => return Ok(json!(db.backup(false)?)),
        "export" => return Ok(json!(db.export()?)),
        "dataDir" => open_dir(&db.dir)?,
        "dir" => open_dir(Path::new(&db.root(id)?))?,
        "changelog" => open_changelog(&db.root(id)?)?,
        "open" => {
            db.has_thread(id, thread)?;
            open_chat(thread)?;
        }
        "prompt" => return Ok(json!(handoff(&db.root(id)?, id))),
        "new" => start_chat(
            &db.root(id)?,
            id,
            req["workspace"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(Path::new),
        )?,
        "update" => {
            let e: Update = serde_json::from_value(req["event"].clone())?;
            ensure!(e.rev.is_some(), "请刷新任务后再编辑");
            db.update(id, None, e)?;
        }
        "projectColor" => db.set_project_color(
            req["project_id"].as_i64().context("缺少项目编号")?,
            req["previous"].as_str().context("缺少原颜色")?,
            req["color"].as_str().context("请选择项目颜色")?,
        )?,
        "register" => {
            ensure!(req["consent"] == true, "请明确勾选是否登记");
            let label = req["thread_title"]
                .as_str()
                .filter(|s| !s.trim().is_empty());
            if id > 0 {
                db.link(id, thread, true, label)?;
                return Ok(json!(id));
            }
            let get = |key: &str| req[key].as_str().unwrap_or("").trim();
            let a = Registration {
                project: get("project"),
                color: req["color"].as_str(),
                title: get("title"),
                category: get("category"),
                thread_title: label,
                root: Path::new(get("root")),
            };
            ensure!(a.root.is_absolute(), "请填写项目完整路径");
            return Ok(json!(db.register(a, thread, true)?));
        }
        "stop" => db.revoke(id, thread)?,
        _ => bail!("不支持的操作"),
    }
    Ok(Value::Null)
}

struct Desktop {
    base: PathBuf,
    db: Db,
    settings: Settings,
    instance: Instance,
    window: tao::window::Window,
    view: wry::WebView,
    clear: Option<ClearChallenge>,
    destination: Option<PathBuf>,
}

impl Desktop {
    fn info(&self) -> Value {
        let startup = windows::startup()
            .inspect_err(|e| diagnostics::error("read startup", e))
            .ok();
        json!({"home":self.db.dir,"logs":self.settings.log_dir(&self.base),"tray":self.settings.tray,
               "startup":startup,"zoom":self.settings.zoom,"version":env!("CARGO_PKG_VERSION")})
    }
    fn action(&mut self, req: &Value) -> Result<Value> {
        let mut next = self.settings.clone();
        let enabled = || req["enabled"].as_bool().context("需要布尔值");
        match req["action"].as_str().unwrap_or_default() {
            "info" => return Ok(self.info()),
            "startup" => {
                windows::change_startup(enabled()?)?;
                diagnostics::record(
                    "INFO",
                    if enabled()? {
                        "autostart enabled"
                    } else {
                        "autostart disabled"
                    },
                );
                return Ok(self.info());
            }
            "tray" => {
                next.tray = enabled()?;
                self.instance.set_tray(next.tray)?;
            }
            "zoom" => {
                next.zoom = req["percent"]
                    .as_u64()
                    .filter(|n| (70..=160).contains(n))
                    .context("缩放范围为 70% 至 160%")? as u16;
                self.view.zoom(next.zoom as f64 / 100.0)?;
            }
            "logDir" => {
                open_dir(&next.log_dir(&self.base))?;
                return Ok(Value::Null);
            }
            "pick" => {
                let (title, start) = match req["kind"].as_str() {
                    Some("logs") => ("选择日志目录", next.log_dir(&self.base)),
                    Some("data") => ("选择数据库目录", self.db.dir.clone()),
                    Some("project") => ("选择项目根目录", self.base.clone()),
                    _ => bail!("目录类型无效"),
                };
                let choice = rfd::FileDialog::new()
                    .set_parent(&self.window)
                    .set_title(title)
                    .set_directory(start)
                    .pick_folder();
                let Some(path) = choice else {
                    return Ok(Value::Null);
                };
                match req["kind"].as_str() {
                    Some("logs") => next.set_logs(&path)?,
                    Some("data") => {
                        self.destination = Some(path.clone());
                        return Ok(json!(path));
                    }
                    _ => return Ok(json!(path)),
                }
            }
            "migrate" => {
                let dest = self.destination.take().context("请重新选择目标目录")?;
                ensure!(req["path"] == json!(dest), "所选目录已更改");
                self.clear = None;
                let backup = self.settings.migrate(&self.base, &mut self.db, &dest)?;
                diagnostics::record("INFO", "database migrated and verified");
                return Ok(json!({"info":self.info(),"backup":backup}));
            }
            "beginClear" => {
                let check = self.db.begin_clear()?;
                let code = json!(check.code);
                self.clear = Some(check);
                return Ok(code);
            }
            "cancelClear" => {
                self.clear = None;
                return Ok(Value::Null);
            }
            "clearData" => {
                let check = self.clear.take().context("请先确认清空操作")?;
                let backup = self.db.clear_verified(
                    &self.base,
                    check,
                    req["code"].as_str().unwrap_or_default(),
                )?;
                diagnostics::record("INFO", "database backed up and cleared");
                return Ok(json!(backup));
            }
            "uiError" => {
                let file = req["file"]
                    .as_str()
                    .filter(|s| {
                        matches!(
                            *s,
                            "app.js" | "colors.js" | "map.js" | "settings.js" | "errors.js"
                        )
                    })
                    .unwrap_or("ui");
                let category = req["kind"]
                    .as_str()
                    .filter(|s| {
                        matches!(
                            *s,
                            "SyntaxError"
                                | "TypeError"
                                | "ReferenceError"
                                | "RangeError"
                                | "unhandledrejection"
                        )
                    })
                    .unwrap_or("Error");
                diagnostics::record(
                    "ERROR",
                    &format!(
                        "webview {category} {file}:{}:{}",
                        req["line"].as_u64().unwrap_or(0),
                        req["column"].as_u64().unwrap_or(0)
                    ),
                );
                return Ok(Value::Null);
            }
            _ => return request(&mut self.db, req),
        }
        if let Err(e) = next.save(&self.base) {
            let _ = self.instance.set_tray(self.settings.tray);
            let _ = self.view.zoom(self.settings.zoom as f64 / 100.);
            return Err(e);
        }
        self.settings = next;
        Ok(self.info())
    }
    fn receive(&mut self, raw: &str, warning: &mut Option<String>) {
        let Ok(req) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let Some(seq) = req["seq"].as_u64() else {
            return;
        };
        if req["action"] == "uiError" && seq == 0 {
            let _ = self.action(&req);
            return;
        }
        let answer = match self.action(&req) {
            Ok(data) => json!({"data":data,"warning":warning.take()}),
            Err(e) => {
                let scope = req["action"]
                    .as_str()
                    .filter(|s| s.len() < 24 && s.bytes().all(|b| b.is_ascii_alphabetic()))
                    .unwrap_or("desktop");
                diagnostics::error(scope, &e);
                json!({"error":format!("{e:#}")})
            }
        };
        if self
            .view
            .evaluate_script(&format!("window.reply({seq},{answer})"))
            .is_err()
        {
            diagnostics::record("ERROR", "WebView2 IPC response failed")
        }
    }
}

fn run() -> Result<()> {
    let dir = home()?;
    let Some(mut instance) = Instance::acquire(&dir)? else {
        return Ok(());
    };
    diagnostics::record("INFO", "desktop start");
    let mut settings = Settings::load(&dir)?;
    let db = Db::open(&settings.data_dir(&dir)?)?;
    let warning = db.backup(true).err().map(|e| {
        diagnostics::error("automatic backup", &e);
        format!("自动备份失败：{e}")
    });
    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Codex Timeline")
        .with_window_icon(Icon::from_resource(1, None).ok())
        .with_inner_size(LogicalSize::new(1240, 800))
        .with_min_inner_size(LogicalSize::new(850, 560))
        .build(&event_loop)?;
    instance.attach(window.hwnd(), event_loop.create_proxy())?;
    let proxy = event_loop.create_proxy();
    let mut context = WebContext::new(Some(dir.join("webview")));
    let view=WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("timeline".into(),|_,req|{
            let (mime,asset)= match req.uri().path(){
                "/"=>("text/html",include_str!("../ui/index.html")),
                "/style.css"=>("text/css",include_str!("../ui/style.css")),
                "/app.js"=>("text/javascript",include_str!("../ui/app.js")),
                "/colors.js"=>("text/javascript",include_str!("../ui/colors.js")),
                "/settings.css"=>("text/css",include_str!("../ui/settings.css")),
                "/settings.js"=>("text/javascript",include_str!("../ui/settings.js")),
                "/errors.js"=>("text/javascript",include_str!("../ui/errors.js")),
                "/map.js"=>("text/javascript",include_str!("../ui/map.js")),
                "/map.css"=>("text/css",include_str!("../ui/map.css")),
                _=>("text/plain","")
            };
            Response::builder().header("Content-Type",format!("{mime}; charset=utf-8"))
                .header("Cache-Control","no-store")
                .header("Content-Security-Policy","default-src 'none'; style-src 'self' 'unsafe-inline'; script-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'")
                .body(Cow::Borrowed(asset.as_bytes())).unwrap()
        })
        .with_url("timeline://localhost/")
        .with_navigation_handler(|url|matches!(url.as_str(),"http://timeline.localhost/"|"timeline://localhost/"|"about:blank"))
        .with_new_window_req_handler(|_,_|NewWindowResponse::Deny)
        .with_drag_drop_handler(|_|true)
        .with_hotkeys_zoom(false)
        .with_devtools(false)
        .with_ipc_handler(move|req|{let _=proxy.send_event(req.into_body());})
        .build(&window)?;
    let mut token = 0;
    let handler = ProcessFailedEventHandler::create(Box::new(|_, args| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED;
        if let Some(args) = args {
            let _ = unsafe { args.ProcessFailedKind(&mut kind) };
        }
        let name = match kind {
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => "browser exited",
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => "renderer exited",
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => "renderer unresponsive",
            COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => "GPU process exited",
            _ => "subprocess failure",
        };
        diagnostics::record("ERROR", &format!("WebView2 {name} kind={}", kind.0));
        Ok(())
    }));
    if unsafe { view.webview().add_ProcessFailed(&handler, &mut token) }.is_err() {
        diagnostics::record("WARN", "WebView2 process monitor unavailable");
    }
    let mut warning = warning;
    view.zoom(settings.zoom as f64 / 100.0)?;
    if let Err(err) = instance.set_tray(settings.tray) {
        diagnostics::error("tray", &err);
        settings.tray = false;
        warning = Some(err.to_string());
    }
    let mut app = Desktop {
        base: dir,
        instance,
        settings,
        db,
        window,
        view,
        clear: None,
        destination: None,
    };
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if app.settings.tray {
                    app.window.set_visible(false);
                } else {
                    *flow = ControlFlow::Exit
                }
            }
            Event::UserEvent(raw) => match raw.as_str() {
                "@exit" => *flow = ControlFlow::Exit,
                "@open" => app.instance.open(),
                "@menu" => match app.instance.menu() {
                    1 => app.instance.open(),
                    2 => *flow = ControlFlow::Exit,
                    _ => (),
                },
                "@restoreTray" => {
                    if app.settings.tray
                        && let Err(e) = app.instance.recreate_tray()
                    {
                        diagnostics::error("tray restore", &e);
                        app.instance.open();
                        app.settings.tray = false;
                        warning = Some(e.to_string());
                    }
                }
                _ => app.receive(&raw, &mut warning),
            },
            Event::LoopDestroyed => app.instance.finish(),
            _ => (),
        }
    })
}
fn main() {
    diagnostics::install("desktop");
    if let Err(err) = run() {
        diagnostics::error("startup", &err);
        let msg: Vec<u16> = format!("无法启动 Codex Timeline\n{err:#}")
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                windows_sys::w!("Codex Timeline"),
                16,
            );
        }
    }
}

#[test]
fn project_color_messages_preserve_task_links() -> Result<()> {
    let home = tempfile::TempDir::new()?;
    let root = tempfile::TempDir::new()?;
    let mut db = Db::open(home.path())?;
    let mut create = json!({
        "action":"register", "root":root.path(), "project":"工具", "title":"调试",
        "thread":"codex://threads/00000000-0000-4000-8000-000000000001", "consent":true
    });
    assert!(request(&mut db, &create).is_err());
    create["color"] = json!("0x018AFE");
    let task = request(&mut db, &create)?;
    request(
        &mut db,
        &json!({
            "action":"register", "id":task, "consent":true,
            "thread":"codex://threads/00000000-0000-4000-8000-000000000002"
        }),
    )?;
    let load = json!({"action":"load"});
    let before = request(&mut db, &load)?;
    let update = json!({
        "action":"projectColor", "project_id":before["tasks"][0]["project_id"],
        "previous":"0x018AFE", "color":"0xABCDEF"
    });
    request(&mut db, &update)?;
    assert!(request(&mut db, &update).is_err());
    let after = request(&mut db, &load)?;
    assert_eq!(after["tasks"][0]["color"], "0xABCDEF");
    assert_eq!(after["bindings"].as_array().unwrap().len(), 2);
    assert_eq!(before["bindings"], after["bindings"]);
    assert_eq!(before["events"], after["events"]);
    Ok(())
}
