//! What Pilot may do. Everything here is decided from what the engine itself saw, never from what a model says about it.
//! The words are English. An app in another language has other names on its buttons, so there “ask each time” is the safe choice.
use super::{
    desk::{Click, Combo, Node, plain},
    said::{Meant, meant},
};
use crate::guard;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, PartialEq)]
pub enum Verdict {
    No(String),
    /// The person decides, with a press: a spoken yes can come from anybody in the room.
    Ask(String),
    /// The person decides, and may say it.
    Say(String),
    Go,
}

fn ask(why: &str) -> Verdict {
    Verdict::Ask(why.into())
}

/// Apps that open the whole computer, hold passwords, or set the limits. The first list is compared as a whole name.
const CLOSED: &[&str] = &[
    "terminal",
    "code",
    "code oss",
    "code insiders",
    "vscodium",
    "cursor",
    "zed",
    "xcode",
    "pwsh",
    "settings",
    "passwords",
    "console",
    "hyper",
    "warp",
    "kitty",
    "xterm",
    "uxterm",
    "cmd",
    "run",
    "automator",
    "shortcuts",
    "emacs",
    "vim",
    "gvim",
    "neovide",
    "installer",
    "wsl",
    "putty",
    "foot",
    "urxvt",
    "rxvt",
    "tabby",
    "mintty",
];
/// These are closed wherever they stand in a name.
const CLOSED_PART: &[&str] = &[
    "eomara",
    "iterm",
    "ghostty",
    "alacritty",
    "wezterm",
    "konsole",
    "tilix",
    "terminator",
    "guake",
    "yakuake",
    "git bash",
    "terminal",
    "powershell",
    "command prompt",
    "visual studio",
    "code insiders",
    "code oss",
    "xcode",
    "zed preview",
    "cursor nightly",
    "intellij",
    "pycharm",
    "webstorm",
    "clion",
    "goland",
    "rider",
    "rubymine",
    "phpstorm",
    "datagrip",
    "rustrover",
    "android studio",
    "sublime text",
    "windsurf",
    "script editor",
    "1password",
    "bitwarden",
    "keychain",
    "lastpass",
    "dashlane",
    "keepass",
    "nordpass",
    "enpass",
    "roboform",
    "strongbox",
    "authpass",
    "macpass",
    "authy",
    "proton pass",
    "seahorse",
    "password",
    "system settings",
    "system preferences",
    "control panel",
    "control center",
    "control centre",
    "registry editor",
    "regedit",
    "task manager",
    "activity monitor",
    "disk utility",
    "directory utility",
    "migration assistant",
    "local security policy",
    "computer management",
    "group policy",
    "authenticator",
];
/// Why this app stays closed, if it does.
pub fn closed(app: &str, window: &str) -> Option<String> {
    let (a, w) = (plain(app), window.to_lowercase());
    if w.contains("eomara ai") || a.contains("eomara") {
        return Some("This is the window of Eomara AI itself. Pilot never uses it, so that it cannot answer its own questions. Open the app that you need with open_app.".into());
    }
    if a.is_empty() {
        return Some(
            "This window does not say which app it belongs to, so it stays closed.".into(),
        );
    }
    (CLOSED.contains(&a.as_str()) || CLOSED_PART.iter().any(|p| a.contains(p))).then(|| {
        format!("{app} stays closed for Pilot: it could change the computer, or shows passwords. Pilot opens it when the person asks for just that, and never works in it.")
    })
}
/// Whether this is Eomara AI itself. It is not even opened, because its page is where the person answers.
pub fn own(app: &str) -> bool {
    plain(app).contains("eomara")
}
/// An address that a model wishes for. It leaves the computer, and could carry away what stood in a window.
pub fn site(url: &str, goal: &str) -> Verdict {
    if guard::check_address(url).is_err() {
        return Verdict::No("The address looks like it holds something private.".into());
    }
    match meant(url, goal) {
        Meant::Named => Verdict::Go,
        Meant::Known => {
            Verdict::Say("You said the name of this website, but not its address.".into())
        }
        Meant::No => {
            ask("You did not say this address. It could send something that Pilot has read.")
        }
    }
}

