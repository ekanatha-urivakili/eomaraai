//! The tasks of a team before it starts: the ready-made teams, tasks that a person wrote, and the rules that every list of
//! tasks goes through, wherever it comes from.
use super::rules::circles;
use crate::{
    catalog::{ROLES, Role},
    guard::clip,
    tools,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::LazyLock};

/// More tasks than this nobody can follow.
pub const MOST: usize = 12;

/// A task that nobody has started. The numbers in `needs` begin with 1, as the person sees them.
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Draft {
    pub title: String,
    pub detail: String,
    pub role: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub paths: Vec<String>,
    /// What is true when the task is done.
    pub points: Vec<String>,
    pub needs: Vec<usize>,
    pub later: bool,
}
#[derive(Deserialize, Serialize)]
pub struct Kind {
    pub id: String,
    pub name: String,
    pub about: String,
    pub tasks: Vec<Draft>,
}
/// The ready-made teams.
pub static KINDS: LazyLock<Vec<Kind>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/teams.json")).expect("teams"));
pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}
pub fn role(id: &str) -> Option<&'static Role> {
    ROLES.iter().find(|r| r.id == id)
}
/// The first line of a text, as a title.
pub fn title_of(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    short(line, 80)
}
fn short(text: &str, most: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= most {
        return t.into();
    }
    let cut: String = t.chars().take(most - 1).collect();
    format!("{}…", cut.trim_end())
}
/// The tasks of a ready-made team with the goal of the person in them.
pub fn filled(kind: &Kind, goal: &str) -> Vec<Draft> {
    kind.tasks
        .iter()
        .map(|d| Draft {
            title: d.title.replace("{goal}", &title_of(goal)),
            detail: d.detail.replace("{goal}", goal.trim()),
            ..d.clone()
        })
        .collect()
}
/// A task from one line: `test-writer: Write the tests (after 1, 2)`. The role and what it waits for can be left out.
pub fn line(text: &str) -> Option<Draft> {
    let mut t = text.trim();
    for mark in ["- [ ] ", "- ", "* "] {
        t = t.strip_prefix(mark).unwrap_or(t).trim();
    }
    if t.is_empty() || t.starts_with('#') {
        return None;
    }
    let mut d = Draft::default();
    if let Some((head, rest)) = t.split_once(':')
        && role(&head.trim().to_lowercase()).is_some()
        && !rest.trim().is_empty()
    {
        d.role = head.trim().to_lowercase();
        t = rest.trim();
    }
    if let Some((head, rest)) = t.rsplit_once("(after ")
        && let Some(list) = rest.trim_end().strip_suffix(')')
        && let Ok(l) = list
            .split(',')
            .map(|n| n.trim().parse::<usize>())
            .collect::<Result<Vec<_>, _>>()
    {
        d.needs = l;
        t = head.trim();
    }
    d.title = t.into();
    Some(d)
}
/// The rules for every plan. What they changed is said in sentences for the person.
pub fn tidy(mut l: Vec<Draft>, root: &Path) -> (Vec<Draft>, Vec<String>) {
    let mut said = vec![];
    l.retain(|d| !d.title.trim().is_empty() || !d.detail.trim().is_empty());
    if l.len() > MOST {
        let rest = l.split_off(MOST);
        said.push(format!(
            "A team has at most {MOST} tasks, so the last {} were joined into task {MOST}.",
            rest.len() + 1
        ));
        if let Some(last) = l.last_mut() {
            for d in rest {
                last.detail.push_str(&format!(
                    "\n\nAlso: {}\n{}",
                    d.title.trim(),
                    d.detail.trim()
                ));
                last.points.extend(d.points);
                last.needs.extend(d.needs.iter().filter(|n| **n < MOST));
            }
        }
    }
    let many = l.len();
    for (i, d) in l.iter_mut().enumerate() {
        let n = i + 1;
        if d.title.trim().is_empty() {
            d.title = title_of(&d.detail);
        }
        let whole = d.title.trim().to_string();
        d.title = short(&whole, 80);
        if d.title != whole && !d.detail.contains(&whole) {
            d.detail = format!("{whole}\n\n{}", d.detail.trim());
        }
        if d.detail.trim().chars().count() > 2000 {
            said.push(format!("The description of task {n} was shortened."));
        }
        d.detail = short(&d.detail, 2000);
        match role(&d.role).map(|r| (r.id.as_str(), r.kind.as_str())) {
            // Its commits and pushes belong into the project, and a copy of a task goes away.
            Some((_, "repo")) => {
                d.role = "engineer".into();
                said.push(format!(
                    "Task {n} goes to the Software Engineer, because commits are made at the end and not in a task."
                ));
            }
            Some(_) => {}
            None => {
                if !d.role.trim().is_empty() {
                    said.push(format!(
                        "There is no role named “{}”, so task {n} goes to the Software Engineer.",
                        clip(d.role.trim(), 40)
                    ));
                }
                d.role = "engineer".into();
            }
        }
        let before = d.paths.len();
        d.paths = d
            .paths
            .iter()
            .filter(|p| !p.trim().is_empty())
            .filter_map(|p| {
                let p = tools::resolve(root, p).ok()?;
                let p = tools::show(root, &p);
                (!p.is_empty()).then_some(p)
            })
            .collect();
        d.paths.dedup();
        d.paths.truncate(20);
        if d.paths.len() < before.min(20) {
            said.push(format!(
                "Task {n} named files outside the folder or files with secrets. They were left out."
            ));
        }
        d.points = d
            .points
            .iter()
            .map(|p| short(p, 200))
            .filter(|p| !p.is_empty())
            .take(5)
            .collect();
        d.needs.sort_unstable();
        d.needs.dedup();
        d.needs.retain(|x| (1..=many).contains(x) && *x != n);
        for x in [&mut d.model, &mut d.effort] {
            *x = x.take().filter(|t| !t.trim().is_empty());
        }
    }
    let needs: Vec<Vec<usize>> = l
        .iter()
        .map(|d| d.needs.iter().map(|n| n - 1).collect())
        .collect();
    for (i, n) in circles(&needs) {
        l[i].needs.retain(|x| *x != n + 1);
        said.push(format!(
            "Tasks {} and {} waited for each other. Task {} no longer waits for {}.",
            i + 1,
            n + 1,
            i + 1,
            n + 1
        ));
    }
    (l, said)
}
/// Whether each task waits for the one before, so that nothing can go on at the same time.
pub fn one_chain(l: &[Draft]) -> bool {
    l.len() < 2
        || (1..l.len()).all(|i| {
            // Every earlier task is needed, at least through others.
            let (mut todo, mut seen) = (l[i].needs.clone(), vec![false; l.len() + 1]);
            while let Some(n) = todo.pop() {
                if n <= l.len() && n > 0 && !std::mem::replace(&mut seen[n], true) {
                    todo.extend(&l[n - 1].needs);
                }
            }
            (1..=i).all(|n| seen[n])
        })
}

