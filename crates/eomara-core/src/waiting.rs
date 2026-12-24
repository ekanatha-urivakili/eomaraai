//! Sign-ins at other services (OAuth) that are under way. A person can have several, for example in two tabs.
use crate::keys::same;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// So many sign-ins of one person can wait. One more takes the place of the oldest.
const MOST: usize = 10;
const TIME: Duration = Duration::from_secs(600);

struct One<T> {
    user: String,
    state: String,
    until: Instant,
    what: T,
}
/// The oldest is first.
pub struct Waiting<T>(Mutex<Vec<One<T>>>);
impl<T> Default for Waiting<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}
impl<T> Waiting<T> {
    /// The state is a secret that only the browser of this person gets back from the service.
    pub fn add(&self, user: &str, state: String, what: T) {
        self.add_for(TIME, user, state, what);
    }
    fn add_for(&self, time: Duration, user: &str, state: String, what: T) {
        let mut all = self.0.lock().unwrap();
        all.retain(|x| x.until > Instant::now());
        if all.iter().filter(|x| x.user == user).count() >= MOST
            && let Some(oldest) = all.iter().position(|x| x.user == user)
        {
            all.remove(oldest);
        }
        all.push(One {
            user: user.into(),
            state,
            until: Instant::now() + time,
            what,
        });
    }
    /// Takes out the sign-in of this person with this state, so that it works once. One that does not fit stays.
    pub fn take(&self, user: &str, state: &str, fits: impl Fn(&T) -> bool) -> Option<T> {
        let mut all = self.0.lock().unwrap();
        let at = all.iter().position(|x| {
            x.user == user && x.until > Instant::now() && same(&x.state, state) && fits(&x.what)
        })?;
        Some(all.remove(at).what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_waiting_sign_in_is_for_one_person_one_service_and_a_short_time() {
        let all = Waiting::default();
        let add = |user: &str, state: &str| all.add(user, state.into(), "here");
        let take = |user: &str, state: &str| all.take(user, state, |_| true).is_some();
        all.add_for(Duration::ZERO, "a", "late".into(), "here");
        assert!(!take("a", "late"));
        add("a", "s1");
        assert!(!take("b", "s1"));
        assert!(!take("a", "s2"));
        assert!(!take("a", ""));
        assert!(all.take("a", "s1", |x| *x == "elsewhere").is_none());
        // None of these used it up.
        assert_eq!(all.take("a", "s1", |x| *x == "here"), Some("here"));
        assert!(!take("a", "s1"));
        // Many sign-ins of one person push out only their own.
        add("b", "other");
        for i in 0..=MOST {
            add("a", &format!("n{i}"));
        }
        assert_eq!(all.0.lock().unwrap().len(), MOST + 1);
        assert!(!take("a", "n0"));
        assert!(take("a", "n1"));
        assert!(take("b", "other"));
    }
}
