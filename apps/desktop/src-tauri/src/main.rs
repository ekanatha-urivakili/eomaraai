//! The desktop app: a window around the engine on this computer. The page in it is the same web app as in the browser,
//! and it gets no access to Tauri, so it can do nothing here that it could not do in a browser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod update;
use std::{
    collections::{HashMap, VecDeque},
    fs::OpenOptions,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    webview::{DownloadEvent, NewWindowResponse},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// The engine, when this app started it. One that ran before stays running after.
struct Engine(Mutex<Option<Child>>);
/// A new version that takes the place of this one when the app has ended.
struct Renewal(Mutex<Option<update::Next>>);

fn port() -> u16 {
    std::env::var("EOMARA_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(5310)
}
fn ready() -> bool {
    let ask = || -> std::io::Result<bool> {
        let mut c = TcpStream::connect_timeout(
            &([127, 0, 0, 1], port()).into(),
            Duration::from_millis(300),
        )?;
        c.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(
            c,
            "GET /readyz HTTP/1.1\r\nHost: localhost:{}\r\nConnection: close\r\n\r\n",
            port()
        )?;
        let mut head = [0; 12];
        c.read_exact(&mut head)?;
        Ok(&head == b"HTTP/1.1 200")
    };
    ask().unwrap_or(false)
}
/// A request to the engine on this computer, as the command line sends it: the key is a file that only this person can read.
fn request(method: &str, path: &str, token: &str, body: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        port(),
        token.trim(),
        body.len()
    )
}
/// Asks the engine, and gives its answer when it was a good one.
fn ask_engine(
    token_at: &std::path::Path,
    method: &str,
    path: &str,
    body: &str,
) -> Option<serde_json::Value> {
    let token = std::fs::read_to_string(token_at).ok()?;
    let mut c =
        TcpStream::connect_timeout(&([127, 0, 0, 1], port()).into(), Duration::from_secs(1))
            .ok()?;
    c.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    c.write_all(request(method, path, &token, body).as_bytes())
        .ok()?;
    let mut all = String::new();
    c.take(1 << 20).read_to_string(&mut all).ok()?;
    answer(&all)
}
fn answer(all: &str) -> Option<serde_json::Value> {
    let (head, body) = all.split_once("\r\n\r\n")?;
    head.starts_with("HTTP/1.1 200")
        .then(|| serde_json::from_str(body).ok())?
}
/// Stops Pilot, or switches it off. The menu cannot switch it on: that is for the page, where the person is signed in.
fn end_pilot(app: &AppHandle, off: bool) {
    let Ok(at) = data(app).map(|d| d.join("cli.token")) else {
        return;
    };
    std::thread::spawn(move || {
        let ask = || -> std::io::Result<bool> {
            let token = std::fs::read_to_string(&at)?;
            let mut c = TcpStream::connect_timeout(
                &([127, 0, 0, 1], port()).into(),
                Duration::from_secs(2),
            )?;
            c.set_read_timeout(Some(Duration::from_secs(5)))?;
            let r = if off {
                request("DELETE", "/api/pilot", &token, "")
            } else {
                request("POST", "/api/pilot/tasks", &token, r#"{"goal":"stop"}"#)
            };
            c.write_all(r.as_bytes())?;
            let mut head = [0; 12];
            c.read_exact(&mut head)?;
            Ok(&head == b"HTTP/1.1 200")
        };
        match ask() {
            Ok(true) => eprintln!(
                "Pilot was {}.",
                if off { "switched off" } else { "stopped" }
            ),
            Ok(false) => eprintln!("The engine did not stop Pilot."),
            Err(e) => eprintln!("The engine could not be asked to stop Pilot: {e}"),
        }
    });
}
/// Shows a page, without loading the app again, so that nothing that was typed is lost. `path` is one of ours, never from outside.
fn open_page(app: &AppHandle, path: &str) {
    show(app);
    if let Some(w) = app.get_webview_window("main")
        && w.url().is_ok_and(|u| ours(&u))
    {
        let _ = w.eval(format!("if (location.pathname !== '{path}') {{ history.pushState(null, '', '{path}'); dispatchEvent(new PopStateEvent('popstate')); }}"));
    }
}
/// The small window that stays on top, to speak or write to Pilot while another app is in front. The same keys hide it.
fn small(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("pilot") {
        if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }
    if !ready() {
        show(app); // it says what is wrong
        return;
    }
    let at = format!("http://localhost:{}/app/pilot/small", port());
    let made = WebviewWindowBuilder::new(
        app,
        "pilot",
        WebviewUrl::External(at.parse().expect("address")),
    )
    .title("Pilot – Eomara AI")
    // Room for a question of Pilot with its buttons, and for Stop below it.
    .inner_size(400.0, 520.0)
    .min_inner_size(320.0, 420.0)
    .always_on_top(true)
    .on_navigation(|u| {
        let inside = ours(u) || matches!(u.scheme(), "about" | "blob");
        if !inside {
            outside(u);
        }
        inside
    })
    .on_new_window(|u, _| {
        outside(&u);
        NewWindowResponse::Deny
    })
    .build();
    if let Err(e) = made {
        eprintln!("The small window did not open: {e}");
    }
}
/// The room for a frame with a line of text above it, or below it at the upper edge of the screen.
fn around(x: f64, y: f64, w: f64, h: f64) -> (f64, f64, f64, f64, bool) {
    let below = y < 60.0;
    let wide = (w + 10.0).max(260.0);
    (
        x - 5.0,
        if below { y - 5.0 } else { y - 33.0 },
        wide,
        h + 38.0,
        below,
    )
}
static LATEST_MARK: std::sync::LazyLock<Mutex<serde_json::Value>> =
    std::sync::LazyLock::new(|| Mutex::new(serde_json::Value::Null));
static LATEST_ACTION: std::sync::LazyLock<Mutex<serde_json::Value>> =
    std::sync::LazyLock::new(|| Mutex::new(serde_json::Value::Null));

/// Draws the frame, or takes it away. It lets every click through and never gets the keyboard.
fn draw(app: &AppHandle, mark: &serde_json::Value) {
    if let Ok(mut g) = LATEST_MARK.lock() {
        *g = mark.clone();
    }
    let old = app.get_webview_window("frame");
    let n = |k: &str| mark[k].as_f64();
    let (Some(x), Some(y), Some(w), Some(h)) = (n("x"), n("y"), n("w"), n("h")) else {
        if let Some(f) = old {
            let _ = f.hide();
        }
        return;
    };
    let Some(f) = old else { return };
    // macOS counts in logical points; Windows reports physical pixels, so convert to logical pixels for CSS & layout.
    let scale = if cfg!(target_os = "macos") {
        1.0
    } else {
        f.scale_factor().unwrap_or(1.0).max(0.5)
    };
    let (lx, ly, lw, lh) = (x / scale, y / scale, w / scale, h / scale);
    let (left, top, wide, high, below) = around(lx, ly, lw, lh);
    let _ = f.set_size(tauri::LogicalSize::new(wide, high));
    let _ = f.set_position(tauri::LogicalPosition::new(left, top));
    // The text goes in as text, never as markup.
    let _ = f.eval(format!(
        "if(document.getElementById('says')){{document.body.className={};document.getElementById('says').textContent={};document.getElementById('box').style.right='auto';document.getElementById('box').style.width='{}px'}}",
        serde_json::json!(if below { "below" } else { "" }),
        mark["text"],
        lw
    ));
    let _ = f.show();
}
fn frame(app: &AppHandle) {
    if app.get_webview_window("frame").is_some() {
        return;
    }
    let handle = app.clone();
    let made = WebviewWindowBuilder::new(app, "frame", WebviewUrl::App("frame.html".into()))
        .title("Eomara AI, Pilot")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .on_page_load(move |_, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let mark = LATEST_MARK
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or(serde_json::Value::Null);
                if mark.is_object() {
                    draw(&handle, &mark);
                }
            }
        })
        .build()
        .and_then(|w| w.set_ignore_cursor_events(true));
    if let Err(e) = made {
        eprintln!("The frame for Pilot is not there: {e}");
    }
}
/// Draws the always-on-top live action HUD pill, or hides it when idle. Click-through and non-focusable (NF-13, SR-23).
fn draw_hud(app: &AppHandle, action: &serde_json::Value) {
    if let Ok(mut g) = LATEST_ACTION.lock() {
        *g = action.clone();
    }
    let old = app.get_webview_window("hud");
    let Some(text) = action["text"].as_str().filter(|t| !t.is_empty()) else {
        if let Some(h) = old {
            let _ = h.hide();
        }
        return;
    };
    let Some(h) = old else { return };
    let hud_w = 540.0;
    let hud_h = 50.0;
    let mut left = 200.0;
    let top = 42.0;
    if let Ok(Some(mon)) = h.primary_monitor() {
        let scale = mon.scale_factor().max(0.5);
        let mon_w = mon.size().width as f64 / scale;
        left = ((mon_w - hud_w) / 2.0).max(16.0);
    }
    let _ = h.set_size(tauri::LogicalSize::new(hud_w, hud_h));
    let _ = h.set_position(tauri::LogicalPosition::new(left, top));
    let kind = action["kind"].as_str().unwrap_or("step");
    let seq = action["seq"].as_u64().unwrap_or(0);
    let badge = if seq > 0 {
        format!("#{seq} {kind}")
    } else {
        kind.to_string()
    };
    let app_name = action["app"].as_str().unwrap_or("");
    let cls = if action["status"] == "awaiting_approval" {
        "ask"
    } else {
        ""
    };
    // All untrusted strings go in strictly via textContent, never innerHTML (SR-23).
    let _ = h.eval(format!(
        "if(document.getElementById('text')){{document.body.className={};document.getElementById('kind').textContent={};document.getElementById('text').textContent={};document.getElementById('app').textContent={}}}",
        serde_json::json!(cls),
        serde_json::json!(badge),
        serde_json::json!(text),
        serde_json::json!(app_name),
    ));
    let _ = h.show();
}
fn hud(app: &AppHandle) {
    if app.get_webview_window("hud").is_some() {
        return;
    }
    let handle = app.clone();
    let made = WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("hud.html".into()))
        .title("Eomara AI, Pilot HUD")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .on_page_load(move |_, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let act = LATEST_ACTION
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or(serde_json::Value::Null);
                if act.is_object() {
                    draw_hud(&handle, &act);
                }
            }
        })
        .build()
        .and_then(|w| w.set_ignore_cursor_events(true));
    if let Err(e) = made {
        eprintln!("The HUD for Pilot is not there: {e}");
    }
}
/// Asks the engine again and again what Pilot uses now: often while it is on, and seldom while it is off.
fn watch(app: AppHandle) {
    let Ok(token) = data(&app).map(|d| d.join("cli.token")) else {
        return;
    };
    std::thread::spawn(move || {
        let mut last = serde_json::Value::Null;
        let mut last_action = serde_json::Value::Null;
        loop {
            let v = ask_engine(&token, "GET", "/api/pilot?brief=1&marks=1", "").unwrap_or_default();
            let on = v["on"] == true;
            let mark = v["mark"].clone();
            let action = v["action"].clone();
            if on || mark != last || action != last_action {
                let (h, m, new_m, a, new_a) = (
                    app.clone(),
                    mark.clone(),
                    mark != last,
                    action.clone(),
                    action != last_action,
                );
                let _ = app.run_on_main_thread(move || {
                    frame(&h);
                    hud(&h);
                    if new_m {
                        draw(&h, &m);
                    }
                    if new_a {
                        draw_hud(&h, &a);
                    }
                });
                last = mark;
                last_action = action;
            }
            std::thread::sleep(Duration::from_millis(match (on, v["task"].is_object()) {
                (true, true) => 120,
                (true, false) => 500,
                _ => 3000,
            }));
        }
    });
}
fn data(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(match std::env::var_os("EOMARA_DATA") {
        Some(d) => PathBuf::from(d),
        None if cfg!(windows) => app.path().local_data_dir()?.join("EomaraAI").join("data"),
        None => app.path().home_dir()?.join(".local/share/eomara"),
    })
}
fn start(app: &AppHandle) -> Result<Child, Box<dyn std::error::Error>> {
    let inside = app.path().resource_dir()?;
    let data = data(app)?;
    std::fs::create_dir_all(&data)?;
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(data.join("engine.log"))?;
    // A program that starts from the Dock gets a very short PATH. Agents need git and the tools of the person.
    let path = if cfg!(target_os = "macos") {
        format!(
            "/opt/homebrew/bin:/usr/local/bin:{}",
            std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".into())
        )
    } else {
        std::env::var("PATH").unwrap_or_default()
    };
    let name = if cfg!(windows) {
        "eomara.exe"
    } else {
        "eomara"
    };
    let mut c = Command::new(inside.join("engine").join(name));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    Ok(c.arg("serve")
        .env("PATH", path)
        .env("EOMARA_WEB", inside.join("web"))
        .env("EOMARA_OWNED", "1") // it ends when this pipe closes
        .env("EOMARA_REPLACEABLE", update::place().unwrap_or("no"))
        .stdin(Stdio::piped())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?)
}
fn ours(u: &Url) -> bool {
    u.scheme() == "http" && u.host_str() == Some("localhost") && u.port() == Some(port())
}
/// Other websites open in the browser of the person, not in this window.
fn outside(u: &Url) {
    if matches!(u.scheme(), "http" | "https" | "mailto") {
        // The address is one argument and no shell reads it.
        #[cfg(windows)]
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", u.as_str()])
            .spawn();
        #[cfg(target_os = "macos")]
        let _ = Command::new("open").arg(u.as_str()).spawn();
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = Command::new("xdg-open").arg(u.as_str()).spawn();
    }
}
fn window(app: &AppHandle, works: bool, seen: bool) -> tauri::Result<()> {
    let at = if works {
        WebviewUrl::External(
            format!("http://localhost:{}/app/", port())
                .parse()
                .expect("address"),
        )
    } else {
        WebviewUrl::App("index.html".into())
    };
    WebviewWindowBuilder::new(app, "main", at)
        .title("Eomara AI")
        .inner_size(1280.0, 820.0)
        .min_inner_size(380.0, 560.0)
        .visible(seen)
        .on_navigation(|u| {
            let inside = ours(u) || matches!(u.scheme(), "tauri" | "about" | "blob");
            if !inside {
                outside(u);
            }
            inside
        })
        .on_new_window(|u, _| {
            // Buffer and other sign-ins, sources of an answer, and shared links
            outside(&u);
            NewWindowResponse::Deny
        })
        .on_download(|view, e| {
            let app = view.app_handle();
            match e {
                DownloadEvent::Requested { url, destination } => {
                    // When the person is asked, the file waits in a folder of this app. A question here would hold up the page.
                    let ask = chosen(app).ask_downloads;
                    let dir = if ask {
                        app.path()
                            .app_cache_dir()
                            .map(|d| d.join("downloads"))
                            .ok()
                            .filter(|d| std::fs::create_dir_all(d).is_ok())
                    } else {
                        None
                    };
                    let asked = dir.is_some();
                    if let Some(dir) = dir.or_else(|| app.path().download_dir().ok()) {
                        *destination = free(dir, destination);
                        if asked {
                            let wait = &app.state::<Downloads>().0;
                            wait.lock()
                                .unwrap()
                                .entry(url.to_string())
                                .or_default()
                                .push_back(destination.clone());
                        }
                    }
                }
                // macOS does not say here where the file is.
                DownloadEvent::Finished { url, path, success } => {
                    let cache = app.path().app_cache_dir().ok().map(|d| d.join("downloads"));
                    let state = app.state::<Downloads>();
                    let mut map = state.0.lock().unwrap();
                    let mut from = map.get_mut(url.as_str()).and_then(VecDeque::pop_front);
                    if map.get(url.as_str()).is_some_and(VecDeque::is_empty) {
                        map.remove(url.as_str());
                    }
                    if from.is_none()
                        && let (Some(p), Some(dir)) = (path, cache)
                        && p.starts_with(&dir)
                    {
                        from = Some(p);
                    }
                    drop(map);
                    if let Some(from) = from {
                        if success {
                            place(app, from);
                        } else {
                            let _ = std::fs::remove_file(&from);
                        }
                    }
                }
                _ => {}
            }
            true
        })
        .build()?;
    Ok(())
}
/// A name in the folder that no file has yet.
fn free(dir: PathBuf, wanted: &std::path::Path) -> PathBuf {
    let part = |x: Option<&std::ffi::OsStr>, or: &str| {
        x.map_or(or.to_string(), |x| x.to_string_lossy().into_owned())
    };
    let (stem, end) = (
        part(wanted.file_stem(), "download"),
        part(wanted.extension(), ""),
    );
    let dot = if end.is_empty() { "" } else { "." };
    (1..)
        .map(|n| {
            let n = if n == 1 {
                String::new()
            } else {
                format!(" {n}")
            };
            dir.join(format!("{stem}{n}{dot}{end}"))
        })
        .find(|p| !p.exists())
        .expect("a free name")
}
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
/// The keys that show and hide the window from anywhere: those that were chosen, such as `Cmd+Shift+E`, or the word `off`.
fn shortcut(chosen: Option<&str>, usual: Code) -> Result<Option<Shortcut>, String> {
    match chosen.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(Some(Shortcut::new(
            Some(Modifiers::CONTROL | Modifiers::ALT),
            usual,
        ))),
        Some(s) if s.eq_ignore_ascii_case("off") => Ok(None),
        // Keys without a modifier would be taken away from every other program.
        Some(s) => match s.parse::<Shortcut>() {
            Ok(k) if !k.mods.is_empty() => Ok(Some(k)),
            _ => Err(format!("The shortcut {s} is not usable.")),
        },
    }
}
/// What the person chose under Settings, App. The engine writes the file, and this app only reads it.
#[derive(Clone, Debug, PartialEq)]
struct Choices {
    /// None: the usual keys, or those of the older file `desktop.shortcut`.
    shortcut: Option<String>,
    /// The keys for the small window of Pilot.
    pilot: Option<String>,
    tray: bool,
    /// None: never chosen, so what the system has stays as it is.
    login: Option<bool>,
    ask_downloads: bool,
}
fn choices(json: &str, older: Option<String>) -> Choices {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    Choices {
        shortcut: v["shortcut"].as_str().map(String::from).or(older),
        pilot: v["pilot_shortcut"].as_str().map(String::from),
        tray: v["tray"] != false,
        login: v["login"].as_bool(),
        ask_downloads: v["ask_downloads"] == true,
    }
}
fn chosen(app: &AppHandle) -> Choices {
    let read = |name: &str| {
        data(app)
            .ok()
            .and_then(|d| std::fs::read_to_string(d.join(name)).ok())
    };
    choices(
        &read("desktop.json").unwrap_or_default(),
        read("desktop.shortcut"),
    )
}
/// The choices that are in force now, and where each download that is still running goes.
struct Now(Mutex<Option<Choices>>);
struct Downloads(Mutex<HashMap<String, VecDeque<PathBuf>>>);