/// Whether a text names this file, and not another one whose name ends the same way.
fn names(text: &str, file: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || "_-/".contains(c);
    text.match_indices(file)
        .any(|(i, _)| !text[..i].ends_with(part) && !text[i + file.len()..].starts_with(part))
}
/// Models forget that a task needs the file that another one makes: its tests, for example. Without this order its copy does
/// not have the file, and the task can only fail. Only files count that are not in the project yet.
pub fn ordered(l: &mut [Draft], root: &Path) -> Vec<String> {
    let mut said = vec![];
    for i in 0..l.len() {
        for j in 0..l.len() {
            if i == j || l[i].needs.contains(&(j + 1)) {
                continue;
            }
            let text = format!("{}\n{}", l[i].title, l[i].detail);
            let Some(file) = l[j]
                .paths
                .iter()
                .find(|p| !root.join(p).exists() && !l[i].paths.contains(p) && names(&text, p))
            else {
                continue;
            };
            let words = format!(
                "Task {} begins after task {}, because it needs {file}.",
                i + 1,
                j + 1
            );
            let mut needs: Vec<Vec<usize>> = l
                .iter()
                .map(|d| d.needs.iter().map(|n| n - 1).collect())
                .collect();
            needs[i].push(j);
            if circles(&needs).is_empty() {
                l[i].needs.push(j + 1);
                l[i].needs.sort_unstable();
                said.push(words);
            }
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(title: &str, needs: &[usize]) -> Draft {
        Draft {
            title: title.into(),
            needs: needs.to_vec(),
            ..Default::default()
        }
    }
    fn root() -> std::path::PathBuf {
        tools::real(env!("CARGO_MANIFEST_DIR")).unwrap()
    }
    #[test]
    fn the_ready_made_teams_are_valid() {
        for k in KINDS.iter() {
            let l = filled(k, "Add a page\nwith a form");
            for t in &l {
                assert!(role(&t.role).is_some(), "{}: {}", k.id, t.role);
                assert!(!t.title.contains('{') && !t.detail.contains("{goal}"));
            }
            let (tidied, said) = tidy(l.clone(), &root());
            assert_eq!((tidied, said), (l, vec![]), "{}", k.id);
        }
        assert_eq!(
            filled(kind("pair").unwrap(), "Add a page\nwith a form")[0].title,
            "Add a page"
        );
    }
    #[test]
    fn a_line_names_role_and_order() {
        let l = line("- [ ] Test-Writer: Write the tests (after 1, 2)").unwrap();
        assert_eq!(
            (l.role.as_str(), l.title.as_str(), l.needs),
            ("test-writer", "Write the tests", vec![1, 2])
        );
        let l = line("Note: this is no role (after lunch)").unwrap();
        assert_eq!(
            (l.role.as_str(), l.title.as_str()),
            ("", "Note: this is no role (after lunch)")
        );
        assert!(line("  ").is_none() && line("# A heading").is_none());
    }
    #[test]
    fn nonsense_in_a_plan_is_corrected_and_said() {
        let mut l = vec![d("One", &[2, 9, 1, 0]), d("Two", &[1])];
        l[0].role = "wizard".into();
        l[0].paths = vec![
            "src/lib.rs".into(),
            "../other".into(),
            ".env".into(),
            "/etc/passwd".into(),
            "src/new/x.rs".into(),
        ];
        l[1].role = "github-engineer".into();
        l[1].title = "x".repeat(100);
        l[1].points = vec![" a ".into(), "".into(), "b".repeat(300)];
        let (l, said) = tidy(l, &root());
        assert_eq!(
            (l[0].role.as_str(), l[1].role.as_str()),
            ("engineer", "engineer")
        );
        assert_eq!(l[0].paths, ["src/lib.rs", "src/new/x.rs"]);
        assert_eq!((&l[0].needs, &l[1].needs), (&vec![2], &vec![]));
        assert_eq!(l[1].title.chars().count(), 80);
        assert!(l[1].detail.contains(&"x".repeat(100)));
        assert_eq!(
            (l[1].points.len(), l[1].points[1].chars().count()),
            (2, 200)
        );
        assert_eq!(said.len(), 4, "{said:?}");
        let (l, said) = tidy((0..15).map(|i| d(&format!("T{i}"), &[])).collect(), &root());
        assert!(
            l.len() == MOST && l[11].detail.contains("Also: T14") && said[0].contains("the last 4")
        );
        assert!(tidy(vec![d(" ", &[])], &root()).0.is_empty());
    }
    #[test]
    fn a_task_waits_for_the_file_that_it_names() {
        let t = |title: &str, path: &str, needs: &[usize]| Draft {
            paths: vec![path.into()],
            ..d(title, needs)
        };
        let mut l = vec![
            t("Create `discount.py`", "discount.py", &[]),
            t("Create report.py, and use src/lib.rs", "report.py", &[]),
            t(
                "Create `test_discount.py` for `discount.py`.",
                "test_discount.py",
                &[],
            ),
            t("Test report.py", "test_report.py", &[2]),
            t("Change src/lib.rs", "src/lib.rs", &[]),
        ];
        let said = ordered(&mut l, &root());
        let needs: Vec<_> = l.iter().map(|d| d.needs.clone()).collect();
        // The library is there already, so nobody waits for the task that changes it.
        assert_eq!(needs, [vec![], vec![], vec![1], vec![2], vec![]]);
        assert_eq!(
            said,
            ["Task 3 begins after task 1, because it needs discount.py."]
        );
        // Two that name each other: only the first one waits.
        let mut l = vec![
            t("a.py for b.py", "a.py", &[]),
            t("b.py for a.py", "b.py", &[]),
        ];
        ordered(&mut l, &root());
        assert_eq!((&l[0].needs, &l[1].needs), (&vec![2], &vec![]));
    }
    #[test]
    fn a_chain_is_seen() {
        assert!(one_chain(&[d("a", &[]), d("b", &[1]), d("c", &[2])]));
        assert!(!one_chain(&[d("a", &[]), d("b", &[1]), d("c", &[1])]));
        assert!(!one_chain(&[d("a", &[]), d("b", &[])]) && one_chain(&[d("a", &[])]));
    }
}