static RISKY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(send|reply|forward|post|publish|share|tweet|comment|submit|upload|invite|call|dial|",
        r"delete|remove|erase|clear|empty|discard|overwrite|replace|reset|restore|revert|trash|bin|unsubscribe|",
        r"destroy|wipe|format|purge|terminate|deactivate|revoke|",
        r"buy|pay|purchase|order|checkout|check\s+out|book|subscribe|donate|transfer|withdraw|deposit|bid|trade|sell|",
        r"accept|agree|allow|approve|authori[sz]e|grant|confirm|consent|enable|disable|turn\s+(on|off)|trust|decline|reject|deny|",
        r"install|uninstall|update|upgrade|download|run|execute|open\s+with|",
        r"sign|signin|signout|log|login|logout|quit|exit|shut|shutdown|restart|reboot|close|leave|block|report|merge|deploy|push|commit|",
        r"yes|ok|okay|continue|proceed|next|done|finish|apply|don'?t\s+save)\b"
    ))
    .expect("pattern")
});
/// What a click on an element could do that cannot be taken back.
fn hard(n: &Node) -> Option<String> {
    if n.name.is_empty() {
        return Some("The element has no name, so nobody can tell what it does.".into());
    }
    if n.dialog {
        return Some("It answers a question of the app.".into());
    }
    // An app can call a button “C” and say elsewhere that it clears everything.
    RISKY
        .find(&n.name)
        .or_else(|| RISKY.find(&n.hint))
        .map(|m| {
            format!(
                "“{}” can do something that cannot be taken back.",
                m.as_str()
            )
        })
}
pub fn press(n: &Node) -> Verdict {
    if !n.enabled {
        return Verdict::No("This element is switched off at the moment.".into());
    }
    if n.password {
        return Verdict::No("Pilot does not touch password fields.".into());
    }
    // Text can be a link in disguise, but there is no reason to press it.
    if n.reads() {
        return Verdict::No("This is only text. Choose an element with a number.".into());
    }
    if n.writes() {
        return Verdict::Go; // It only gets the cursor.
    }
    hard(n).map_or(Verdict::Go, Verdict::Ask)
}
/// Where a double click opens files and programs of any kind, and dragging moves them.
fn holds_files(app: &str) -> bool {
    const FILES: &[&str] = &[
        "finder",
        "explorer",
        "windows explorer",
        "file explorer",
        "files",
        "nautilus",
        "dolphin",
        "thunar",
        "nemo",
        "caja",
        "pcmanfm",
        "path finder",
        "forklift",
    ];
    FILES.contains(&plain(app).as_str())
}
/// A double click has the rules of a press. A right click only opens a menu, and its entries have the rules of a press again.
pub fn click(n: &Node, how: Click, app: &str) -> Verdict {
    match (press(n), how) {
        (Verdict::No(why), _) => Verdict::No(why),
        (v, Click::One) => v,
        (v, Click::Double) => {
            if n.password {
                Verdict::No("Pilot does not touch password fields.".into())
            } else if holds_files(app) {
                ask("A double click here opens a file or starts a program.")
            } else {
                v
            }
        }
        (_, Click::Right) if n.dialog => ask("It belongs to a question of the app."),
        (_, Click::Right) => Verdict::Go,
    }
}
pub fn drag(from: &Node, to: &Node, app: &str) -> Verdict {
    for n in [from, to] {
        if n.password {
            return Verdict::No("Pilot does not touch password fields.".into());
        }
        if !n.enabled {
            return Verdict::No("This element is switched off at the moment.".into());
        }
    }
    if holds_files(app) {
        return ask("Dragging here moves files.");
    }
    hard(from)
        .or_else(|| hard(to))
        .map_or(Verdict::Go, Verdict::Ask)
}
/// An entry of a menu, by its whole path.
pub fn menu(path: &str, enabled: bool) -> Verdict {
    static REACHES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(macros?|scripts?|developer|extensions?|plug-?ins?|add-?(ins?|ons?)|move|rename|new\s+window)\b")
            .expect("pattern")
    });
    if !enabled {
        return Verdict::No("This entry is switched off at the moment.".into());
    }
    let low = path.to_lowercase();
    if CLOSED_PART.iter().any(|p| low.contains(p)) {
        return Verdict::No("This entry leads to something that stays closed for Pilot.".into());
    }
    if let Some(m) = REACHES.find(path) {
        return Verdict::Ask(format!(
            "“{}” reaches further than this window.",
            m.as_str()
        ));
    }
    hard(&Node {
        name: path.into(),
        ..Default::default()
    })
    .map_or(Verdict::Go, Verdict::Ask)
}
/// A place that a model guessed from a picture. What the engine knows about that place can only forbid it.
pub fn at(under: Option<&Node>) -> Verdict {
    if let Some(n) = under
        && let Verdict::No(why) = press(n)
        && !n.reads()
    {
        return Verdict::No(why);
    }
    ask("Pilot guesses this place from a picture, so nobody can check what is there.")
}
/// Text for whatever has the cursor, in an app that does not say what that is.
pub fn here(text: &str) -> Verdict {
    let any = Node {
        role: "text field".into(),
        name: "the cursor".into(),
        enabled: true,
        ..Default::default()
    };
    match write(&any, text, false) {
        Verdict::No(why) => Verdict::No(why),
        _ => ask("This app does not say where the cursor is. It could be a password field."),
    }
}
/// Words that the person asked Pilot to keep. They go to the model with each request, so they hold nothing secret.
pub fn keep(text: &str) -> Result<String, String> {
    let found = guard::redact(text).1;
    if let Some(k) = found
        .iter()
        .find(|k| !["mail address", "phone number"].contains(k))
    {
        return Err(format!(
            "This looks like it holds a {k}. Pilot does not keep such things."
        ));
    }
    Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
}
pub fn write(n: &Node, text: &str, replace: bool) -> Verdict {
    if n.password {
        return Verdict::No(
            "Pilot does not write into password fields. The person has to do that.".into(),
        );
    }
    if !n.writes() {
        return Verdict::No("Nothing can be written there.".into());
    }
    if !n.enabled {
        return Verdict::No("This field is switched off at the moment.".into());
    }
    if text.is_empty() || text.chars().count() > 4000 {
        return Verdict::No("The text must have 1 to 4000 characters.".into());
    }
    if text.contains(['\n', '\t']) && !n.long() {
        return Verdict::No(
            "This field has one line. A new line there would be the Enter key.".into(),
        );
    }
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Verdict::No("The text has signs that are not text.".into());
    }
    let found = guard::redact(text).1;
    if let Some(k) = found
        .iter()
        .find(|k| !["mail address", "phone number"].contains(k))
    {
        return Verdict::No(format!(
            "The text looks like it holds a {k}. Pilot does not write such things."
        ));
    }
    if replace && (!n.value.is_empty() || n.long()) {
        return ask("It replaces the text that is in the field now.");
    }
    if n.name.is_empty() && !n.focused {
        return ask("The field has no name, so nobody can tell what it is for.");
    }
    Verdict::Go
}

