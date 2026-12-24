//! How people work in a repository: commits, branches, notes, checks, and the tests with the commands that run them.
//! It is read from the files and the history, without a model.
use crate::{err::R, guard::clip, tools};
use serde_json::Value;
use std::path::Path;

/// Files whose presence says which tool keeps the code in form.
const FORM: &[(&str, &str)] = &[
    (".editorconfig", "EditorConfig"),
    ("rustfmt.toml", "rustfmt"),
    (".rustfmt.toml", "rustfmt"),
    ("clippy.toml", "clippy"),
    ("biome.json", "Biome"),
    (".golangci.yml", "golangci-lint"),
    (".golangci.yaml", "golangci-lint"),
    ("ruff.toml", "Ruff"),
    (".pre-commit-config.yaml", "pre-commit"),
    ("commitlint.config.js", "commitlint"),
];
const NOTES: &[&str] = &["AGENTS.md", "CONTRIBUTING.md", ".github/CONTRIBUTING.md"];
const REQUEST: &[&str] = &[
    ".github/pull_request_template.md",
    ".github/PULL_REQUEST_TEMPLATE.md",
    "docs/pull_request_template.md",
];

/// A test of the project, and how it is started.
fn commands(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |t: String| {
        if !out.contains(&t) && out.len() < 12 {
            out.push(t);
        }
    };
    let mut near: Vec<&String> = files.iter().filter(|f| f.split('/').count() <= 4).collect();
    near.sort_by_key(|f| (f.split('/').count(), f.as_str()));
    for f in near {
        let (dir, name) = f.rsplit_once('/').unwrap_or(("", f));
        let place = if dir.is_empty() {
            String::new()
        } else {
            format!(" in {dir}")
        };
        match name {
            "Cargo.toml" if dir.is_empty() => add("unit and integration: cargo test".into()),
            "go.mod" => add(format!("unit and integration: go test ./...{place}")),
            "pytest.ini" | "pyproject.toml" | "tox.ini"
                if read(f).is_some_and(|t| t.contains("pytest")) =>
            {
                add(format!("unit and integration: python -m pytest{place}"))
            }
            "pom.xml" => add(format!("unit and integration: mvn test{place}")),
            "build.gradle" | "build.gradle.kts" => {
                add(format!("unit and integration: gradle test{place}"))
            }
            "package.json" => {
                let Some(v) = read(f).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
                    continue;
                };
                for (k, c) in v["scripts"].as_object().into_iter().flatten() {
                    let c = c.as_str().unwrap_or("");
                    if ["test", "e2e", "playwright", "cypress"]
                        .iter()
                        .any(|w| k.contains(w))
                    {
                        add(format!("npm run {k}{place} (it runs: {})", clip(c, 120)));
                    }
                }
                for (p, what) in [
                    ("vitest", "Vitest"),
                    ("jest", "Jest"),
                    ("@playwright/test", "Playwright"),
                    ("cypress", "Cypress"),
                ] {
                    if ["dependencies", "devDependencies"]
                        .iter()
                        .any(|d| v[*d][p].is_string())
                    {
                        add(format!("{what} is installed{place}"));
                    }
                }
            }
            n if n.starts_with("playwright.config.") => {
                add(format!("end to end: npx playwright test{place}"))
            }
            _ => {}
        }
    }
    out
}
/// Whether a path looks like a test, so that a new one can be written in the same way.
fn is_test(p: &str) -> bool {
    let low = p.to_lowercase();
    let name = low.rsplit('/').next().unwrap_or("");
    name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.starts_with("test_")
        || low
            .split('/')
            .any(|d| ["tests", "e2e", "__tests__"].contains(&d))
}
/// Whether a subject follows `type: subject`.
fn typed(subject: &str) -> bool {
    let kinds = [
        "feat", "fix", "docs", "chore", "refactor", "test", "ci", "build", "perf", "style",
        "revert",
    ];
    subject.split_once(": ").is_some_and(|(k, _)| {
        kinds.contains(&k.split('(').next().unwrap_or("").trim_end_matches('!'))
    })
}
/// Without merges, which git names itself.
fn own<'a>(subjects: &[&'a str]) -> Vec<&'a str> {
    subjects
        .iter()
        .filter(|s| !s.starts_with("Merge "))
        .copied()
        .collect()
}
/// One that follows the form, because the newest may be the exception.
fn example<'a>(own: &[&'a str]) -> &'a str {
    own.iter().find(|s| typed(s)).copied().unwrap_or("")
}
/// Models read the rule and still forget it, so a message that breaks a clear habit goes back to them.
fn breaks(subjects: &[&str], message: &str) -> Option<String> {
    let own = own(subjects);
    let n = own.iter().filter(|s| typed(s)).count();
    (n >= 2 && n * 4 >= own.len() * 3 && !typed(message.trim_start().lines().next().unwrap_or("")))
        .then(|| format!("Commits here start with a type, such as “{}”. Write the first line of the message as type: subject, with feat, fix, docs, test, refactor or chore.", example(&own)))
}
/// What is wrong with the form of a message, for the last commits here.
pub async fn message(root: &Path, message: &str) -> Option<String> {
    let log = tools::git(root, &["log", "-30", "--format=%s"])
        .await
        .unwrap_or_default();
    breaks(&log.lines().collect::<Vec<_>>(), message)
}
/// How often the subjects of commits follow `type: subject`.
fn commits(subjects: &[&str]) -> String {
    let own = own(subjects);
    let typed = own.iter().filter(|s| typed(s)).count();
    if !own.is_empty() && typed * 2 >= own.len() {
        format!(
            "{typed} of the last {} follow “type: subject”, such as {}.",
            own.len(),
            example(&own)
        )
    } else {
        "Free text, without a fixed form.".into()
    }
}