/// Takes over what changed since the last look.
fn apply(app: &AppHandle) {
    let new = chosen(app);
    let old = app.state::<Now>().0.lock().unwrap().replace(new.clone());
    if old.is_none_or(|o| (o.shortcut, o.pilot) != (new.shortcut.clone(), new.pilot.clone())) {
        listen(app, new.shortcut.as_deref(), new.pilot.as_deref());
    }
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_visible(new.tray);
    }
    if !new.tray
        && app
            .get_webview_window("main")
            .is_some_and(|w| !w.is_visible().unwrap_or(true))
    {
        show(app);
    }
    if let Some(wanted) = new.login {
        let login = app.autolaunch();
        match login.is_enabled() {
            Ok(on) if on != wanted => {
                let done = if wanted {
                    login.enable()
                } else {
                    login.disable()
                };
                if let Err(e) = done {
                    eprintln!("Open at login was not changed: {e}");
                }
            }
            Ok(_) => {}
            Err(e) => eprintln!("Open at login could not be checked: {e}"),
        }
    }
}
fn listen(app: &AppHandle, chosen: Option<&str>, pilot: Option<&str>) {
    let _ = app.global_shortcut().unregister_all();
    let done = shortcut(chosen, Code::KeyE).and_then(|k| {
        let Some(k) = k else { return Ok(()) };
        app.global_shortcut()
            .on_shortcut(k, |app, _, e| {
                if e.state != ShortcutState::Pressed {
                    return;
                }
                let front = app
                    .get_webview_window("main")
                    .filter(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false));
                match front {
                    Some(w) => {
                        let _ = w.hide();
                    }
                    None => show(app),
                }
            })
            .map_err(|e| e.to_string())
    });
    match done {
        Ok(()) => eprintln!("The shortcut is ready."),
        Err(e) => eprintln!("The shortcut was not set: {e}"), // another program may use these keys
    }
    let done = shortcut(pilot, Code::KeyP).and_then(|k| {
        let Some(k) = k else { return Ok(()) };
        app.global_shortcut()
            .on_shortcut(k, |app, _, e| {
                if e.state == ShortcutState::Pressed {
                    small(app);
                }
            })
            .map_err(|e| e.to_string())
    });
    if let Err(e) = done {
        eprintln!("The shortcut for Pilot was not set: {e}");
    }
}
/// Asks where a finished download is to be, and moves it there. Without an answer the file is thrown away.
fn place(app: &AppHandle, from: PathBuf) {
    let name = from
        .file_name()
        .map_or("download".into(), |n| n.to_string_lossy().into_owned());
    let mut ask = app.dialog().file().set_file_name(name);
    if let Ok(dir) = app.path().download_dir() {
        ask = ask.set_directory(dir);
    }
    ask.save_file(move |to| {
        let moved = match to.and_then(|t| t.into_path().ok()) {
            Some(to) => std::fs::rename(&from, &to).or_else(|_| {
                std::fs::copy(&from, &to)?; // another disk
                std::fs::remove_file(&from)
            }),
            None => std::fs::remove_file(&from),
        };
        if let Err(e) = moved {
            eprintln!("The download is still at {}: {e}", from.display());
        }
    });
}

