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

/// Password managers and credential vaults stay closed in every mode (RR-15, SR-21).
const ALWAYS_CLOSED: &[&str] = &["passwords"];
const ALWAYS_CLOSED_PART: &[&str] = &[
    "eomara",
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
    "authenticator",
];
/// High-privilege system and developer apps. Closed by default; unlocked when the owner opts into Full Control (LR-26).
const SENSITIVE: &[&str] = &[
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
/// These are sensitive wherever they stand in a name.
const SENSITIVE_PART: &[&str] = &[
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
];
/// Whether this app is a sensitive system/developer app that requires opt-in Full Control (LR-26, LR-27).
pub fn sensitive(app: &str) -> bool {
    let a = plain(app);
    !a.is_empty()
        && (SENSITIVE.contains(&a.as_str()) || SENSITIVE_PART.iter().any(|p| a.contains(p)))
}
/// Why this app stays closed, if it does. Default mode (`full_control = false`).
pub fn closed(app: &str, window: &str) -> Option<String> {
    closed_for(app, window, false)
}
/// Why this app stays closed, taking into account whether the owner opted into Full Control (LR-26, SR-21).
pub fn closed_for(app: &str, window: &str, full_control: bool) -> Option<String> {
    let (a, w) = (plain(app), window.to_lowercase());
    if w.contains("eomara ai") || a.contains("eomara") {
        return Some("This is the window of Eomara AI itself. Pilot never uses it, so that it cannot answer its own questions. Open the app that you need with open_app.".into());
    }
    if a.is_empty() {
        return Some(
            "This window does not say which app it belongs to, so it stays closed.".into(),
        );
    }
    if ALWAYS_CLOSED.contains(&a.as_str()) || ALWAYS_CLOSED_PART.iter().any(|p| a.contains(p)) {
        return Some(format!(
            "{app} stays closed for Pilot in every mode because it holds passwords or secrets."
        ));
    }
    // `eomara chat` answers questions with one key, so a terminal that shows it is a window of this app too.
    static OURS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(^|[^\w-])eomara($|[^\w-])").expect("pattern"));
    if sensitive(app) && OURS.is_match(&w) {
        return Some("Eomara AI runs in this window. Pilot never uses it, so that it cannot answer its own questions.".into());
    }
    if !full_control && sensitive(app) {
        return Some(format!(
            "{app} stays closed for Pilot by default: it could change the computer. Turn on Full Control in Pilot settings to work inside it."
        ));
    }
    None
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
/// An entry of a menu, by its whole path. Default mode (`full_control = false`).
pub fn menu(path: &str, enabled: bool) -> Verdict {
    menu_for(path, enabled, false)
}
/// An entry of a menu, taking Full Control mode into account (LR-26, LR-27).
pub fn menu_for(path: &str, enabled: bool, full_control: bool) -> Verdict {
    static REACHES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(macros?|scripts?|developer|extensions?|plug-?ins?|add-?(ins?|ons?)|move|rename|new\s+window)\b")
            .expect("pattern")
    });
    if !enabled {
        return Verdict::No("This entry is switched off at the moment.".into());
    }
    let low = path.to_lowercase();
    if ALWAYS_CLOSED_PART.iter().any(|p| low.contains(p)) {
        return Verdict::No("This entry leads to something that stays closed for Pilot.".into());
    }
    if SENSITIVE_PART.iter().any(|p| low.contains(p)) {
        return if full_control {
            Verdict::Ask("This entry opens a sensitive system or developer tool.".into())
        } else {
            Verdict::No("This entry leads to something that stays closed for Pilot.".into())
        };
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
/// Punctuation keys permitted with a modifier in Full Control mode (LR-28).
const FULL_PUNCT: &str = "[]/,.-=`;'\\";
/// Reads `cmd+shift+z`, `Ctrl S` or `return`. Default mode (`full_control = false`).
pub fn combo(text: &str) -> Result<Combo, String> {
    combo_for(text, false)
}
/// Reads a key combination. When `full_control` is true, allows standard app shortcuts, `space`, and `f1`–`f12`
/// while still hard-refusing OS lock/quit combos (LR-28, SR-21).
pub fn combo_for(text: &str, full_control: bool) -> Result<Combo, String> {
    let low = text.trim().to_lowercase().replace(['+', '-'], " ");
    let mut c = Combo::default();
    let mut rest = vec![];
    for w in low.split_whitespace() {
        match w {
            "cmd" | "command" | "meta" | "⌘" => c.cmd = true,
            "ctrl" | "control" => {
                if full_control {
                    c.ctrl = true;
                } else {
                    c.cmd = true;
                }
            }
            "alt" | "option" | "opt" | "⌥" if full_control => c.alt = true,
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
        "spacebar" => "space".into(),
        _ => k,
    };
    let is_fn = c.key.starts_with('f')
        && c.key.len() >= 2
        && c.key[1..]
            .parse::<u8>()
            .is_ok_and(|n| (1..=12).contains(&n));
    let is_char = c.key.len() == 1
        && c.key.chars().next().is_some_and(|ch| {
            ch.is_ascii_lowercase() || ch.is_ascii_digit() || FULL_PUNCT.contains(ch)
        });
    let has_mod = c.cmd || c.ctrl || c.alt;

    if full_control {
        // Hard-refuse OS lock, force-quit, and quit-app combos even in Full Control (LR-28, SR-21).
        let held = c.cmd || c.ctrl; // outside macOS both are the control key
        let forbidden = (held && c.key == "q")
            || (held && c.alt && matches!(c.key.as_str(), "delete" | "escape"))
            || (c.alt && c.key == "f4");
        if forbidden {
            return Err(format!(
                "The keys “{}” stay blocked even in Full Control mode because they quit apps or lock the computer.",
                guard::clip(text.trim(), 40)
            ));
        }
        let ok = if has_mod {
            is_char || is_fn || c.key == "space" || KEYS.contains(&c.key.as_str())
        } else {
            KEYS.contains(&c.key.as_str()) || c.key == "space" || is_fn
        };
        if ok {
            return Ok(c);
        }
    } else {
        let ok = if c.cmd {
            c.key.len() == 1 && WITH_CMD.contains(&c.key) && (!c.shift || c.key == "z")
        } else {
            KEYS.contains(&c.key.as_str())
        };
        if ok {
            return Ok(c);
        }
    }

    let asked = guard::clip(text.trim(), 40);
    Err(if c.key.chars().count() == 1 && !has_mod {
        format!(
            "press_key has no single letters or digits. To press a button named “{asked}”, use press with its number. To write, use type_text with the number of a field."
        )
    } else if full_control {
        format!("The keys “{asked}” are not recognised by Pilot.")
    } else {
        format!(
            "The keys “{asked}” are not on the list of Pilot. There are {}, and cmd with one of these letters: {WITH_CMD}. Turn on Full Control in Pilot settings for more shortcuts.",
            KEYS.join(", ")
        )
    })
}
/// Shortcuts that only find, move, mark, copy or save. What is not here asks, because the same keys send a mail in one app and run
/// a command in another.
fn harmless(c: &Combo) -> bool {
    let k = c.key.as_str();
    let arrow = matches!(k, "left" | "right");
    match (c.cmd || c.ctrl, c.alt) {
        (false, false) => {
            KEYS.contains(&k) || (k.len() > 1 && k.starts_with('f')) // enter and delete have asked before
        }
        (true, false) if c.shift => matches!(k, "z" | "p" | "t" | "tab"),
        (true, false) => {
            arrow
                || (c.ctrl && k == "tab")
                || (k.len() == 1 && ("abcfinsz".contains(k) || "ltg[],=0123456789".contains(k)))
        }
        (false, true) => arrow && !c.shift,
        (true, true) => false,
    }
}
/// `focus` is what has the cursor, as the engine saw it.
fn key(c: &Combo, focus: Option<&Node>) -> Verdict {
    // Outside macOS both are the control key, so a rule for one is a rule for the other.
    let held = c.cmd || c.ctrl;
    match c.key.as_str() {
        "enter" if held => ask("This shortcut submits or sends in many apps."),
        "enter" => ask("Enter sends or confirms in many apps."),
        "delete" | "backspace" => {
            ask("It deletes what is selected, and in some apps that is a file or a mail.")
        }
        "space" if !held && !c.alt => match focus {
            Some(n) if n.password => Verdict::No("Pilot does not touch password fields.".into()),
            Some(n) if n.writes() => Verdict::Go,
            Some(n) => match press(n) {
                Verdict::Go => Verdict::Go,
                Verdict::Ask(why) => Verdict::Ask(why),
                _ => ask("Space presses what has the cursor, and nobody knows what that is."),
            },
            None => {
                ask("Space presses what has the cursor, and this app does not say what that is.")
            }
        },
        "v" if held => {
            ask("It pastes what you copied last, and nobody has looked at what that is.")
        }
        "x" if held => ask("It takes out what is selected."),
        "p" if held && !c.shift => ask("It prints."),
        "w" if held => ask("It closes the current tab or window."),
        "c" | "d" | "z" if c.ctrl => ask("It interrupts, ends, or suspends the running process."),
        _ if harmless(c) => Verdict::Go,
        _ => ask("Pilot does not know what this shortcut does here."),
    }
}
/// A key in an app, by what has the cursor there.
pub fn key_in(c: &Combo, app: &str, focus: Option<&Node>) -> Verdict {
    let turns = focus.is_some_and(|n| {
        matches!(
            n.role.as_str(),
            "slider" | "spin button" | "radio button" | "combo box"
        )
    });
    let moves = !(c.cmd || c.ctrl || c.alt)
        && match c.key.as_str() {
            "escape" | "tab" => true,
            "up" | "down" | "left" | "right" | "home" | "end" | "page up" | "page down" => !turns,
            _ => false,
        };
    with_care(app, moves, key(c, focus))
}
/// A terminal, an editor or the system settings can change the whole computer, and their elements do not say so: a switch is only
/// called “Firewall”, and one letter can answer a program. So each step there needs a press, unless it only looks or moves (SR-22).
pub fn with_care(app: &str, moves: bool, v: Verdict) -> Verdict {
    match v {
        Verdict::Go | Verdict::Say(_) if !moves && sensitive(app) => Verdict::Ask(format!(
            "{app} can change the whole computer, so each step there that changes something needs your press."
        )),
        v => v,
    }
}
/// Whether a click only chooses what is shown, or opens a menu whose entries ask again.
pub fn moves_only(n: &Node, how: Click) -> bool {
    how == Click::Right
        || n.writes()
        || (how == Click::One
            && matches!(
                n.role.as_str(),
                "tab" | "list item" | "tree item" | "row" | "cell"
            ))
}
/// Why a text with several lines cannot go there: in a terminal, each new line is Enter, and one yes would run them all.
pub fn one_line(app: &str, n: &Node, text: &str) -> Option<String> {
    static SHELL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)terminal|console|shell|\b(zsh|bash|fish|pwsh|cmd|tty)\b").expect("pattern")
    });
    const EDITS: &[&str] = &[
        "code", "studio", "cursor", "xcode", "zed", "sublime", "windsurf",
    ];
    let a = plain(app);
    let edits = EDITS.iter().any(|e| a.contains(e));
    (text.contains(['\n', '\r', '\t'])
        && sensitive(app)
        && (!edits || SHELL.is_match(&n.name) || SHELL.is_match(&n.hint)))
    .then(|| "Here a new line would be the Enter key, and run what stands before it. Write one line at a time.".into())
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
                ..Default::default()
            }
        );
        assert_eq!(combo("Return").unwrap().key, "enter");
        assert_eq!(combo("arrow down").unwrap().key, "down");
        assert!(is_risky(key_in(&combo("enter").unwrap(), "Notes", None)));
        assert!(is_risky(key_in(&combo("cmd+v").unwrap(), "Notes", None)));
        assert_eq!(key_in(&combo("cmd+s").unwrap(), "Notes", None), Verdict::Go);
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
    #[test]
    fn full_control_unlocks_sensitive_apps_and_shortcuts_with_core_rails() {
        // Sensitive apps are blocked by default, unlocked in Full Control, and flagged as sensitive (LR-26, LR-27).
        for app in [
            "Terminal",
            "Visual Studio Code",
            "Cursor",
            "System Settings",
            "Activity Monitor",
        ] {
            assert!(
                closed_for(app, "Main", false).is_some(),
                "default blocks {app}"
            );
            assert!(
                closed_for(app, "Main", true).is_none(),
                "full control allows {app}"
            );
            assert!(sensitive(app), "expected {app} to be sensitive");
        }
        // Eomara AI and password managers stay hard-blocked even in Full Control (RR-15, SR-21).
        for app in [
            "Eomara AI",
            "1Password 8",
            "Bitwarden",
            "Keychain Access",
            "Passwords",
            "KeePassXC",
            "",
        ] {
            assert!(
                closed_for(app, "Main", true).is_some(),
                "full control must still block {app}"
            );
        }
        assert!(closed_for("Google Chrome", "Eomara AI - Google Chrome", true).is_some());

        // Menu entries leading to terminals ask in Full Control; password manager menus stay refused.
        assert!(is_no(menu_for("Shell > New Terminal", true, false)));
        assert!(is_risky(menu_for("Shell > New Terminal", true, true)));
        assert!(is_no(menu_for("Tools > 1Password", true, true)));

        // Expanded shortcuts in Full Control (LR-28, SR-21, SR-22).
        for allowed in ["cmd+l", "cmd+t", "space", "f5", "cmd+shift+p", "alt+left"] {
            assert!(
                combo_for(allowed, false).is_err(),
                "default blocks {allowed}"
            );
            let c = combo_for(allowed, true).unwrap_or_else(|e| panic!("{allowed}: {e}"));
            // Space presses what has the cursor, so here it is a field for text.
            let field = spot("text area", "Note");
            assert_eq!(
                key_in(&c, "Notes", Some(&field)),
                Verdict::Go,
                "{allowed} should be Go"
            );
        }
        for risky_combo in ["cmd+w", "cmd+enter", "ctrl+c", "ctrl+d", "ctrl+z"] {
            let c = combo_for(risky_combo, true).unwrap_or_else(|e| panic!("{risky_combo}: {e}"));
            assert!(
                is_risky(key_in(&c, "Notes", None)),
                "{risky_combo} must ask"
            );
        }
        for always_bad in [
            "cmd+q",
            "cmd+ctrl+q",
            "ctrl+alt+delete",
            "cmd+alt+escape",
            "alt+f4",
        ] {
            assert!(
                combo_for(always_bad, true).is_err(),
                "full control must still refuse {always_bad}"
            );
        }
    }
    fn spot(role: &str, name: &str) -> Node {
        Node {
            role: role.into(),
            name: name.into(),
            enabled: true,
            focused: true,
            ..Default::default()
        }
    }
    fn full(keys: &str, app: &str, focus: Option<&Node>) -> Verdict {
        key_in(
            &combo_for(keys, true).unwrap_or_else(|e| panic!("{keys}: {e}")),
            app,
            focus,
        )
    }
    #[test]
    fn a_shortcut_that_nobody_knows_to_be_harmless_asks() {
        // These are Enter, paste or “run” in a terminal, or send a mail, under another name.
        for k in [
            "ctrl+j",
            "ctrl+m",
            "ctrl+o",
            "ctrl+v",
            "ctrl+x",
            "ctrl+w",
            "ctrl+y",
            "ctrl+h",
            "alt+enter",
            "shift+enter",
            "cmd+shift+d",
            "cmd+shift+enter",
            "cmd+space",
            "cmd+tab",
            "cmd+o",
            "cmd+down",
            "alt+d",
        ] {
            assert!(is_risky(full(k, "Notes", None)), "{k}");
        }
        for k in [
            "cmd+l",
            "cmd+t",
            "f5",
            "cmd+shift+p",
            "alt+left",
            "cmd+1",
            "cmd+shift+z",
            "ctrl+tab",
            "tab",
            "page down",
        ] {
            assert_eq!(full(k, "Notes", None), Verdict::Go, "{k}");
        }
        // Outside macOS, cmd is the control key, so both names are refused.
        for k in ["ctrl+q", "cmd+alt+delete", "ctrl+alt+escape"] {
            assert!(combo_for(k, true).is_err(), "{k}");
        }
    }
    #[test]
    fn space_has_the_rules_of_a_press_on_what_has_the_cursor() {
        let at = |n: &Node| full("space", "Notes", Some(n));
        assert!(is_risky(at(&spot("button", "Delete note"))));
        assert!(is_risky(at(&spot("button", ""))));
        assert_eq!(at(&spot("text area", "Note")), Verdict::Go);
        assert_eq!(at(&spot("button", "Reload")), Verdict::Go);
        assert!(
            is_risky(full("space", "Notes", None)),
            "nobody knows what it would press"
        );
        let secret = Node {
            password: true,
            ..spot("text field", "Password")
        };
        assert!(is_no(at(&secret)));
    }
    #[test]
    fn in_a_sensitive_app_everything_but_looking_and_moving_needs_a_press() {
        for k in ["cmd+s", "cmd+t", "f5", "space", "ctrl+a", "enter"] {
            assert!(is_risky(full(k, "Terminal", None)), "{k}");
        }
        for k in ["up", "tab", "escape", "page down"] {
            assert_eq!(full(k, "Terminal", None), Verdict::Go, "{k}");
        }
        assert!(
            is_risky(full(
                "right",
                "System Settings",
                Some(&spot("slider", "Volume"))
            )),
            "an arrow moves a slider"
        );
        let text = spot("text area", "shell");
        let write_in = |app: &str, t: &str| with_care(app, false, write(&text, t, false));
        assert!(is_risky(write_in("Terminal", "y")));
        assert!(is_risky(write_in("Visual Studio Code", "let x = 1;")));
        assert_eq!(write_in("Notes", "y"), Verdict::Go);
        // A new line would be Enter, and one yes would run many commands.
        assert!(one_line("Terminal", &text, "ls\nrm x").is_some());
        assert!(
            one_line(
                "Visual Studio Code",
                &spot("text field", "Terminal 1, zsh"),
                "a\nb"
            )
            .is_some()
        );
        assert!(one_line("Notes", &text, "a\nb").is_none());
        // A switch says only what it is about, such as “Firewall”.
        let flip = |n: &Node| with_care("System Settings", moves_only(n, Click::One), press(n));
        assert!(is_risky(flip(&spot("switch", "Firewall"))));
        assert!(is_risky(flip(&spot("button", "Details"))));
        assert_eq!(flip(&spot("list item", "Network")), Verdict::Go);
    }
    #[test]
    fn a_terminal_that_shows_eomara_stays_closed_in_every_mode() {
        for w in [
            "eomaraai \u{2014} eomara chat \u{2014} 80x24",
            "eomara",
            "zsh: eomara tui",
        ] {
            assert!(closed_for("Terminal", w, true).is_some(), "{w}");
        }
        for w in ["eomaraai \u{2014} -zsh", "lib.rs \u{2014} eomara-core"] {
            assert!(closed_for("Terminal", w, true).is_none(), "{w}");
        }
    }
}