/// The names of the branches. `origin/HEAD` only points to one of them.
fn names(list: &str) -> String {
    list.lines()
        .filter(|b| !b.ends_with("/HEAD"))
        .map(|b| format!("- {b}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub async fn of(root: &Path) -> R<String> {
    let log = tools::git(root, &["log", "-30", "--format=%s"])
        .await
        .unwrap_or_default();
    let branches = tools::git(
        root,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--count=12",
            "--format=%(refname:lstrip=2)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .await
    .unwrap_or_default();
    let subjects: Vec<&str> = log.lines().collect();
    let root = root.to_path_buf();
    let rest = tokio::task::spawn_blocking(move || {
        let read = |rel: &str| {
            tools::resolve(&root, rel)
                .ok()
                .and_then(|p| tools::text_file(&p))
        };
        let files = tools::names(&root, 20_000);
        let mut out = String::new();
        let form: Vec<&str> = FORM
            .iter()
            .filter(|(f, _)| files.iter().any(|x| x.rsplit('/').next() == Some(f)))
            .map(|x| x.1)
            .collect();
        if !form.is_empty() {
            out.push_str(&format!("## Form of the code\n{}\n\n", form.join(", ")));
        }
        out.push_str("## Tests\n");
        let run = commands(&files, &read);
        if run.is_empty() {
            out.push_str("No test setup was found.\n");
        }
        for c in run {
            out.push_str(&format!("- {c}\n"));
        }
        let tests: Vec<&String> = files.iter().filter(|f| is_test(f)).take(10).collect();
        if !tests.is_empty() {
            out.push_str("Test files to copy the style from:\n");
            for t in tests {
                out.push_str(&format!("- {t}\n"));
            }
        }
        out.push_str(&format!(
            "\n## Licence\n{}\n",
            crate::license::of(&root).unwrap_or("There is no licence file.")
        ));
        for n in NOTES {
            if let Some(t) = read(n) {
                out.push_str(&format!("\n## {n}\n{}\n", clip(&t, 2500)));
                break;
            }
        }
        if let Some(t) = REQUEST.iter().find_map(|n| read(n)) {
            out.push_str(&format!(
                "\n## Form of a pull request\n{}\n",
                clip(&t, 1500)
            ));
        }
        out
    })
    .await?;
    Ok(format!(
        "## Commits\n{}\nThe last ones:\n{}\n\n## Branches\n{}\n\n{rest}",
        commits(&subjects),
        subjects
            .iter()
            .take(10)
            .map(|s| format!("- {s}"))
            .collect::<Vec<_>>()
            .join("\n"),
        names(&branches),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_commands_of_tests_are_found() {
        let files: Vec<String> = [
            "Cargo.toml",
            "crates/a/Cargo.toml",
            "packages/ui/package.json",
            "packages/ui/playwright.config.ts",
        ]
        .map(String::from)
        .into();
        let read = |p: &str| {
            p.ends_with("package.json").then(|| {
                r#"{"scripts":{"test":"vitest run","build":"vite build"},"devDependencies":{"vitest":"5","@playwright/test":"1"}}"#.to_string()
            })
        };
        assert_eq!(
            commands(&files, &read),
            [
                "unit and integration: cargo test",
                "npm run test in packages/ui (it runs: vitest run)",
                "Vitest is installed in packages/ui",
                "Playwright is installed in packages/ui",
                "end to end: npx playwright test in packages/ui"
            ]
        );
    }
    #[test]
    fn the_form_of_commits_is_seen() {
        assert!(
            commits(&["feat(ui): a", "Merge pull request #1", "fix!: b", "words"])
                .starts_with("2 of the last 3")
        );
        assert!(commits(&["did this", "did that"]).starts_with("Free text"));
        assert!(commits(&[]).starts_with("Free text"));
    }
    #[test]
    fn a_message_follows_a_clear_habit() {
        let mixed = ["Did this", "feat: a", "docs: b", "fix: c"];
        assert!(commits(&mixed).ends_with("such as feat: a."));
        assert!(breaks(&mixed, "Did that").unwrap().contains("“feat: a”"));
        let here = ["feat: a", "Merge pull request #1", "fix(ui): b", "docs: c"];
        assert!(breaks(&here, "Add a thing").unwrap().contains("“feat: a”"));
        assert!(breaks(&here, "feat: add a thing\n\nWhy.").is_none());
        // no habit, or too little to call it one
        assert!(breaks(&["feat: a", "did this", "did that"], "Add a thing").is_none());
        assert!(breaks(&["feat: a"], "Add a thing").is_none());
    }
    #[test]
    fn a_pointer_to_a_branch_is_not_a_branch() {
        assert_eq!(
            names("main\norigin/HEAD\norigin/main\n"),
            "- main\n- origin/main"
        );
    }
    #[test]
    fn tests_are_known_by_their_names() {
        for t in ["src/a.test.ts", "tests/api.rs", "pkg/a_test.go", "e2e/x.ts"] {
            assert!(is_test(t), "{t}");
        }
        assert!(!is_test("src/latest.rs") && !is_test("src/contest/a.rs"));
    }
}