/// Looks whether the engine has a new version ready, which it does only after the owner pressed the button. Then this app ends,
/// and the new one takes its place.
fn renew(app: &AppHandle) {
    if app.try_state::<Engine>().is_none() {
        return; // another engine runs here, which this app cannot end
    }
    let Ok(folder) = data(app).map(|d| d.join("updates")) else {
        return;
    };
    let Some((version, file)) = update::take(&folder) else {
        return;
    };
    match update::prepare(&folder, &version, &file) {
        Ok(next) => {
            *app.state::<Renewal>().0.lock().unwrap() = Some(next);
            app.exit(0);
        }
        Err(e) => update::problem(&folder, &e),
    }
}
/// The entry in the menu says when there is something newer.
fn update_entry(v: &serde_json::Value) -> String {
    match v["latest"].as_str().filter(|_| v["newer"] == true) {
        Some(new) => format!("Update to {new}…"),
        None => "Updates…".into(),
    }
}
/// The entry for teams says how many tasks and questions wait for the person.
fn team_entry(v: &serde_json::Value) -> String {
    match v["count"].as_u64() {
        Some(n) if n > 0 => format!("Teams, {n} {} you", if n == 1 { "needs" } else { "need" }),
        _ => "Teams".into(),
    }
}
/// Ends the engine that this app started.
fn end_engine(app: &AppHandle) {
    let Some(engine) = app.try_state::<Engine>() else {
        return;
    };
    let Some(mut child) = engine.0.lock().unwrap().take() else {
        return;
    };
    // A polite end first, so that running work can stop properly.
    drop(child.stdin.take()); // the engine ends when this pipe closes
    #[cfg(unix)]
    let _ = Command::new("kill").arg(child.id().to_string()).status();
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(5) {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}
/// How the system starts this app at login.
const HIDDEN: &str = "--hidden";

fn main() {
    let app = tauri::Builder::default();
    // A second start shows the window that is there. macOS does this by itself.
    #[cfg(windows)]
    let app = app.plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)));
    app.plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .manage(Now(Mutex::new(None)))
        .manage(Renewal(Mutex::new(None)))
        .manage(Downloads(Mutex::new(HashMap::new())))
        .setup(|app| {
            let h = app.handle();
            let mut works = ready();
            if !works {
                match start(h) {
                    Ok(child) => {
                        app.manage(Engine(Mutex::new(Some(child))));
                        let begun = Instant::now();
                        while !works && begun.elapsed() < Duration::from_secs(20) {
                            std::thread::sleep(Duration::from_millis(100));
                            works = ready();
                        }
                    }
                    Err(e) => eprintln!("The engine did not start: {e}"),
                }
            }
            // At login it starts out of the way, if there is a place to open it from.
            let quiet = std::env::args().any(|a| a == HIDDEN) && chosen(h).tray;
            window(h, works, !quiet)?;
            let open = MenuItem::with_id(h, "open", "Open Eomara AI", true, None::<&str>)?;
            let pilot = MenuItem::with_id(h, "pilot", "Open Pilot", true, None::<&str>)?;
            let team = MenuItem::with_id(
                h,
                "team",
                team_entry(&serde_json::Value::Null),
                true,
                None::<&str>,
            )?;
            let little =
                MenuItem::with_id(h, "pilot-small", "Small Pilot window", true, None::<&str>)?;
            let stop = MenuItem::with_id(h, "pilot-stop", "Stop Pilot", true, None::<&str>)?;
            let off = MenuItem::with_id(h, "pilot-off", "Turn off Pilot", true, None::<&str>)?;
            let newer = MenuItem::with_id(h, "updates", "Updates…", true, None::<&str>)?;
            let line = || PredefinedMenuItem::separator(h);
            let quit = MenuItem::with_id(h, "quit", "Quit", true, None::<&str>)?;
            // The menu bar of macOS gives a template its colour, light or dark. The tray of Windows shows the app icon.
            let icon = TrayIconBuilder::with_id("main");
            let icon = if cfg!(target_os = "macos") {
                icon.icon_templated(tauri::include_image!("icons/tray.png"))
            } else {
                icon.icon(app.default_window_icon().expect("icon").clone())
            };
            icon.tooltip("Eomara AI")
                .menu(&Menu::with_items(
                    h,
                    &[
                        &open,
                        &team,
                        &line()?,
                        &pilot,
                        &little,
                        &stop,
                        &off,
                        &line()?,
                        &newer,
                        &quit,
                    ],
                )?)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => show(app),
                    "pilot" => open_page(app, "/app/pilot"),
                    "team" => open_page(app, "/app/agents/team"),
                    "updates" => open_page(app, "/app/settings/updates"),
                    "pilot-small" => small(app),
                    "pilot-stop" => end_pilot(app, false),
                    "pilot-off" => end_pilot(app, true),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            apply(h);
            watch(h.clone());
            // The page has no way to call this app, so it looks for a change of the file itself.
            let h = h.clone();
            std::thread::spawn(move || {
                let token = data(&h).map(|d| d.join("cli.token")).unwrap_or_default();
                let mut n = 0u32;
                loop {
                    n = (n + 1) % 30; // the menu needs a look only once a minute
                    std::thread::sleep(Duration::from_secs(2));
                    renew(&h);
                    if n == 10 {
                        let v = ask_engine(&token, "GET", "/api/updates", "").unwrap_or_default();
                        let _ = newer.set_text(update_entry(&v));
                    }
                    if n.is_multiple_of(5) {
                        let v = ask_engine(&token, "GET", "/api/needs-you", "").unwrap_or_default();
                        let _ = team.set_text(team_entry(&v));
                    }
                    let new = chosen(&h);
                    let same = h.state::<Now>().0.lock().unwrap().as_ref() == Some(&new);
                    if !same {
                        let on = h.clone();
                        let _ = h.run_on_main_thread(move || apply(&on));
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            // Closing the window keeps the engine for jobs, the browser and the editor. Quit ends it. Without the icon in the
            // menu bar nobody would see that it still runs, so then closing ends it, too.
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "pilot" {
                    return; // the next press of the keys makes a new one
                }
                if chosen(w.app_handle()).tray {
                    api.prevent_close();
                    let _ = w.hide();
                } else {
                    w.app_handle().exit(0);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, e| match e {
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show(app),
            RunEvent::Exit => {
                end_engine(app);
                if let Some(next) = app.state::<Renewal>().0.lock().unwrap().take() {
                    update::finish(&next);
                }
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shortcut(chosen: Option<&str>) -> Result<Option<Shortcut>, String> {
        super::shortcut(chosen, Code::KeyE)
    }
    #[test]
    fn a_request_to_the_engine_is_whole() {
        let r = request("POST", "/api/pilot/tasks", "abc\n", r#"{"goal":"stop"}"#);
        assert!(r.starts_with("POST /api/pilot/tasks HTTP/1.1\r\nHost: localhost:"));
        assert!(r.contains("\r\nAuthorization: Bearer abc\r\n"));
        assert!(r.contains("\r\nContent-Length: 15\r\n"));
        assert!(r.ends_with("\r\n\r\n{\"goal\":\"stop\"}"));
    }
    #[test]
    fn an_answer_counts_only_when_it_is_good() {
        let ok = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\r\n{\"on\":true}";
        assert_eq!(answer(ok).unwrap()["on"], true);
        assert!(answer(&ok.replace("200 OK", "403 Forbidden")).is_none());
        assert!(answer("HTTP/1.1 200 OK\r\n\r\nnot json").is_none() && answer("").is_none());
    }
    #[test]
    fn the_menu_names_a_newer_version() {
        let v = |newer: bool| serde_json::json!({ "latest": "9.0.0", "newer": newer });
        assert_eq!(update_entry(&v(true)), "Update to 9.0.0…");
        assert_eq!(update_entry(&v(false)), "Updates…");
        assert_eq!(update_entry(&serde_json::Value::Null), "Updates…");
    }
    #[test]
    fn the_menu_says_how_many_tasks_wait() {
        let v = |n: u64| serde_json::json!({ "count": n });
        assert_eq!(team_entry(&v(1)), "Teams, 1 needs you");
        assert_eq!(team_entry(&v(3)), "Teams, 3 need you");
        assert_eq!(team_entry(&v(0)), "Teams");
        assert_eq!(team_entry(&serde_json::Value::Null), "Teams");
    }
    #[test]
    fn the_frame_leaves_room_for_its_text() {
        assert_eq!(
            around(500.0, 300.0, 400.0, 30.0),
            (495.0, 267.0, 410.0, 68.0, false)
        );
        let (_, top, wide, _, below) = around(10.0, 20.0, 40.0, 20.0);
        assert!(
            below && top == 15.0 && wide == 260.0,
            "small things get a text that can be read"
        );
    }
    #[test]
    fn the_shortcut_can_be_chosen() {
        let usual = shortcut(None).unwrap().unwrap();
        let pilot = super::shortcut(None, Code::KeyP).unwrap().unwrap();
        assert_ne!(usual, pilot, "each window has its own keys");
        assert!(shortcut(None).unwrap().is_some());
        assert_eq!(shortcut(Some("off\n")), Ok(None));
        assert_ne!(shortcut(Some("Cmd+Shift+E")), shortcut(None));
        assert!(shortcut(Some("E")).is_err() && shortcut(Some("nonsense+")).is_err());
        // What the settings page writes: every key that it can send is understood here.
        for keys in [
            "Ctrl+Alt+E",
            "Shift+Super+K",
            "Ctrl+7",
            "Alt+Space",
            "Super+F12",
        ] {
            assert!(shortcut(Some(keys)).is_ok(), "{keys}");
        }
    }
    #[test]
    fn choices_come_from_the_file_and_have_defaults() {
        let first = choices("", None);
        assert!(first.tray && first.login.is_none() && !first.ask_downloads);
        assert_eq!(first.shortcut, None);
        assert_eq!(
            choices("not json", Some("off".into())).shortcut.as_deref(),
            Some("off")
        );
        let c = choices(
            r#"{"shortcut":"Ctrl+Alt+K","pilot_shortcut":"off","tray":false,"login":true,"ask_downloads":true}"#,
            Some("off".into()),
        );
        assert_eq!(c.shortcut.as_deref(), Some("Ctrl+Alt+K"));
        assert_eq!(c.pilot.as_deref(), Some("off"));
        assert_eq!(
            (c.tray, c.login, c.ask_downloads),
            (false, Some(true), true)
        );
        // "Usual" in the settings is an empty text, which overrides an older desktop.shortcut file.
        assert_eq!(
            choices(r#"{"shortcut":""}"#, Some("off".into()))
                .shortcut
                .as_deref(),
            Some("")
        );
        assert!(
            shortcut(
                choices(r#"{"shortcut":""}"#, Some("off".into()))
                    .shortcut
                    .as_deref()
            )
            .unwrap()
            .is_some()
        );
    }
}
