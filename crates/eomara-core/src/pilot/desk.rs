//! The computer as Pilot sees it: windows as lists of named elements, never as a picture. This side only looks and acts.
//! What is allowed is decided in `rules.rs`.
use super::said;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
use xa11y::{
    App, AppExt, CaptureOptions, Element, Error, Key, Role, ScrollDelta, Toggled,
    input::{ClickOptions, ClickTarget, MouseButton, Point},
};

/// Where something is on the screen, in the points that the system counts in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Place {
    pub fn middle(&self) -> (i32, i32) {
        (
            self.x.saturating_add(self.w / 2),
            self.y.saturating_add(self.h / 2),
        )
    }
    pub fn holds(&self, x: i32, y: i32) -> bool {
        x >= self.x
            && y >= self.y
            && x < self.x.saturating_add(self.w)
            && y < self.y.saturating_add(self.h)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Click {
    #[default]
    One,
    Double,
    Right,
}
/// An entry of the menus of an app, such as `File > Save`.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: String,
    pub enabled: bool,
}
/// A picture of one window. It is taken only when the owner switched that on.
#[derive(Clone, Debug, Default)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// The part of the screen that it shows.
    pub place: Place,
}
impl Picture {
    /// The place on the screen for a place in the picture, which a model gives in thousandths of its size.
    pub fn at(&self, x: u32, y: u32) -> (i32, i32) {
        let on = |from: i32, size: i32, n: u32| from + (size as i64 * n as i64 / 1000) as i32;
        (
            on(self.place.x, self.place.w, x.min(999)),
            on(self.place.y, self.place.h, y.min(999)),
        )
    }
    /// How different two pictures are around a place on the screen, from 0 to 255. Another size counts as wholly different.
    pub fn differs(&self, other: &Picture, x: i32, y: i32) -> u32 {
        if (self.w, self.h, self.place) != (other.w, other.h, other.place) || self.place.w < 1 {
            return 255;
        }
        let px = (x - self.place.x) as i64 * self.w as i64 / self.place.w as i64;
        let py = (y - self.place.y) as i64 * self.h as i64 / self.place.h.max(1) as i64;
        let (mut sum, mut n) = (0u64, 0u64);
        for yy in (py - 24).max(0)..(py + 24).min(self.h as i64) {
            for xx in (px - 40).max(0)..(px + 40).min(self.w as i64) {
                let i = ((yy * self.w as i64 + xx) * 4) as usize;
                for c in i..i + 3 {
                    let (a, b) = (self.rgba.get(c), other.rgba.get(c));
                    sum += a.zip(b).map_or(255, |(a, b)| a.abs_diff(*b)) as u64;
                    n += 1;
                }
            }
        }
        sum.checked_div(n).map_or(255, |d| d as u32)
    }
    /// Whether something more than a blinking cursor is different.
    pub fn changed(&self, other: &Picture) -> bool {
        if (self.w, self.h) != (other.w, other.h) {
            return true;
        }
        let far = self
            .rgba
            .chunks(4)
            .zip(other.rgba.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 24))
            .count();
        far * 2000 > self.rgba.len() / 4
    }
    /// The same picture with a cross at a place on the screen, for the person who decides.
    pub fn marked(&self, x: i32, y: i32) -> Picture {
        let mut p = self.clone();
        let px = (x - self.place.x) as i64 * self.w as i64 / self.place.w.max(1) as i64;
        let py = (y - self.place.y) as i64 * self.h as i64 / self.place.h.max(1) as i64;
        for d in -22i64..=22 {
            for t in -2i64..=2 {
                for (xx, yy) in [(px + d, py + t), (px + t, py + d)] {
                    if d.abs() > 5 && (0..self.w as i64).contains(&xx) && yy >= 0 {
                        let i = ((yy * self.w as i64 + xx) * 4) as usize;
                        if let Some(c) = p.rgba.get_mut(i..i + 4) {
                            c.copy_from_slice(&[230, 30, 60, 255]);
                        }
                    }
                }
            }
        }
        p
    }
    pub fn png(&self) -> Did<Vec<u8>> {
        xa11y::Screenshot::new(self.w, self.h, self.rgba.clone(), 1.0)
            .to_png()
            .map_err(|_| "The picture could not be saved.".into())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    /// `button`, `text field` and so on.
    pub role: String,
    pub name: String,
    /// What the app says about it besides the name. A button “C” can be “Clear display”.
    pub hint: String,
    pub value: String,
    pub enabled: bool,
    pub password: bool,
    pub focused: bool,
    pub checked: Option<bool>,
    /// Whether it belongs to a question of the app, where “OK” can mean anything.
    pub dialog: bool,
    /// Where it is on the screen, if the app says so.
    pub place: Option<Place>,
}
impl Node {
    pub fn writes(&self) -> bool {
        matches!(
            self.role.as_str(),
            "text field" | "text area" | "combo box" | "spin button"
        )
    }
    pub fn long(&self) -> bool {
        self.role == "text area"
    }
    /// Text to read, with nothing to press.
    pub fn reads(&self) -> bool {
        matches!(self.role.as_str(), "text" | "heading" | "status")
    }
}
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub app: String,
    pub pid: u32,
    pub window: String,
    pub nodes: Vec<Node>,
    pub place: Option<Place>,
    /// There was more than could be read.
    pub cut: bool,
}
/// A key with the keys that are held, such as `cmd+shift+z` or `ctrl+c`. `cmd` is the control key outside macOS.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Combo {
    pub key: String,
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}
pub type Did<T> = Result<T, String>;

