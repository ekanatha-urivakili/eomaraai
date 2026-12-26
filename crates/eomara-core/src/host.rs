//! What only the owner can do, and only on this very computer: pick a folder in a window of the system, run a command,
//! edit a file, and set up the VS Code extension and the command line.
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad},
    http::Body,
    tools,
};
use axum::{
    Json,
    extract::{FromRequestParts, Query, State},
    http::request::Parts,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

/// The owner, with a browser or app on the computer of the engine. A phone and a tunnel never pass.
pub struct Here(pub User);
impl FromRequestParts<S> for Here {
    type Rejection = ApiError;
    async fn from_request_parts(p: &mut Parts, app: &S) -> R<Self> {
        let u = User::from_request_parts(p, app).await?;
        u.admin()?;
        u.here(app)?;
        Ok(Self(u))
    }
}

struct Editor {
    id: &'static str,
    name: &'static str,
    program: &'static str,
    app: &'static str,
    win: &'static str,
}
const EDITORS: [Editor; 4] = [
    Editor {
        id: "vscode",
        name: "VS Code",
        program: "code",
        app: "Visual Studio Code.app",
        win: "Microsoft VS Code",
    },
    Editor {
        id: "insiders",
        name: "VS Code Insiders",
        program: "code-insiders",
        app: "Visual Studio Code - Insiders.app",
        win: "Microsoft VS Code Insiders",
    },
    Editor {
        id: "cursor",
        name: "Cursor",
        program: "cursor",
        app: "Cursor.app",
        win: "cursor",
    },
    Editor {
        id: "vscodium",
        name: "VSCodium",
        program: "codium",
        app: "VSCodium.app",
        win: "VSCodium",
    },
];
/// The command line program of an editor. It is looked up in the usual places, so the PATH does not have to have it.
fn program(e: &Editor) -> Option<PathBuf> {
    let mut at = vec![];
    if cfg!(target_os = "macos") {
        let inside = format!("{}/Contents/Resources/app/bin", e.app);
        for root in [
            PathBuf::from("/Applications"),
            crate::app::home().join("Applications"),
        ] {
            at.push(root.join(&inside).join(e.program));
            at.push(root.join(&inside).join("code"));
        }
    }
    if cfg!(windows) {
        for (var, sub) in [("LOCALAPPDATA", "Programs"), ("ProgramFiles", "")] {
            if let Some(r) = std::env::var_os(var) {
                let dir = Path::new(&r).join(sub).join(e.win);
                at.push(dir.join("bin").join(format!("{}.cmd", e.program)));
                at.push(
                    dir.join("resources/app/bin")
                        .join(format!("{}.cmd", e.program)),
                );
            }
        }
    } else if let Some(path) = std::env::var_os("PATH") {
        at.extend(
            std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(e.program)),
        );
    }
    at.into_iter().find(|p| p.is_file())
}
async fn run(program: &Path, args: &[&str], limit: u64) -> R<String> {
    let mut c = tokio::process::Command::new(program);
    c.args(args).stdin(Stdio::null()).kill_on_drop(true);
    tools::no_window(&mut c);
    let o = tokio::time::timeout(Duration::from_secs(limit), c.output())
        .await
        .map_err(|_| bad("The program took too long."))??;
    if !o.status.success() {
        let e = String::from_utf8_lossy(&o.stderr);
        return Err(bad(format!(
            "It did not work: {}",
            crate::guard::clip(e.trim(), 400)
        )));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
/// The version of the extension inside this build. It is the version of the engine: a test below holds them together, so that an
/// update of the app is also an update of the extension.
const EXTENSION: &str = env!("CARGO_PKG_VERSION");
/// Whether an editor has an older extension than the one inside this build. A version that cannot be read is left alone.
fn outdated(installed: Option<&str>) -> bool {
    let ours = crate::updates::version(EXTENSION);
    installed
        .and_then(crate::updates::version)
        .is_some_and(|v| Some(v) < ours)
}
/// The version of the extension in an editor, if it has it.
async fn installed(program: &Path) -> Option<String> {
    let list = run(program, &["--list-extensions", "--show-versions"], 20)
        .await
        .unwrap_or_default();
    list.lines()
        .find_map(|l| l.strip_prefix("eomara.eomara@"))
        .map(str::to_string)
}
async fn put(program: &Path, file: &Path) -> R<String> {
    let file = file.display().to_string();
    run(program, &["--install-extension", &file, "--force"], 120).await
}
/// After the desktop app was updated, puts the extension that came with it into each editor that has an older one, as an app renews
/// its parts. No marketplace is involved. An editor without the extension is not touched: the owner adds it once under Settings.
pub async fn renew_extensions(app: S) {
    // Only an installed app: a test or an engine from source must not change the editors of the person.
    if app.cfg.place != crate::updates::Place::App {
        return;
    }
    let Some(file) = vsix() else { return };
    for e in &EDITORS {
        let Some(p) = program(e) else { continue };
        if !outdated(installed(&p).await.as_deref()) {
            continue;
        }
        match put(&p, &file).await {
            Ok(_) => tracing::info!(
                event = "extension_renewed",
                "The extension in {} is now version {EXTENSION}",
                e.name
            ),
            Err(err) => tracing::warn!(
                event = "extension_renew_failed",
                "The extension in {} was not renewed: {}",
                e.name,
                err.msg
            ),
        }
    }
}
/// The extension, beside the program in the desktop app, or in this repository.
fn vsix() -> Option<PathBuf> {
    let exe = tools::real(&std::env::current_exe().ok()?).ok()?;
    let dir = exe.parent()?;
    let own = dir.join("eomara.vsix");
    if own.is_file() {
        return Some(own);
    }
    let built = dir.parent()?.parent()?.join("apps/vscode/eomara.vsix");
    built.is_file().then_some(built)
}
/// Where the command `eomara` goes. Both places belong to the person, so no administrator is needed.
fn link() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("LOCALAPPDATA").map_or_else(crate::app::home, PathBuf::from);
        base.join("Microsoft/WindowsApps/eomara.cmd")
    } else {
        crate::app::home().join(".local/bin/eomara")
    }
}
fn linked() -> bool {
    let Ok(me) = std::env::current_exe().and_then(|e| tools::real(&e)) else {
        return false;
    };
    if cfg!(windows) {
        std::fs::read_to_string(link()).is_ok_and(|t| t.contains(&me.display().to_string()))
    } else {
        tools::real(link()).is_ok_and(|p| p == me)
    }
}
pub async fn info(here: Here) -> R<Json<Value>> {
    let _ = here;
    let mut editors = vec![];
    for e in &EDITORS {
        let Some(p) = program(e) else { continue };
        let has = installed(&p).await;
        let old = outdated(has.as_deref());
        editors.push(json!({ "id": e.id, "name": e.name, "installed": has, "outdated": old }));
    }
    let dir = link().parent().map(Path::to_path_buf).unwrap_or_default();
    let on_path =
        std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|x| x == dir));
    Ok(Json(json!({
        "os": std::env::consts::OS, "editors": editors, "extension": vsix().is_some(), "version": EXTENSION,
        "cli": { "installed": linked(), "path": link(), "on_path": on_path }, "sandbox": tools::sandboxed(),
    })))
}
pub async fn install_extension(State(app): State<S>, Here(u): Here, b: Body) -> R<Json<Value>> {
    let e = EDITORS
        .iter()
        .find(|e| e.id == b.str("editor"))
        .ok_or_else(|| bad("Choose an editor."))?;
    let p = program(e).ok_or_else(|| bad(format!("{} was not found on this computer.", e.name)))?;
    let file = vsix().ok_or_else(|| {
        bad("The extension is not part of this build. Run: npm run package in apps/vscode")
    })?;
    put(&p, &file).await?;
    app.audit(&u.id, "extension.install", None, None, Some(e.id));
    Ok(Json(json!({ "ok": true, "name": e.name })))
}
/// Opens the page of the system settings where a permission for Pilot is given. The person decides there, and nothing is switched here.
pub async fn permission(_: State<S>, _: Here, b: Body) -> R<Json<Value>> {
    let page = match b.0["what"].as_str() {
        Some("accessibility") => "Privacy_Accessibility",
        Some("pictures") => "Privacy_ScreenCapture",
        _ => return Err(bad("There is no such permission.")),
    };
    if !cfg!(target_os = "macos") {
        return Err(bad("Only macOS asks for this permission."));
    }
    let at = format!("x-apple.systempreferences:com.apple.preference.security?{page}");
    let done = tokio::process::Command::new("open")
        .arg(at)
        .status()
        .await?;
    if !done.success() {
        return Err(bad("The system settings did not open."));
    }
    Ok(Json(json!({ "ok": true })))
}
pub async fn install_cli(State(app): State<S>, Here(u): Here) -> R<Json<Value>> {
    // The command points at the program inside the app, so it is renewed with the app. From a disk image it would point at a place
    // that is gone after the next start, and never get an update.
    if app.cfg.place == crate::updates::Place::Fixed {
        return Err(bad(
            "Move Eomara AI to the Applications folder and start it from there first, so that the command is updated with the app.",
        ));
    }
    let me = tools::real(&std::env::current_exe()?)?;
    let at = link();
    if let Some(d) = at.parent() {
        std::fs::create_dir_all(d)?;
    }
    // Something else with this name is not ours to replace.
    let ours = std::fs::symlink_metadata(&at).map(|m| {
        m.is_symlink()
            || std::fs::read_to_string(&at).is_ok_and(|t| t.starts_with("@rem Eomara AI"))
    });
    match ours {
        Ok(false) => {
            return Err(bad(format!(
                "{} exists already and is not from Eomara AI.",
                at.display()
            )));
        }
        Ok(true) => std::fs::remove_file(&at)?,
        Err(_) => {}
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&me, &at)?;
    #[cfg(windows)]
    std::fs::write(
        &at,
        format!("@rem Eomara AI\r\n@\"{}\" %*\r\n", me.display()),
    )?;
    app.audit(&u.id, "cli.install", None, None, at.to_str());
    Ok(Json(json!({ "ok": true, "path": at })))
}
/// Opens the folder window of the system. The path that comes back is still checked when the folder is added.
pub async fn pick(here: Here) -> R<Json<Value>> {
    let _ = here;
    let (p, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
        (
            "/usr/bin/osascript",
            vec![
                "-e",
                "POSIX path of (choose folder with prompt \"Choose the folder of one project\")",
            ],
        )
    } else if cfg!(windows) {
        (
            "powershell.exe",
            vec![
                "-NoProfile",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = 'Choose the folder of one project'; $w = New-Object System.Windows.Forms.Form -Property @{TopMost=$true}; if ($d.ShowDialog($w) -eq 'OK') { [Console]::OutputEncoding = [Text.Encoding]::UTF8; Write-Output $d.SelectedPath }",
            ],
        )
    } else {
        ("zenity", vec!["--file-selection", "--directory"])
    };
    // Closing the window is no error.
    let path = run(Path::new(p), &args, 600).await.unwrap_or_default();
    Ok(Json(json!({ "path": path.trim() })))
}
/// Runs a line that the person typed, with the same fence as the commands of agents.
pub async fn command(State(app): State<S>, Here(u): Here, b: Body) -> R<Json<Value>> {
    let f = tools::folder(&app, &u.id, &b.str("folder"))?;
    if !f.writable {
        return Err(
            bad("This folder is read only. Allow changes on the Folders page.").code("read_only"),
        );
    }
    let line = b.str("command");
    if line.trim().is_empty() || line.len() > 4000 {
        return Err(bad("Write a command."));
    }
    let (program, first) = if cfg!(windows) {
        ("powershell.exe", vec!["-NoProfile", "-Command"])
    } else {
        ("/bin/sh", vec!["-c"])
    };
    let args: Vec<&str> = first.into_iter().chain([line.as_str()]).collect();
    app.audit(&u.id, "terminal.run", None, None, None);
    let out = tools::run_command(&f.root, &app.cfg.data, app.cfg.port, &json!({ "program": program, "args": args, "network": b.0["network"] == true, "timeout_seconds": 600 })).await?;
    Ok(Json(json!({ "output": out })))
}
pub async fn file(
    State(app): State<S>,
    Here(u): Here,
    q: Query<HashMap<String, String>>,
) -> R<Json<Value>> {
    let get = |k: &str| q.get(k).map_or("", String::as_str);
    let f = tools::folder(&app, &u.id, get("folder"))?;
    let p = tools::resolve(&f.root, get("path"))?;
    let text = tools::text_file(&p).ok_or_else(|| bad("This is not a text file of up to 1 MB."))?;
    Ok(Json(
        json!({ "path": get("path"), "hash": crate::keys::sha(&text), "text": text, "writable": f.writable }),
    ))
}
/// Saves a file that the person edited. The old content is kept for an undo, like for a change of an agent.
pub async fn save(State(app): State<S>, Here(u): Here, b: Body) -> R<Json<Value>> {
    let f = tools::folder(&app, &u.id, &b.str("folder"))?;
    let args = json!({ "path": b.str("path"), "content": b.0["text"] });
    let (p, before, new) = tools::planned(&f.root, "write_file", &args)?;
    if before.as_ref().map(crate::keys::sha).unwrap_or_default() != b.str("hash") {
        return Err(ApiError::new(
            409,
            "The file was changed in the meantime. Open it again.",
        ));
    }
    tools::write(
        &app,
        &u.id,
        None,
        &f,
        &p,
        before.as_deref(),
        &new,
        "edited by hand",
    )?;
    Ok(Json(json!({ "hash": crate::keys::sha(&new) })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_extension_has_the_version_of_the_engine() {
        let p: Value =
            serde_json::from_str(include_str!("../../../apps/vscode/package.json")).unwrap();
        assert_eq!(
            p["version"], EXTENSION,
            "raise the version in apps/vscode/package.json with the app"
        );
    }
    #[test]
    fn only_an_older_extension_is_renewed() {
        let (a, b, c) = crate::updates::version(EXTENSION).unwrap();
        assert!(outdated(Some("0.4.0")));
        assert!(outdated(Some(&format!("{a}.{b}.{}", c.saturating_sub(1)))) || c == 0);
        assert!(!outdated(Some(EXTENSION)));
        assert!(!outdated(Some(&format!("{a}.{b}.{}", c + 1))), "never back");
        assert!(!outdated(Some("1.2.3-dev")), "not readable");
        assert!(!outdated(None), "not installed");
    }
}
