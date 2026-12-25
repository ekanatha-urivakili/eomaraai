//! Keeps the computer awake while an agent works, when the person asked for that. The screen may still go dark.
use crate::app::S;
use std::process::Stdio;

/// The system stays awake until this is dropped.
pub struct Awake(Option<tokio::process::Child>);

/// macOS and Linux have a small program for it. Windows has none, so there this does nothing.
fn program() -> Option<(&'static str, Vec<String>)> {
    if cfg!(target_os = "macos") {
        // It also ends with the engine, even when that is killed.
        let me = std::process::id().to_string();
        Some(("/usr/bin/caffeinate", vec!["-i".into(), "-w".into(), me]))
    } else if cfg!(target_os = "linux") {
        // `cat` waits on piped stdin, so dropping Awake closes stdin and both `cat` and `systemd-inhibit` exit cleanly.
        let args = [
            "--what=idle:sleep",
            "--who=Eomara AI",
            "--why=An agent works",
            "cat",
        ];
        Some(("systemd-inhibit", args.map(String::from).to_vec()))
    } else {
        None
    }
}
pub fn possible() -> bool {
    program().is_some()
}
pub fn hold(app: &S) -> Awake {
    if crate::prefs::desktop(app)["awake"] != true {
        return Awake(None);
    }
    Awake(program().and_then(|(p, args)| {
        let stdin = if cfg!(target_os = "linux") {
            Stdio::piped()
        } else {
            Stdio::null()
        };
        tokio::process::Command::new(p)
            .args(args)
            .stdin(stdin)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .ok()
    }))
}
impl Awake {
    pub fn on(&self) -> bool {
        self.0.is_some()
    }
}