pub trait Desk: Send + Sync {
    /// Why the system does not let us, if it does not.
    fn ready(&self) -> Did<()>;
    /// The window in front, or the front window of an app. Later calls name its elements by their place in the list.
    fn look(&self, pid: Option<u32>) -> Did<Seen>;
    /// The full name of an app that is installed or runs.
    fn find(&self, name: &str) -> Option<String>;
    /// Names that are near, for a person who said it a little differently. Without any, a part of what there is.
    fn like(&self, name: &str) -> Vec<String>;
    fn open(&self, name: &str) -> Did<u32>;
    /// The full name of the browser that somebody named, or of the one that opens links here.
    fn browser(&self, name: Option<&str>) -> Option<String>;
    /// Only starts an app, or hands a website to a browser. Nothing is looked at, so this needs no permission of the system.
    fn launch(&self, name: &str, url: Option<&str>) -> Did<()>;
    /// Opens a website and waits until its window can be looked at.
    fn site(&self, browser: &str, url: &str) -> Did<u32>;
    /// Brings an app to the front, and fails when another one stays there.
    fn front(&self, pid: u32) -> Did<()>;
    fn in_front(&self, pid: u32) -> bool;
    fn press(&self, at: usize) -> Did<()>;
    /// Puts the cursor into a field, and nothing more.
    fn focus(&self, at: usize) -> Did<()>;
    fn write(&self, at: usize, text: &str, replace: bool) -> Did<()>;
    fn key(&self, k: &Combo) -> Did<()>;
    fn scroll(&self, at: Option<usize>, down: bool) -> Did<()>;
    /// A double or a right click with the mouse, in the middle of an element.
    fn click(&self, at: usize, how: Click) -> Did<()>;
    fn drag(&self, from: usize, to: usize) -> Did<()>;
    /// The menus of the app in front, and choosing one of their entries by its whole path.
    fn menus(&self, pid: u32) -> Did<Vec<Entry>>;
    fn choose(&self, pid: u32, path: &str) -> Did<()>;
    /// For apps that tell assistive technology nothing: a picture of the window, a click at a place on the screen, and text for
    /// whatever has the cursor.
    fn picture(&self, pid: u32) -> Did<Picture>;
    fn click_at(&self, x: i32, y: i32) -> Did<()>;
    fn type_here(&self, text: &str) -> Did<()>;
    /// How long ago the person used the mouse or the keyboard, where the system tells.
    fn idle(&self) -> Option<Duration> {
        None
    }
    /// Whether the person holds the Esc key down at this moment.
    fn esc(&self) -> bool {
        false
    }
}