const KEYS: &[&str] = &[
    "enter",
    "escape",
    "tab",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "page up",
    "page down",
];
/// Letters that may be pressed together with cmd or ctrl: all, bold, copy, find, italic, new, print, save, paste, cut, undo.
const WITH_CMD: &str = "abcfinpsvxz";
/// Reads `cmd+shift+z`, `Ctrl S` or `return`. Keys that are not on the list do not exist for Pilot, such as those that quit, lock
/// or switch apps.
pub fn combo(text: &str) -> Result<Combo, String> {
    let low = text.trim().to_lowercase().replace(['+', '-'], " ");
    let mut c = Combo {
        key: String::new(),
        cmd: false,
        shift: false,
    };
    let mut rest = vec![];
    for w in low.split_whitespace() {
        match w {
            "cmd" | "command" | "ctrl" | "control" | "meta" | "⌘" => c.cmd = true,
            "shift" | "⇧" => c.shift = true,
            "the" | "key" => {}
            "arrow" | "arrowup" | "arrowdown" => rest.push(w.trim_start_matches("arrow")),
            w => rest.push(w),
        }
    }
    let k = rest.join(" ").trim().to_string();
    c.key = match k.as_str() {
        "return" => "enter".into(),
        "esc" => "escape".into(),
        "pageup" => "page up".into(),
        "pagedown" => "page down".into(),
        _ => k,
    };
    let ok = if c.cmd {
        c.key.len() == 1 && WITH_CMD.contains(&c.key) && (!c.shift || c.key == "z")
    } else {
        KEYS.contains(&c.key.as_str())
    };
    if ok {
        Ok(c)
    } else {
        let asked = guard::clip(text.trim(), 40);
        Err(if c.key.chars().count() == 1 && !c.cmd {
            format!(
                "press_key has no single letters or digits. To press a button named “{asked}”, use press with its number. To write, use type_text with the number of a field."
            )
        } else {
            format!(
                "The keys “{asked}” are not on the list of Pilot. There are {}, and cmd with one of these letters: {WITH_CMD}.",
                KEYS.join(", ")
            )
        })
    }
}
pub fn key(c: &Combo) -> Verdict {
    match (c.cmd, c.key.as_str()) {
        (false, "enter") => ask("Enter sends or confirms in many apps."),
        (false, "delete" | "backspace") => {
            ask("It deletes what is selected, and in some apps that is a file or a mail.")
        }
        (true, "v") => {
            ask("It pastes what you copied last, and nobody has looked at what that is.")
        }
        (true, "x") => ask("It takes out what is selected."),
        (true, "p") => ask("It prints."),
        _ => Verdict::Go,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(role: &str, name: &str) -> Node {
        Node {
            role: role.into(),
            name: name.into(),
            enabled: true,
            ..Default::default()
        }
    }
    fn is_risky(v: Verdict) -> bool {
        matches!(v, Verdict::Ask(_))
    }
    fn is_no(v: Verdict) -> bool {
        matches!(v, Verdict::No(_))
    }
    #[test]
    fn dangerous_apps_stay_closed() {
        for a in [
            "Terminal",
            "iTerm2",
            "Windows Terminal",
            "GNOME Terminal",
            "Code",
            "Visual Studio Code",
            "1Password 8",
            "Keychain Access",
            "System Settings",
            "Settings",
            "Eomara AI",
            "Command Prompt",
            "KeePassXC",
            "",
        ] {
            assert!(closed(a, "x").is_some(), "{a}");
        }
        assert!(closed("Google Chrome", "Eomara AI - Google Chrome").is_some());
        for a in [
            "Notes",
            "Mail",
            "TextEdit",
            "Google Chrome",
            "Codeword Game",
        ] {
            assert!(closed(a, "Untitled").is_none(), "{a}");
        }
    }
    #[test]
    fn what_cannot_be_taken_back_always_asks() {
        for b in [
            "Send",
            "Delete note",
            "Buy now",
            "Pay £12.00",
            "OK",
            "Continue",
            "Move to Trash",
            "",
            "Don't Save",
            "Place order",
            "Sign out",
        ] {
            assert!(is_risky(press(&n("button", b))), "{b}");
        }
        for b in ["Save", "New note", "Bold", "Search", "Sender list"] {
            assert_eq!(press(&n("button", b)), Verdict::Go, "{b}");
        }
        let d = Node {
            dialog: true,
            ..n("button", "Keep both")
        };
        assert!(is_risky(press(&d)));
        assert!(is_no(press(&n("text", "Read me"))));
        let c = Node {
            hint: "Clear display".into(),
            ..n("button", "C")
        };
        assert!(is_risky(press(&c)), "what the app says about it counts too");
    }
    #[test]
    fn secrets_are_never_written() {
        let f = n("text field", "Search");
        let p = Node {
            password: true,
            ..n("text field", "Password")
        };
        assert!(is_no(write(&p, "x", false)) && is_no(press(&p)));
        assert!(is_no(write(&f, "4111 1111 1111 1111", false)));
        assert!(is_no(write(
            &f,
            "ghp_abcdefghijklmnopqrstuvwxyz0123",
            false
        )));
        assert!(is_no(write(&f, "one\ntwo", false)));
        assert!(is_no(write(&f, "a\u{1b}[A", false)));
        assert_eq!(
            write(&n("text area", "Note"), "one\ntwo", false),
            Verdict::Go
        );
        assert_eq!(write(&f, "ann@example.org", false), Verdict::Go);
        let full = Node {
            value: "old".into(),
            ..f
        };
        assert!(is_risky(write(&full, "new", true)));
        assert_eq!(write(&full, "new", false), Verdict::Go);
        let area = Node {
            role: "text area".into(),
            name: "Document".into(),
            enabled: true,
            ..Default::default()
        };
        assert!(is_risky(write(&area, "new", true)));
        assert!(closed("Git Bash", "").is_some());
        assert!(closed("PuTTY", "").is_some());
        assert!(is_risky(press(&Node {
            role: "button".into(),
            name: "Logout".into(),
            enabled: true,
            ..Default::default()
        })));
        assert!(is_risky(press(&Node {
            role: "button".into(),
            name: "Shutdown".into(),
            enabled: true,
            ..Default::default()
        })));
    }
    #[test]
    fn clicks_drags_and_menus_have_the_rules_of_a_press() {
        let row = n("row", "Budget");
        assert_eq!(click(&row, Click::Double, "Numbers"), Verdict::Go);
        assert!(is_risky(click(&row, Click::Double, "Finder")));
        assert!(is_risky(click(&n("button", "Send"), Click::Double, "Mail")));
        assert_eq!(
            click(&n("row", "Delete me"), Click::Right, "Numbers"),
            Verdict::Go,
            "it only opens a menu"
        );
        let secret = Node {
            password: true,
            ..n("text field", "Password")
        };
        for how in [Click::Double, Click::Right] {
            assert!(is_no(click(&secret, how, "Mail")));
        }
        assert_eq!(drag(&row, &n("cell", "Friday"), "Calendar"), Verdict::Go);
        assert!(is_risky(drag(&row, &n("list item", "Trash"), "Mail")));
        assert!(is_risky(drag(&row, &n("list item", "Work"), "Finder")));
        assert!(is_no(drag(&row, &secret, "Mail")));
        assert_eq!(menu("File > Save", true), Verdict::Go);
        assert!(is_no(menu("File > Save", false)));
        for e in [
            "Edit > Delete all",
            "File > Close",
            "Delete > This one",
            "Tools > Macros > Report",
        ] {
            assert!(is_risky(menu(e, true)), "{e}");
        }
        assert!(is_no(menu("Shell > New Terminal", true)));
    }
    #[test]
    fn a_guessed_place_always_asks() {
        assert!(is_risky(at(None)));
        assert!(is_risky(at(Some(&n("button", "Save")))));
        let secret = Node {
            password: true,
            ..n("text field", "Password")
        };
        assert!(is_no(at(Some(&secret))));
        assert!(is_risky(here("hello")));
        assert!(is_no(here("4111 1111 1111 1111")) && is_no(here("one\ntwo")));
        assert!(keep("my card is 4111 1111 1111 1111").is_err());
        assert_eq!(keep(" I  like tea ").unwrap(), "I like tea");
    }
    #[test]
    fn only_known_keys_exist() {
        for bad in [
            "cmd+q",
            "cmd+w",
            "cmd+tab",
            "ctrl+alt+delete",
            "cmd+space",
            "space",
            "f4",
            "alt+f4",
            "cmd+shift+s",
            "cmd+l",
            "a",
            "cmd+enter",
            "",
        ] {
            assert!(combo(bad).is_err(), "{bad}");
        }
        assert_eq!(
            combo("Command + S").unwrap(),
            Combo {
                key: "s".into(),
                cmd: true,
                shift: false
            }
        );
        assert_eq!(combo("Return").unwrap().key, "enter");
        assert_eq!(combo("arrow down").unwrap().key, "down");
        assert!(is_risky(key(&combo("enter").unwrap())));
        assert!(is_risky(key(&combo("cmd+v").unwrap())));
        assert_eq!(key(&combo("cmd+s").unwrap()), Verdict::Go);
    }
    #[test]
    fn hyphenated_editors_variants_and_encoded_secrets_are_blocked() {
        for app in [
            "Code-OSS",
            "Visual-Studio-Code",
            "Code - Insiders",
            "Sublime-Text",
            "System-Settings",
            "Xcode-beta",
            "Zed Preview",
            "Cursor Nightly",
            "pwsh.exe",
            "CLion",
            "RustRover",
            "NordPass",
            "Strongbox",
        ] {
            assert!(closed(app, "").is_some(), "expected {app} to stay closed");
        }
        assert!(is_no(site(
            "https://example.com/?m=ann%40example.org",
            "open example.com"
        )));
        assert!(is_no(site(
            "https://example.com/?d=postgres%3A%2F%2Fu%3Ap%40h%2Fdb",
            "open example.com"
        )));
    }
}
