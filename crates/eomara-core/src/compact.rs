//! Makes the output of a command shorter for a model, without a model. What repeats or says that all is well is counted instead of
//! shown, and lines about errors always stay. The person still sees the whole output in the step.
use regex::Regex;
use std::sync::LazyLock;

static COLOURS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\x1b(?:\[[0-9;:?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[()][A-Z0-9])")
        .expect("pattern")
});
static PASSED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(test .+ \.\.\. (ok|ignored)|[✓✔√] .+|ok \d+\b.*|--- PASS: .+|PASS(ED)?\s.+|\S+::\S+ PASSED\b.*|\S+\s+PASSED\s+\[\s*\d+%\])$").expect("pattern")
});
static BUSY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(Compiling|Checking|Downloading|Downloaded|Fetching|Fetched|Installing|Installed|Collecting|Building|Unpacking|Updating|Resolving|Adding|Using cached|Requirement already satisfied)\b").expect("pattern")
});
static MATTERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)error|fail|panic|warn|exception|fatal|denied|not ok|assert|traceback|✗|✘|×")
        .expect("pattern")
});
static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").expect("pattern"));

#[derive(PartialEq)]
enum Kind {
    /// Shown as it is.
    Own,
    Blank,
    Passed,
    Busy(String),
    Like(String),
}
fn kind(line: &str) -> Kind {
    let t = line.trim();
    if t.is_empty() {
        Kind::Blank
    } else if MATTERS.is_match(t) && !PASSED.is_match(t) {
        Kind::Own
    } else if PASSED.is_match(t) {
        Kind::Passed
    } else if let Some(m) = BUSY.captures(t) {
        Kind::Busy(m[1].to_string())
    } else if t.len() > 3 && DIGITS.is_match(t) {
        Kind::Like(DIGITS.replace_all(t, "0").into_owned())
    } else {
        Kind::Own
    }
}
/// The shorter text. It is the same text when there is nothing to save.
pub fn output(text: &str) -> String {
    let plain = COLOURS.replace_all(text, "");
    // A program that counts up writes over its own line. Only the last state of it was ever left on a screen.
    let lines: Vec<&str> = plain
        .split('\n')
        .map(|l| {
            let l = l.strip_suffix('\r').unwrap_or(l);
            l.rsplit('\r').find(|p| !p.trim().is_empty()).unwrap_or(l)
        })
        .collect();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let k = kind(lines[i]);
        let mut end = i + 1;
        if k != Kind::Own {
            while end < lines.len() && kind(lines[end]) == k {
                end += 1;
            }
        }
        let run = &lines[i..end];
        match &k {
            Kind::Blank => out.push(String::new()),
            Kind::Passed if run.len() > 3 => {
                out.push(format!("[{} lines about tests that passed]", run.len()))
            }
            Kind::Busy(_) | Kind::Like(_) if run.len() > 5 => {
                out.push(run[0].into());
                out.push(format!("[… {} similar lines were left out]", run.len() - 2));
                out.push(run[run.len() - 1].into());
            }
            _ => out.extend(run.iter().map(|l| l.to_string())),
        }
        i = end;
    }
    let short = out.join("\n");
    if short.len() < text.len() {
        short
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_repeats_is_counted() {
        let tests: String = (0..60)
            .map(|i| format!("test a::case_{i} ... ok\n"))
            .collect();
        let t = format!(
            "exit code: 101\nstdout:\n{tests}test a::wrong ... FAILED\n\n\n\nassertion failed: left 4, right 5\n"
        );
        let s = output(&t);
        assert!(s.contains("[60 lines about tests that passed]"), "{s}");
        assert!(s.contains("a::wrong ... FAILED") && s.contains("left 4, right 5"));
        assert!(s.starts_with("exit code: 101\n"));
        assert!(s.len() * 5 < t.len());
    }
    #[test]
    fn colours_and_counters_go() {
        assert_eq!(
            output("\u{1b}[32mfine\u{1b}[0m\n10%\r50%\r100%\r\ndone"),
            "fine\n100%\ndone"
        );
        let s = output(
            &(0..40)
                .map(|i| format!("   Compiling crate{i} v1.{i}\n"))
                .collect::<String>(),
        );
        assert!(s.contains("38 similar lines") && s.contains("crate39"));
    }
    #[test]
    fn errors_stay_even_when_they_look_alike() {
        let t: String = (0..30)
            .map(|i| format!("error at line {i}: missing semicolon\n"))
            .collect();
        assert_eq!(output(&t), t);
        assert_eq!(output("a short answer"), "a short answer");
    }
}