/// A picture of this window. The system gives a part of the screen, so another app that lies on the window would be in it. The window
/// comes to the front first, and when another app is there afterwards, the picture is thrown away.
pub fn shot(d: &dyn Desk, pid: u32, pause: Duration) -> Did<Picture> {
    let there = d.in_front(pid);
    d.front(pid)?;
    let mut p = d.picture(pid)?;
    if !there {
        // It may still be on its way, for example from another desktop.
        for _ in 0..8 {
            std::thread::sleep(pause);
            let next = d.picture(pid)?;
            let still = !next.changed(&p);
            p = next;
            if still {
                break;
            }
        }
    }
    if !d.in_front(pid) {
        return Err("Another app came in front of the window, so its picture was not used.".into());
    }
    Ok(p)
}
/// The name without case, ending and signs, to compare what somebody said with what is installed.
pub fn plain(name: &str) -> String {
    let n = name.trim().to_lowercase();
    let n = n
        .strip_suffix(".app")
        .or(n.strip_suffix(".exe"))
        .unwrap_or(&n);
    n.chars()
        .map(|c| match c {
            '-' | '_' | '.' | '/' => ' ',
            _ => c,
        })
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn near_names(name: &str, all: impl IntoIterator<Item = String>) -> Vec<String> {
    let want = plain(name);
    let mut all: Vec<String> = all
        .into_iter()
        .filter(|a| super::rules::closed(a, "").is_none())
        .collect();
    all.sort();
    all.dedup();
    let near = |a: &&String| {
        let a = plain(a);
        a.contains(&want) || want.split(' ').any(|w| w.len() > 3 && a.contains(w))
    };
    let l: Vec<String> = all.iter().filter(near).take(5).cloned().collect();
    if l.is_empty() {
        all.truncate(60);
        return all;
    }
    l
}

/// This computer, through the interface that screen readers use.
#[derive(Default)]
pub struct Real {
    last: Mutex<Vec<Element>>,
}
const NONE: &str = "No window of an app is in front. Open the app that you need with open_app.";
const WAIT: Duration = Duration::from_secs(2);

/// What a Mac app is known not to do when it is asked over accessibility, though it says that it did.
fn by_mouse(r: Role) -> bool {
    cfg!(target_os = "macos") && r == Role::Tab
}
const RECORDING: &str = "Screen & System Audio Recording";
/// Which of its two permissions a Mac still wants for this reason of `ready`: `accessibility` or `pictures`.
pub fn missing(why: &str) -> &'static str {
    if why.contains(RECORDING) {
        "pictures"
    } else {
        "accessibility"
    }
}
/// What to do about a permission of a Mac. From macOS 26 on, the names in a window are hidden without the permission to record the
/// screen. `theirs` says which one is meant. It calls the list of accessibility “Device Control and Data Access” on macOS 27, but
/// System Settings of 27.3 still says “Accessibility”, so that name is not passed on.
fn denied(theirs: &str) -> String {
    let rest = "switch on the app that runs Eomara AI: the desktop app, or the terminal where you started it. If it is not in the list, add it with the plus sign. Then start Eomara AI again. If it is switched on already, the app was updated: take it out of the list with the minus sign, and add it again.";
    if theirs.contains(RECORDING) {
        return format!(
            "macOS wants a second permission before Pilot can read the names in a window. Open System Settings, Privacy & Security, {RECORDING}, and {rest} Pilot still takes no pictures, unless you switch that on."
        );
    }
    format!(
        "macOS does not allow it yet. Open System Settings, Privacy & Security, Accessibility, and {rest}"
    )
}
fn told(e: Error) -> String {
    match e {
        Error::SelectorNotMatched { .. } => NONE.into(),
        Error::PermissionDenied { instructions } if cfg!(target_os = "macos") => {
            denied(&instructions)
        }
        Error::PermissionDenied { instructions } => instructions,
        Error::AccessibilityNotEnabled { app, .. } => {
            format!("{app} shows nothing to assistive technology, so it cannot be used this way.")
        }
        Error::ElementStale { .. } => "It is not there any more.".into(),
        Error::ActionNotSupported { .. } => "This element cannot do that.".into(),
        Error::Timeout { .. } => "The app did not answer in time.".into(),
        other => crate::guard::clip(&other.to_string(), 300),
    }
}
fn role(r: Role) -> &'static str {
    match r {
        Role::Button => "button",
        Role::CheckBox => "checkbox",
        Role::RadioButton => "radio button",
        Role::TextField => "text field",
        Role::TextArea => "text area",
        Role::StaticText => "text",
        Role::Heading => "heading",
        Role::Status | Role::Alert => "status",
        Role::ComboBox => "combo box",
        Role::ListItem => "list item",
        Role::MenuItem => "menu item",
        Role::Tab => "tab",
        Role::TableRow => "row",
        Role::TableCell => "cell",
        Role::Slider => "slider",
        Role::Link => "link",
        Role::TreeItem => "tree item",
        Role::Switch => "switch",
        Role::SpinButton => "spin button",
        _ => "",
    }
}
fn one_line(t: &str, most: usize) -> String {
    let t: String = xa11y::strip_bidi(t)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > most {
        format!("{}…", t.chars().take(most).collect::<String>())
    } else {
        t
    }
}
fn windows(app: &App) -> Did<Vec<Element>> {
    let mut l: Vec<Element> = app.windows().map_err(told)?;
    // GTK shows a question as an alert, which counts as no window here. An app can begin with one.
    if (cfg!(target_os = "linux") || l.is_empty())
        && let Ok(all) = app.children()
    {
        l.extend(all.into_iter().filter(|e| e.role == Role::Alert));
    }
    l.retain(|w| w.states.minimized != Some(true));
    let asks = |w: &Element| matches!(w.role, Role::Dialog | Role::Alert);
    // The one that is in use comes first. An open question of the app belongs to what a person sees.
    l.sort_by_key(|w| (!w.states.active, !asks(w)));
    let first = l.first().map(|w| w.role);
    let mut n = 0;
    l.retain(|w| {
        n += 1;
        n == 1 || (asks(w) && first == Some(Role::Window))
    });
    Ok(l)
}
fn place(r: xa11y::Rect) -> Place {
    let size = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    Place {
        x: r.x,
        y: r.y,
        w: size(r.width),
        h: size(r.height),
    }
}
/// The entries below a menu bar with their elements. What belongs to the system and not to the app is left out.
fn entries(bar: &Element) -> Vec<(Entry, Element)> {
    fn below(
        e: &Element,
        path: &str,
        depth: usize,
        until: Instant,
        out: &mut Vec<(Entry, Element)>,
    ) {
        for c in e.children().unwrap_or_default() {
            if out.len() >= 400 || Instant::now() > until {
                return;
            }
            let name = one_line(c.name.as_deref().unwrap_or(""), 80);
            if c.role != Role::MenuItem || name.is_empty() {
                if matches!(c.role, Role::Menu | Role::Group) {
                    below(&c, path, depth, until, out);
                }
                continue;
            }
            if (depth == 0 && matches!(name.as_str(), "Apple" | "")) || name == "Services" {
                continue;
            }
            let p = if path.is_empty() {
                name
            } else {
                format!("{path} > {name}")
            };
            let had = out.len();
            if depth < 3 {
                below(&c, &p, depth + 1, until, out);
            }
            // A menu that only holds others is not an entry of its own.
            if out.len() == had && depth > 0 {
                let entry = Entry {
                    path: p,
                    enabled: c.states.enabled,
                };
                out.push((entry, c));
            }
        }
    }
    let mut out = vec![];
    below(
        bar,
        "",
        0,
        Instant::now() + Duration::from_secs(5),
        &mut out,
    );
    out
}
impl Real {
    #[cfg(target_os = "macos")]
    fn menu_bar(&self, pid: u32) -> Did<Element> {
        if !self.in_front(pid) {
            return Err("Another window came to the front. Look again.".into());
        }
        use xa11y::ShellSurfaceExt;
        xa11y::ShellSurface::by_kind(xa11y::ShellSurfaceKind::MenuBar, WAIT)
            .map(|s| s.as_element())
            .map_err(|_| "This app has no menus.".into())
    }
    #[cfg(not(target_os = "macos"))]
    fn menu_bar(&self, pid: u32) -> Did<Element> {
        let app = App::by_pid(pid, WAIT).map_err(told)?;
        let o = CaptureOptions::new()
            .max_nodes(400)
            .max_depth(8)
            .timeout(WAIT);
        windows(&app)?
            .iter()
            .filter_map(|w| w.capture(&o).ok())
            .flat_map(|c| c.nodes)
            .find(|n| n.element.role == Role::MenuBar)
            .map(|n| n.element.clone())
            .ok_or_else(|| "This app has no menus.".into())
    }
    fn at(&self, i: usize) -> Did<Element> {
        self.last
            .lock()
            .unwrap()
            .get(i)
            .cloned()
            .ok_or_else(|| "There is no such element.".into())
    }
}
impl Desk for Real {
    fn ready(&self) -> Did<()> {
        App::list().map(|_| ()).map_err(told)
    }
    fn look(&self, pid: Option<u32>) -> Did<Seen> {
        let app = match pid {
            Some(p) => App::by_pid(p, WAIT),
            None => App::foreground(WAIT),
        }
        .map_err(told)?;
        let mut out = Seen {
            app: one_line(&app.name, 80),
            pid: app.pid.or(pid).unwrap_or(0),
            ..Default::default()
        };
        let mut kept = vec![];
        for (i, w) in windows(&app)?.iter().enumerate() {
            if i == 0 {
                out.place = w.bounds.map(place);
                out.window = one_line(w.name.as_deref().unwrap_or(""), 160);
            }
            let o = CaptureOptions::new()
                .max_nodes(2500)
                .max_depth(60)
                .timeout(Duration::from_secs(5));
            let c = w
                .capture(&o)
                .map_err(|e| crate::guard::clip(&e.to_string(), 300))?;
            let mut dialog = vec![false; c.nodes.len()];
            for n in &c.nodes {
                let e = &n.element;
                let in_dialog = n
                    .parent
                    .and_then(|p| dialog.get(p).copied())
                    .unwrap_or(false)
                    || matches!(e.role, Role::Dialog | Role::Alert)
                    || e.states.modal;
                if let Some(slot) = dialog.get_mut(n.index) {
                    *slot = in_dialog;
                }
                out.cut |= n.children_truncated;
                let r = role(e.role);
                if r.is_empty() || !e.states.visible {
                    continue;
                }
                let value = if e.states.password {
                    ""
                } else {
                    e.value.as_deref().unwrap_or("")
                };
                let mut said = [&e.name, &e.description, &e.placeholder]
                    .into_iter()
                    .flatten()
                    .map(|n| one_line(n, 120))
                    .filter(|n| !n.is_empty());
                let mut name = said.next().unwrap_or_default();
                let hint = said.find(|h| *h != name).unwrap_or_default();
                let mut value = one_line(value, 200);
                if matches!(r, "text" | "heading" | "status") {
                    // Some systems keep what is written there as the name, and others as the value.
                    if name.is_empty() {
                        name = std::mem::take(&mut value);
                    }
                    if name.is_empty() {
                        continue;
                    }
                }
                out.nodes.push(Node {
                    role: r.into(),
                    name,
                    hint,
                    value,
                    enabled: e.states.enabled,
                    password: e.states.password,
                    focused: e.states.focused,
                    checked: e.states.checked.map(|t| t == Toggled::On),
                    dialog: in_dialog,
                    place: e.bounds.map(place),
                });
                kept.push(e.clone());
            }
        }
        *self.last.lock().unwrap() = kept;
        Ok(out)
    }
    fn find(&self, name: &str) -> Option<String> {
        let names: Vec<String> = installed().into_iter().map(|a| a.0).collect();
        said::app(name, &names).or_else(|| {
            let runs = App::list().unwrap_or_default();
            said::app(
                name,
                &runs.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
            )
        })
    }
    fn like(&self, name: &str) -> Vec<String> {
        near_names(name, installed().into_iter().map(|a| a.0))
    }
    fn open(&self, name: &str) -> Did<u32> {
        let want = plain(name);
        let named = |a: &App| plain(&a.name) == want;
        let runs = App::list().map_err(told)?;
        // An app can go on without a window. Starting it again then opens one.
        if let Some(a) = runs.iter().find(|a| named(a))
            && let Some(pid) = a.pid
            && windows(a).is_ok_and(|w| !w.is_empty())
        {
            return self.front(pid).map(|()| pid);
        }
        let before: Vec<u32> = runs.iter().filter_map(|a| a.pid).collect();
        let (_, at) = installed()
            .into_iter()
            .find(|a| plain(&a.0) == want)
            .ok_or("There is no app with this name.")?;
        start(&at)?;
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(12) {
            std::thread::sleep(Duration::from_millis(300));
            let now = App::list().map_err(told)?;
            // Its own name can differ from the name of its file, so a new app in front counts too.
            let found = now.iter().find(|a| named(a)).or_else(|| {
                now.iter()
                    .find(|a| a.is_foreground() && a.pid.is_some_and(|p| !before.contains(&p)))
            });
            if let Some(a) = found
                && let Some(pid) = a.pid
                && windows(a).is_ok_and(|w| !w.is_empty())
            {
                return self.front(pid).map(|()| pid);
            }
        }
        Err("The app was started, but no window of it appeared.".into())
    }
    fn browser(&self, name: Option<&str>) -> Option<String> {
        if let Some(n) = name {
            return self.find(n).filter(|a| said::is_browser(a));
        }
        let all = installed();
        default_browser(&all)
            .filter(|a| said::is_browser(a))
            .or_else(|| all.into_iter().map(|a| a.0).find(|a| said::is_browser(a)))
    }
    fn launch(&self, name: &str, url: Option<&str>) -> Did<()> {
        let want = plain(name);
        let (_, at) = installed()
            .into_iter()
            .find(|a| plain(&a.0) == want)
            .ok_or("There is no app with this name.")?;
        match url {
            Some(u) => start_with(&at, name, u),
            None => start(&at),
        }
    }
    fn site(&self, browser: &str, url: &str) -> Did<u32> {
        self.launch(browser, Some(url))?;
        let want = plain(browser);
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(300));
            // The page of Eomara AI can be in the same window until the new tab is there.
            let ready = |a: &App| {
                windows(a).is_ok_and(|w| {
                    w.first().and_then(|w| w.name.as_deref()).is_some_and(|n| {
                        !n.is_empty() && super::rules::closed(&a.name, n).is_none()
                    })
                })
            };
            if let Ok(a) = App::foreground(Duration::ZERO)
                && plain(&a.name) == want
                && ready(&a)
                && let Some(pid) = a.pid
            {
                std::thread::sleep(Duration::from_secs(1)); // the page needs a moment to say what is on it
                return Ok(pid);
            }
        }
        Err(format!(
            "{browser} got the address, but its window did not come to the front."
        ))
    }
    fn in_front(&self, pid: u32) -> bool {
        App::foreground(Duration::ZERO).is_ok_and(|a| a.pid == Some(pid))
    }
    fn front(&self, pid: u32) -> Did<()> {
        let is = || self.in_front(pid);
        if is() {
            return Ok(());
        }
        let app = App::by_pid(pid, WAIT).map_err(told)?;
        let w = windows(&app)?;
        w.first()
            .ok_or("The app has no open window.")?
            .activate()
            .map_err(told)?;
        let begun = Instant::now();
        while begun.elapsed() < WAIT {
            if is() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("Another app stayed in front. Maybe a menu or a question is open there, which the person has to close.".into())
    }
    fn press(&self, at: usize) -> Did<()> {
        let e = self.at(at)?;
        // GTK apps answer nobody while a dialog is open that was opened over the bus of assistive technology, so there a
        // press is a click in the middle of the element. Under Wayland nobody knows where that is.
        if cfg!(target_os = "linux")
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
            && e.bounds.is_some()
            && xa11y::input_sim().is_ok_and(|i| i.mouse().click(&e).is_ok())
        {
            return Ok(());
        }
        // Firefox says yes to choosing a tab this way, and stays where it is.
        if by_mouse(e.role)
            && e.bounds.is_some()
            && xa11y::input_sim().is_ok_and(|i| i.mouse().click(&e).is_ok())
        {
            return Ok(());
        }
        let first = match e.role {
            Role::ListItem | Role::TreeItem | Role::Tab | Role::RadioButton | Role::TableRow => {
                e.select()
            }
            Role::TextField | Role::TextArea => e.focus(),
            _ => e.press(),
        };
        match first {
            Err(Error::ActionNotSupported { .. }) => match e.role {
                Role::CheckBox | Role::Switch => e.toggle(),
                Role::ComboBox => e.expand(),
                _ => e.press(),
            }
            .map_err(told),
            r => r.map_err(told),
        }
    }
    fn focus(&self, at: usize) -> Did<()> {
        self.at(at)?.focus().map_err(told)
    }
    fn write(&self, at: usize, text: &str, replace: bool) -> Did<()> {
        let e = self.at(at)?;
        if replace || e.value.as_deref().unwrap_or("").is_empty() {
            match e.set_value(text) {
                Err(Error::ActionNotSupported { .. } | Error::TextValueNotSupported) => {}
                r => return r.map_err(told),
            }
        }
        // From here on the text is typed. A new line would be the Enter key, which sends a message in many apps.
        if text.contains(['\n', '\t']) {
            return Err(if replace || e.value.as_deref().unwrap_or("").is_empty() {
                "This field takes no text with several lines."
            } else {
                "Several lines cannot be added to a text that is there already. Add them one by one, or write the whole text with replace."
            }
            .into());
        }
        e.focus().map_err(told)?;
        if replace {
            // What is selected is what the next text takes the place of.
            self.key(&Combo {
                key: "a".into(),
                cmd: true,
                ..Default::default()
            })?;
        }
        match e.type_text(text) {
            Err(Error::ActionNotSupported { .. } | Error::TextValueNotSupported) => {
                xa11y::input_sim()
                    .and_then(|i| i.keyboard().type_text(text))
                    .map_err(told)
            }
            r => r.map_err(told),
        }
    }
    fn key(&self, k: &Combo) -> Did<()> {
        let key = match k.key.as_str() {
            "enter" => Key::Enter,
            "escape" => Key::Escape,
            "tab" => Key::Tab,
            "backspace" => Key::Backspace,
            "delete" => Key::Delete,
            "space" => Key::Space,
            "up" => Key::ArrowUp,
            "down" => Key::ArrowDown,
            "left" => Key::ArrowLeft,
            "right" => Key::ArrowRight,
            "home" => Key::Home,
            "end" => Key::End,
            "page up" => Key::PageUp,
            "page down" => Key::PageDown,
            f if f.starts_with('f') && f.len() >= 2 => match f[1..].parse::<u8>() {
                Ok(n @ 1..=12) => Key::F(n),
                _ => return Err("There is no such key.".into()),
            },
            one => match one.chars().next() {
                Some(c) if one.len() == 1 => Key::Char(c),
                _ => return Err("There is no such key.".into()),
            },
        };
        let mut held = vec![];
        if k.cmd {
            held.push(if cfg!(target_os = "macos") {
                Key::Meta
            } else {
                Key::Ctrl
            });
        }
        if k.ctrl && (cfg!(target_os = "macos") || !k.cmd) {
            held.push(Key::Ctrl);
        }
        if k.alt {
            held.push(Key::Alt);
        }
        if k.shift {
            held.push(Key::Shift);
        }
        xa11y::input_sim()
            .and_then(|i| i.keyboard().chord(key, &held))
            .map_err(told)
    }
    fn scroll(&self, at: Option<usize>, down: bool) -> Did<()> {
        let sim = xa11y::input_sim().map_err(told)?;
        let list = self.last.lock().unwrap().clone();
        let e = match at {
            Some(i) => list.get(i),
            // Without a place, the middle of what can be seen is what a person would scroll.
            None => list
                .iter()
                .filter(|e| e.bounds.is_some())
                .nth(list.iter().filter(|e| e.bounds.is_some()).count() / 2),
        }
        .ok_or("There is nothing to scroll.")?;
        let lines = if down { 8 } else { -8 };
        sim.mouse()
            .scroll(e, ScrollDelta::vertical(lines))
            .map_err(told)
    }
    fn click(&self, at: usize, how: Click) -> Did<()> {
        let e = self.at(at)?;
        let mut o = ClickOptions::default();
        match how {
            Click::Right => o.button = MouseButton::Right,
            Click::Double => o.count = 2,
            Click::One => {}
        }
        xa11y::input_sim()
            .and_then(|i| i.mouse().click_with(ClickTarget::Element(&e), o))
            .map_err(told)
    }
    fn drag(&self, from: usize, to: usize) -> Did<()> {
        let (a, z) = (self.at(from)?, self.at(to)?);
        xa11y::input_sim()
            .and_then(|i| i.mouse().drag(&a, &z))
            .map_err(told)
    }
    fn menus(&self, pid: u32) -> Did<Vec<Entry>> {
        Ok(entries(&self.menu_bar(pid)?)
            .into_iter()
            .map(|e| e.0)
            .collect())
    }
    fn choose(&self, pid: u32, path: &str) -> Did<()> {
        let (entry, e) = entries(&self.menu_bar(pid)?)
            .into_iter()
            .find(|e| e.0.path == path)
            .ok_or("This entry is not in the menus any more.")?;
        if !entry.enabled {
            return Err("This entry is switched off at the moment.".into());
        }
        if !self.in_front(pid) {
            return Err("Another window came to the front. Look again.".into());
        }
        e.press().map_err(told)
    }
    fn picture(&self, pid: u32) -> Did<Picture> {
        let app = App::by_pid(pid, WAIT).map_err(told)?;
        let w = windows(&app)?;
        let at = w
            .first()
            .and_then(|w| w.bounds)
            .ok_or("The app has no open window.")?;
        let shot = xa11y::screenshot_region(at).map_err(|e| match e {
            Error::PermissionDenied { .. } if cfg!(target_os = "macos") => {
                "macOS does not allow pictures of the screen yet. Open System Settings, Privacy & Security, Screen & System Audio Recording, and switch on the app that runs Eomara AI. Then start Eomara AI again.".to_string()
            }
            e => told(e),
        })?;
        // Enough to read, and small enough for a local model.
        let most = 1280;
        let shot = if shot.width > most {
            let h = (shot.height as u64 * most as u64 / shot.width as u64).max(1) as u32;
            shot.resize(most, h).map_err(told)?
        } else {
            shot
        };
        Ok(Picture {
            w: shot.width,
            h: shot.height,
            rgba: shot.pixels,
            place: place(at),
        })
    }
    fn click_at(&self, x: i32, y: i32) -> Did<()> {
        xa11y::input_sim()
            .and_then(|i| i.mouse().click(Point::new(x, y)))
            .map_err(told)
    }
    fn type_here(&self, text: &str) -> Did<()> {
        xa11y::input_sim()
            .and_then(|i| i.keyboard().type_text(text))
            .map_err(told)
    }
    // Only the hardware counts, not the keys and clicks that Pilot sends itself. This reads no keys that were pressed: it says when
    // something was used last, and whether Esc is down now.
    #[cfg(target_os = "macos")]
    fn idle(&self) -> Option<Duration> {
        use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
        let any = CGEventType(u32::MAX);
        let s =
            CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, any);
        Duration::try_from_secs_f64(s).ok()
    }
    #[cfg(target_os = "macos")]
    fn esc(&self) -> bool {
        use objc2_core_graphics::{CGEventSource, CGEventSourceStateID};
        CGEventSource::key_state(CGEventSourceStateID::HIDSystemState, 53)
    }
}

