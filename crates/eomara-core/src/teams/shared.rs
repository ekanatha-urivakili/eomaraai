//! Things of this computer that exist only once: its ports, the test browser, Docker, and what the person names. Copies of
//! the project do not help there, so commands of teams take turns. Which things a command needs is guessed from names.
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use tokio::sync::Notify;

const PORTS: &str = "a port";
const BROWSER: &str = "the test browser";
const DOCKER: &str = "Docker";
const TESTS: &str = "the tests";

/// Who runs a command.
#[derive(Clone, Default, Debug)]
pub struct Who {
    pub user: String,
    pub team: String,
    /// Empty for the tests of the team as a whole.
    pub card: String,
    pub n: usize,
}
struct Entry {
    id: u64,
    who: Who,
    things: Vec<String>,
}
#[derive(Default)]
struct State {
    next: u64,
    held: Vec<Entry>,
    queue: Vec<Entry>,
}
pub struct Shared {
    state: Mutex<State>,
    bell: Notify,
    /// How many commands of teams may run at once.
    most: usize,
}
impl Default for Shared {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        Self::new(if cores < 8 { 1 } else { 2 })
    }
}
/// The right to run a command. It ends with this value, also when the command is stopped or never began.
pub struct Ticket {
    all: Arc<Shared>,
    id: u64,
}
impl Drop for Ticket {
    fn drop(&mut self) {
        let mut s = self.all.state.lock().unwrap();
        s.held.retain(|e| e.id != self.id);
        s.queue.retain(|e| e.id != self.id);
        drop(s);
        self.all.bell.notify_waiters();
    }
}
fn meet(a: &Entry, b: &Entry) -> bool {
    a.things.iter().any(|t| b.things.contains(t))
}
impl Shared {
    fn new(most: usize) -> Self {
        Self {
            state: Mutex::default(),
            bell: Notify::new(),
            most,
        }
    }
    /// Waits until all things are free at once. Nobody who came later passes with one of the same things, so two commands
    /// can never wait for each other.
    pub async fn take(self: &Arc<Self>, who: Who, things: Vec<String>) -> Ticket {
        let ticket = {
            let mut s = self.state.lock().unwrap();
            s.next += 1;
            let id = s.next;
            s.queue.push(Entry { id, who, things });
            Ticket {
                all: self.clone(),
                id,
            }
        };
        loop {
            let rung = self.bell.notified();
            tokio::pin!(rung);
            rung.as_mut().enable();
            {
                let mut s = self.state.lock().unwrap();
                let at = s.queue.iter().position(|e| e.id == ticket.id);
                let Some(at) = at else { return ticket };
                let me = &s.queue[at];
                if s.held.len() < self.most
                    && !s.held.iter().any(|h| meet(h, me))
                    && !s.queue[..at].iter().any(|q| meet(q, me))
                {
                    let e = s.queue.remove(at);
                    s.held.push(e);
                    return ticket;
                }
            }
            rung.await;
        }
    }
    /// What a task waits for, in words for the person.
    pub fn waits(&self, card: &str) -> Option<String> {
        let s = self.state.lock().unwrap();
        let at = s.queue.iter().position(|e| e.who.card == card)?;
        let me = &s.queue[at];
        let Some(by) = s.held.iter().chain(&s.queue[..at]).find(|e| meet(e, me)) else {
            return Some("Waits until another command has ended".into());
        };
        let thing = by.things.iter().find(|t| me.things.contains(t))?;
        // What others on this computer do is not told.
        let who = if by.who.user != me.who.user {
            "Another task uses it".into()
        } else if by.who.team != me.who.team {
            "Another team uses it".into()
        } else if by.who.card.is_empty() {
            "The team uses it".into()
        } else {
            format!("Task {} uses it", by.who.n)
        };
        Some(format!("Waits for {thing}. {who}"))
    }
}
/// What a command needs. `own` are the things that the person named for the tests.
pub fn things(
    program: &str,
    args: &[String],
    network: bool,
    tests: Option<(&Path, &[String], bool)>,
) -> Vec<String> {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let name = name.to_lowercase();
    let words = format!("{name} {}", args.join(" ").to_lowercase());
    let mut out: Vec<String> = vec![];
    let config = |root: &Path| {
        std::fs::read_dir(root).is_ok_and(|d| {
            d.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.starts_with("playwright.config.") || n.starts_with("cypress.config.")
            })
        })
    };
    let browser = ["playwright", "cypress", "puppeteer", "webdriver"]
        .iter()
        .any(|w| words.contains(w))
        || tests.is_some_and(|(root, ..)| config(root));
    if browser {
        out.push(BROWSER.into());
    }
    if network || browser {
        out.push(PORTS.into());
    }
    if ["docker", "docker-compose", "podman"].contains(&name.trim_end_matches(".exe")) {
        out.push(DOCKER.into());
    }
    if let Some((_, own, one)) = tests {
        out.extend(
            own.iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty()),
        );
        if one {
            out.push(TESTS.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn who(card: &str, n: usize) -> Who {
        Who {
            user: "u".into(),
            team: "t".into(),
            card: card.into(),
            n,
        }
    }
    fn l(t: &[&str]) -> Vec<String> {
        t.iter().map(|t| t.to_string()).collect()
    }
    async fn soon<T>(f: impl Future<Output = T>) -> Option<T> {
        tokio::time::timeout(Duration::from_millis(40), f)
            .await
            .ok()
    }
    #[test]
    fn things_are_guessed_from_names() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let ui = here.join("../../packages/ui");
        assert_eq!(
            things("npx", &l(&["playwright", "test"]), false, None),
            l(&[BROWSER, PORTS])
        );
        assert_eq!(
            things("/usr/bin/docker", &l(&["ps"]), false, None),
            l(&[DOCKER])
        );
        assert_eq!(
            things(
                "cargo",
                &l(&["test"]),
                false,
                Some((here, &l(&["test database"]), true))
            ),
            l(&["test database", TESTS])
        );
        assert_eq!(things("curl", &[], true, None), l(&[PORTS]));
        assert!(things("cargo", &l(&["build"]), false, None).is_empty());
        // `npm test` does not say that it starts a browser, but the project does.
        if std::fs::read_dir(&ui).is_ok_and(|d| {
            d.flatten().any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("playwright.config.")
            })
        }) {
            assert_eq!(
                things("npm", &l(&["test"]), false, Some((&ui, &[], false))),
                l(&[BROWSER, PORTS])
            );
        }
    }
    #[tokio::test]
    async fn commands_wait_for_the_same_thing_and_nobody_passes() {
        let all = Arc::new(Shared::new(3));
        let one = all.take(who("a", 1), l(&["x"])).await;
        let mut two = Box::pin(all.take(who("b", 2), l(&["x", "y"])));
        assert!(soon(&mut two).await.is_none());
        assert_eq!(
            all.waits("b").as_deref(),
            Some("Waits for x. Task 1 uses it")
        );
        // y is free, but the second one came before and needs it as well.
        let mut three = Box::pin(all.take(who("c", 3), l(&["y"])));
        assert!(soon(&mut three).await.is_none());
        assert_eq!(
            all.waits("c").as_deref(),
            Some("Waits for y. Task 2 uses it")
        );
        let other = soon(all.take(who("d", 4), vec![])).await.unwrap();
        // Who gives up waiting stands in nobody's way.
        drop(two);
        let three = soon(three).await.unwrap();
        let mut full = Box::pin(all.take(who("e", 5), vec![]));
        assert!(soon(&mut full).await.is_none());
        assert_eq!(
            all.waits("e").as_deref(),
            Some("Waits until another command has ended")
        );
        drop(one);
        assert!(soon(full).await.is_some());
        drop((other, three));
        assert!(
            all.state.lock().unwrap().held.is_empty() && all.state.lock().unwrap().queue.is_empty()
        );
    }
    #[tokio::test]
    async fn others_on_this_computer_are_not_named() {
        let all = Arc::new(Shared::new(2));
        let _one = all
            .take(
                Who {
                    user: "other".into(),
                    ..who("a", 1)
                },
                l(&["x"]),
            )
            .await;
        let mut two = Box::pin(all.take(who("b", 2), l(&["x"])));
        assert!(soon(&mut two).await.is_none());
        assert_eq!(
            all.waits("b").as_deref(),
            Some("Waits for x. Another task uses it")
        );
    }
}
