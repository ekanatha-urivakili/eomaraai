//! Which task of a team moves next. No database, no clock and no model, so that it can be tried with hundreds of made-up boards.
use std::collections::HashMap;

/// Where a task is. Asking is a task at work that waits for an answer of the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    Proposed,
    Later,
    Todo,
    Working,
    Asking,
    Checking,
    Review,
    Stuck,
    Done,
    Dropped,
}
impl At {
    pub fn read(state: &str) -> Self {
        match state {
            "later" => At::Later,
            "todo" => At::Todo,
            "working" => At::Working,
            "checking" => At::Checking,
            "review" => At::Review,
            "stuck" => At::Stuck,
            "done" => At::Done,
            "dropped" => At::Dropped,
            _ => At::Proposed,
        }
    }
    /// It is over, in one way or the other.
    pub fn closed(self) -> bool {
        matches!(self, At::Done | At::Dropped)
    }
    /// An agent, a check or a question of an agent goes on for it.
    pub fn open(self) -> bool {
        matches!(self, At::Working | At::Asking | At::Checking)
    }
}
/// The model that a task works with. All local ones share one place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Place {
    Local(String),
    Cloud(String),
}
#[derive(Clone, Debug)]
pub struct Card {
    pub at: At,
    /// The tasks it waits for, by their place in the list.
    pub needs: Vec<usize>,
    /// Files and folders that belong to it.
    pub paths: Vec<String>,
    pub place: Place,
    /// How often another task went before it, because its model was loaded.
    pub passed: u32,
    /// It is checked right now.
    pub busy: bool,
}
#[derive(Clone, Default, Debug)]
pub struct Limits {
    /// Whether a task may start at the local model.
    pub local: bool,
    /// Free places for each provider.
    pub cloud: HashMap<String, usize>,
    /// All places, free or not.
    pub places: usize,
    /// The models that Ollama holds in memory.
    pub loaded: Vec<String>,
    /// Tasks that share files do not work at the same time.
    pub strict: bool,
    /// The person chose the order, so nothing goes before its turn.
    pub by_hand: bool,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Move {
    Start(usize),
    /// This one was passed over by the start before.
    Passed(usize),
    Check(usize),
    Finish,
}
/// Tasks that are finished but not yet put together do not pile up: so many may wait for the person beside those at work.
const WAITING: usize = 2;
/// How often a task can be passed over.
const PATIENCE: u32 = 2;

/// Whether two lists of files and folders have something in common.
pub fn overlap(a: &[String], b: &[String]) -> bool {
    a.iter()
        .any(|x| b.iter().any(|y| inside(x, y) || inside(y, x)))
}
/// Whether a path is this one, or lies in it. By parts, so that `src/app` does not hold `src/apple`.
pub fn inside(path: &str, place: &str) -> bool {
    let parts = |t: &str| -> Vec<String> {
        t.split(['/', '\\'])
            .filter(|p| !p.is_empty() && *p != ".")
            .map(str::to_string)
            .collect()
    };
    let (path, place) = (parts(path), parts(place));
    path.len() >= place.len() && path[..place.len()] == place[..]
}
/// All that a task waits for is done.
pub fn may_start(cards: &[Card], i: usize) -> bool {
    cards[i].at == At::Todo
        && cards[i]
            .needs
            .iter()
            .all(|n| cards.get(*n).is_some_and(|c| c.at == At::Done))
}
/// The moves for a team that is at work. The list holds the tasks of this round and those under Later.
pub fn next(cards: &[Card], l: &Limits) -> Vec<Move> {
    // First what is finished: those that others wait for, then in the order of the board.
    let mut done: Vec<usize> = (0..cards.len())
        .filter(|i| cards[*i].at == At::Checking && !cards[*i].busy)
        .collect();
    done.sort_by_key(|i| {
        !cards
            .iter()
            .any(|c| c.at == At::Todo && c.needs.contains(i))
    });
    let mut moves: Vec<Move> = done.into_iter().map(Move::Check).collect();

    let mut now = cards.to_vec();
    let mut free = l.clone();
    loop {
        let open = now.iter().filter(|c| c.at.open()).count();
        if open >= l.places + WAITING {
            break;
        }
        let could = |i: &usize| {
            may_start(&now, *i)
                && match &now[*i].place {
                    Place::Local(_) => free.local,
                    Place::Cloud(p) => free.cloud.get(p).is_some_and(|n| *n > 0),
                }
                && !(l.strict
                    && now
                        .iter()
                        .any(|c| c.at.open() && overlap(&c.paths, &now[*i].paths)))
        };
        let ready: Vec<usize> = (0..now.len()).filter(could).collect();
        let Some(&first) = ready.first() else { break };
        let is_local = |i: &usize| matches!(now[*i].place, Place::Local(_));
        let loaded = |i: &usize| matches!(&now[*i].place, Place::Local(m) if l.loaded.contains(m));
        // A change of the local model costs seconds, so one for the loaded model may go first, but not again and again.
        let mut chosen = first;
        if is_local(&first)
            && !loaded(&first)
            && !l.by_hand
            && now[first].passed < PATIENCE
            && let Some(other) = ready.iter().find(|i| loaded(i))
        {
            chosen = *other;
        }
        moves.push(Move::Start(chosen));
        if chosen != first {
            now[first].passed += 1;
            moves.push(Move::Passed(first));
        }
        now[chosen].at = At::Working;
        match &now[chosen].place {
            Place::Local(_) => free.local = false,
            Place::Cloud(p) => {
                if let Some(n) = free.cloud.get_mut(p) {
                    *n -= 1;
                }
            }
        }
    }
    if moves.is_empty()
        && !cards.is_empty()
        && cards
            .iter()
            .all(|c| c.at.closed() || matches!(c.at, At::Later | At::Proposed))
    {
        moves.push(Move::Finish);
    }
    moves
}
/// The connections that would let tasks wait for each other in a circle.
pub fn circles(needs: &[Vec<usize>]) -> Vec<(usize, usize)> {
    let mut kept: Vec<Vec<usize>> = vec![vec![]; needs.len()];
    let mut bad = vec![];
    for (i, l) in needs.iter().enumerate() {
        for &n in l {
            // Does the needed one wait for this one already, also through others?
            let (mut todo, mut seen) = (vec![n], vec![false; needs.len()]);
            let mut back = n == i || n >= needs.len();
            while let Some(x) = todo.pop() {
                if back || x >= needs.len() || std::mem::replace(&mut seen[x], true) {
                    continue;
                }
                back |= kept[x].contains(&i);
                todo.extend(&kept[x]);
            }
            if back {
                bad.push((i, n));
            } else {
                kept[i].push(n);
            }
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;
    fn card(at: At, needs: &[usize]) -> Card {
        Card {
            at,
            needs: needs.to_vec(),
            paths: vec![],
            place: Place::Cloud("x".into()),
            passed: 0,
            busy: false,
        }
    }
    fn local(model: &str) -> Card {
        Card {
            place: Place::Local(model.into()),
            ..card(At::Todo, &[])
        }
    }
    fn cloud(n: usize) -> Limits {
        Limits {
            cloud: [("x".to_string(), n)].into(),
            places: n,
            ..Default::default()
        }
    }
    #[test]
    fn tasks_start_in_order_when_what_they_need_is_done() {
        let b = [
            card(At::Todo, &[]),
            card(At::Todo, &[0]),
            card(At::Todo, &[]),
            card(At::Todo, &[]),
        ];
        assert_eq!(next(&b, &cloud(2)), [Move::Start(0), Move::Start(2)]);
        assert_eq!(next(&b, &cloud(0)), []);
        let b = [card(At::Done, &[]), card(At::Todo, &[0])];
        assert_eq!(next(&b, &cloud(2)), [Move::Start(1)]);
        // What was left out never becomes done.
        let b = [card(At::Dropped, &[]), card(At::Todo, &[0])];
        assert_eq!(next(&b, &cloud(2)), []);
    }
    #[test]
    fn what_others_wait_for_is_checked_first() {
        let b = [
            card(At::Checking, &[]),
            card(At::Checking, &[]),
            card(At::Todo, &[1]),
        ];
        assert_eq!(next(&b, &cloud(0)), [Move::Check(1), Move::Check(0)]);
        let mut busy = b.clone();
        busy[1].busy = true;
        assert_eq!(next(&busy, &cloud(0)), [Move::Check(0)]);
    }
    #[test]
    fn questions_do_not_pile_up() {
        let mut b = vec![card(At::Asking, &[]); 3];
        b.push(card(At::Todo, &[]));
        assert_eq!(next(&b, &cloud(1)), []);
        b[0].at = At::Done;
        assert_eq!(next(&b, &cloud(1)), [Move::Start(3)]);
    }
    #[test]
    fn the_loaded_model_goes_first_but_not_forever() {
        let l = Limits {
            local: true,
            places: 1,
            loaded: vec!["b".into()],
            ..Default::default()
        };
        let mut b = vec![local("a"), local("b"), local("b"), local("b")];
        let mut order = vec![];
        for _ in 0..4 {
            for m in next(&b, &l) {
                match m {
                    Move::Start(i) => {
                        order.push(i);
                        b[i].at = At::Done;
                    }
                    Move::Passed(i) => b[i].passed += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(order, [1, 2, 0, 3]);
        let hand = Limits { by_hand: true, ..l };
        let b = vec![local("a"), local("b")];
        assert_eq!(next(&b, &hand), [Move::Start(0)]);
    }
    #[test]
    fn strict_tasks_with_the_same_files_wait_for_each_other() {
        let of = |p: &str| Card {
            paths: vec![p.into()],
            ..card(At::Todo, &[])
        };
        let b = [of("src/app"), of("src/app/login.ts"), of("src/apple")];
        let mut l = cloud(3);
        assert_eq!(next(&b, &l).len(), 3);
        l.strict = true;
        assert_eq!(next(&b, &l), [Move::Start(0), Move::Start(2)]);
    }
    #[test]
    fn a_round_ends_without_what_is_under_later() {
        let b = [
            card(At::Done, &[]),
            card(At::Dropped, &[]),
            card(At::Later, &[]),
        ];
        assert_eq!(next(&b, &cloud(1)), [Move::Finish]);
        let b = [card(At::Done, &[]), card(At::Stuck, &[])];
        assert_eq!(next(&b, &cloud(1)), []);
        assert_eq!(next(&[], &cloud(1)), []);
    }
    #[test]
    fn circles_are_found() {
        assert_eq!(circles(&[vec![1], vec![0]]), [(1, 0)]);
        assert_eq!(circles(&[vec![0]]), [(0, 0)]);
        assert_eq!(circles(&[vec![2], vec![0], vec![1]]), [(2, 1)]);
        assert_eq!(circles(&[vec![], vec![0], vec![0, 1]]), []);
        assert_eq!(circles(&[vec![7]]), [(0, 7)]);
    }
    /// A small generator of numbers, so that each run sees the same boards.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }
    #[test]
    fn five_hundred_boards_come_to_an_end() {
        let mut d = Dice(0x9E37_79B9_7F4A_7C15);
        for board in 0..500 {
            let n = 1 + d.roll(12);
            let mut b: Vec<Card> = (0..n)
                .map(|i| Card {
                    needs: (0..i).filter(|_| d.roll(4) == 0).collect(),
                    paths: vec![format!("src/{}", d.roll(3))],
                    place: match d.roll(3) {
                        0 => Place::Local(format!("m{}", d.roll(2))),
                        _ => Place::Cloud(["x", "y"][d.roll(2)].into()),
                    },
                    ..card(At::Todo, &[])
                })
                .collect();
            let most = 1 + d.roll(4);
            let (strict, by_hand) = (d.roll(2) == 0, d.roll(2) == 0);
            let mut ended = false;
            for _ in 0..500 {
                let at_work = |b: &[Card], p: &Place| {
                    b.iter()
                        .filter(|c| {
                            matches!(c.at, At::Working | At::Checking)
                                && std::mem::discriminant(&c.place) == std::mem::discriminant(p)
                                && (matches!(p, Place::Local(_)) || c.place == *p)
                        })
                        .count()
                };
                let l = Limits {
                    local: at_work(&b, &Place::Local(String::new())) == 0,
                    cloud: ["x", "y"]
                        .map(|p| {
                            let p = Place::Cloud(p.into());
                            let Place::Cloud(name) = &p else {
                                unreachable!()
                            };
                            (name.clone(), most - at_work(&b, &p).min(most))
                        })
                        .into(),
                    places: 1 + 2 * most,
                    loaded: vec!["m0".into()],
                    strict,
                    by_hand,
                };
                for m in next(&b, &l) {
                    match m {
                        Move::Start(i) => {
                            assert!(may_start(&b, i), "board {board}: {i} started too early");
                            let most = match &b[i].place {
                                Place::Local(_) => 1,
                                Place::Cloud(_) => most,
                            };
                            assert!(at_work(&b, &b[i].place) < most, "board {board}: no place");
                            b[i].at = At::Working;
                        }
                        Move::Passed(i) => b[i].passed += 1,
                        Move::Check(i) => {
                            b[i].at = if d.roll(5) == 0 { At::Stuck } else { At::Done }
                        }
                        Move::Finish => ended = true,
                    }
                }
                // An answered task goes on beside another one, so the limit is for starts.
                assert!(b.iter().all(|c| c.passed <= PATIENCE));
                if ended {
                    break;
                }
                // Something happens to one of those that are open.
                let open: Vec<usize> = (0..n).filter(|i| b[*i].at.open()).collect();
                match open.get(d.roll(open.len().max(1))) {
                    Some(&i) => {
                        b[i].at = match (b[i].at, d.roll(4)) {
                            (At::Working, 0) => At::Asking,
                            (At::Working, _) => At::Checking,
                            (At::Asking, _) => At::Working,
                            (at, _) => at,
                        }
                    }
                    None => {
                        // Nothing goes on, so only the person can go on: a stuck task is left out, with those that need it.
                        if let Some(i) = (0..n).find(|i| b[*i].at == At::Stuck) {
                            b[i].at = At::Dropped;
                        }
                        for i in 0..n {
                            let lost = b[i].needs.iter().any(|x| b[*x].at == At::Dropped);
                            if b[i].at == At::Todo && lost {
                                b[i].at = At::Stuck;
                            }
                        }
                    }
                }
            }
            assert!(ended, "board {board} never ended: {b:?}");
        }
    }
}