// ---- the apps of this computer ----
/// The name of each installed app, and what starts it.
#[cfg(target_os = "macos")]
fn installed() -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let mut dirs = vec![
        PathBuf::from("/Applications"),
        "/System/Applications".into(),
        crate::app::home().join("Applications"),
    ];
    let mut depth = 0;
    while depth < 2 {
        let mut next = vec![];
        for d in dirs {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "app") {
                    let name = p.file_stem().unwrap_or_default().to_string_lossy();
                    out.push((name.into_owned(), p));
                } else if e.file_type().is_ok_and(|t| t.is_dir()) {
                    next.push(p);
                }
            }
        }
        dirs = next;
        depth += 1;
    }
    out.push((
        "Finder".into(),
        "/System/Library/CoreServices/Finder.app".into(),
    ));
    out
}
#[cfg(target_os = "macos")]
fn start(at: &std::path::Path) -> Did<()> {
    run(Command::new("/usr/bin/open").arg(at))
}
#[cfg(target_os = "macos")]
fn start_with(at: &std::path::Path, _: &str, url: &str) -> Did<()> {
    run(Command::new("/usr/bin/open").arg("-a").arg(at).arg(url))
}
/// The app that opens links, by its name.
#[cfg(target_os = "macos")]
fn default_browser(_: &[(String, PathBuf)]) -> Option<String> {
    const ASK: &str = "ObjC.import('AppKit'); $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.URLWithString('https://example.org')).path.js";
    let o = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", ASK])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim());
    Some(path.file_stem()?.to_string_lossy().into_owned())
}
#[cfg(windows)]
fn installed() -> Vec<(String, PathBuf)> {
    ["ProgramData", "APPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join("Microsoft/Windows/Start Menu/Programs"))
        .flat_map(|d| ignore::WalkBuilder::new(d).max_depth(Some(4)).build())
        .flatten()
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|x| x == "lnk"))
        .map(|p| {
            let name = p.file_stem().unwrap_or_default().to_string_lossy();
            (name.into_owned(), p)
        })
        .collect()
}
#[cfg(windows)]
fn start(at: &std::path::Path) -> Did<()> {
    // The explorer opens a link of the start menu as a click on it does. It always ends with 1, so its answer says nothing.
    Command::new("explorer.exe")
        .arg(at)
        .stdin(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| "The app could not be started.".into())
}
/// Links of the start menu take no address, so the program itself is started. No shell reads the address.
#[cfg(windows)]
fn start_with(_: &std::path::Path, name: &str, url: &str) -> Did<()> {
    let file = match plain(name).as_str() {
        "google chrome" => r"Google\Chrome\Application\chrome.exe",
        "microsoft edge" => r"Microsoft\Edge\Application\msedge.exe",
        "firefox" | "mozilla firefox" => r"Mozilla Firefox\firefox.exe",
        "brave" => r"BraveSoftware\Brave-Browser\Application\brave.exe",
        "vivaldi" => r"Vivaldi\Application\vivaldi.exe",
        _ => {
            return Err(format!(
                "Pilot cannot give an address to {name} on this system."
            ));
        }
    };
    let program = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join(file))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("The program of {name} was not found."))?;
    Command::new(program)
        .arg(url)
        .stdin(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| "The browser could not be started.".into())
}
#[cfg(windows)]
fn default_browser(_: &[(String, PathBuf)]) -> Option<String> {
    let o = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
            "/v",
            "ProgId",
        ])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let t = String::from_utf8_lossy(&o.stdout).to_lowercase();
    [
        ("chromehtml", "Google Chrome"),
        ("msedge", "Microsoft Edge"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
    ]
    .iter()
    .find(|(id, _)| t.contains(id))
    .map(|(_, n)| n.to_string())
}
#[cfg(not(any(target_os = "macos", windows)))]
fn installed() -> Vec<(String, PathBuf)> {
    let dirs = [
        PathBuf::from("/usr/share/applications"),
        "/usr/local/share/applications".into(),
        "/var/lib/flatpak/exports/share/applications".into(),
        crate::app::home().join(".local/share/applications"),
    ];
    let mut out = vec![];
    for e in dirs
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
    {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "desktop") {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        let main = text.split("\n[").next().unwrap_or("");
        let line = |k: &str| {
            main.lines()
                .find_map(|l| l.strip_prefix(k))
                .map(|v| v.trim().to_string())
        };
        // An app that runs in a terminal is a terminal.
        if line("NoDisplay=").as_deref() == Some("true")
            || line("Terminal=").as_deref() == Some("true")
        {
            continue;
        }
        if let Some(n) = line("Name=") {
            out.push((n, p));
        }
    }
    out
}
#[cfg(not(any(target_os = "macos", windows)))]
fn start(at: &std::path::Path) -> Did<()> {
    begin(at, None)
}
#[cfg(not(any(target_os = "macos", windows)))]
fn start_with(at: &std::path::Path, _: &str, url: &str) -> Did<()> {
    begin(at, Some(url))
}
#[cfg(not(any(target_os = "macos", windows)))]
fn default_browser(all: &[(String, PathBuf)]) -> Option<String> {
    let o = Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let file = String::from_utf8_lossy(&o.stdout).trim().to_string();
    all.iter()
        .find(|a| a.1.file_name().is_some_and(|f| f.to_string_lossy() == file))
        .map(|a| a.0.clone())
}
#[cfg(not(any(target_os = "macos", windows)))]
fn begin(at: &std::path::Path, url: Option<&str>) -> Did<()> {
    let text = std::fs::read_to_string(at).unwrap_or_default();
    let line = text
        .split("\n[")
        .next()
        .and_then(|m| m.lines().find_map(|l| l.strip_prefix("Exec=")))
        .unwrap_or("");
    let words = command_words(line);
    let (program, args) = words
        .split_first()
        .ok_or("The app says no way to start it.")?;
    let mut child = Command::new(program)
        .args(args)
        .args(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The app could not be started.")?;
    // Somebody has to wait for its end, or it stays in the list of processes.
    std::thread::spawn(move || child.wait());
    Ok(())
}
/// The words of an `Exec` line. No shell reads it, and `%U` and the like stand for files that nobody gave.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
fn command_words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut begun) = (vec![], String::new(), false, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                begun = true;
            }
            '\\' if quoted => word.extend(chars.next()),
            '%' if !quoted => {
                if chars.next() == Some('%') {
                    word.push('%');
                }
            }
            c if c.is_whitespace() && !quoted => {
                if begun || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                begun = false;
            }
            c => word.push(c),
        }
    }
    if begun || !word.is_empty() {
        out.push(word);
    }
    out
}
#[cfg(target_os = "macos")]
fn run(c: &mut Command) -> Did<()> {
    let ok = c
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err("The app could not be started.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_permission_that_is_missing_is_the_one_that_is_named() {
        let old =
            denied("Enable Accessibility in System Settings → Privacy & Security → Accessibility");
        assert!(old.contains("Security, Accessibility, and"), "{old}");
        let new = denied(
            "Enable Accessibility in System Settings → Privacy & Security → Device Control and Data Access",
        );
        // System Settings of macOS 27.3 has no list with that name.
        assert!(
            new.contains("Security, Accessibility, and") && !new.contains("Device Control"),
            "{new}"
        );
        assert_eq!(
            (missing(&old), missing(&new)),
            ("accessibility", "accessibility")
        );
        // macOS 26 and later: accessibility is allowed, and the names in windows are still hidden.
        let second = denied(
            "Enable Screen Recording in System Settings → Privacy & Security → Screen & System Audio Recording, then restart this process",
        );
        assert!(
            second.contains("second permission") && !second.contains("Accessibility"),
            "{second}"
        );
        assert_eq!(missing(&second), "pictures");
    }
    #[test]
    fn a_tab_is_clicked_on_a_mac_and_a_button_is_not() {
        assert_eq!(by_mouse(Role::Tab), cfg!(target_os = "macos"));
        assert!(!by_mouse(Role::Button) && !by_mouse(Role::RadioButton));
    }
    #[test]
    fn a_start_entry_is_read_without_a_shell() {
        let w = |l: &str| command_words(l);
        assert_eq!(w("mousepad %U"), ["mousepad"]);
        assert_eq!(
            w(r#""/opt/My App/run" --title="a b" ; rm -rf x"#),
            ["/opt/My App/run", "--title=a b", ";", "rm", "-rf", "x"]
        );
        assert_eq!(w(r#"sh -c "echo \"100%\"""#), ["sh", "-c", "echo \"100%\""]);
        assert!(w("").is_empty());
    }
    #[test]
    fn names_are_compared_as_people_say_them() {
        assert_eq!(plain("TextEdit.app"), plain("textedit"));
        let all = || ["Terminal", "Mail", "Google Chrome"].map(String::from);
        assert_eq!(near_names("chrome browser", all()), ["Google Chrome"]);
        assert_eq!(
            near_names("xyz", all()),
            ["Google Chrome", "Mail"],
            "never a closed one"
        );
    }
}
