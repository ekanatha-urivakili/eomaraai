//! The headless engine.
mod serve;
/// What to print in place of starting. A word that is not known must not start an engine on the data of the person.
fn instead(args: &[String]) -> Option<Result<String, String>> {
    match args {
        [] => None,
        [a] if a == "--version" || a == "-V" => {
            Some(Ok(format!("eomarad {}", env!("CARGO_PKG_VERSION"))))
        }
        [a] if a == "--help" || a == "-h" => Some(Ok(
            "Starts the engine of Eomara AI. It takes no arguments. EOMARA_DATA names another data folder, and EOMARA_PORT another port.".into(),
        )),
        [a] => Some(Err(format!(
            "eomarad does not know {a}. It takes no arguments, and nothing was started."
        ))),
        _ => Some(Err(format!(
            "eomarad does not know {}. It takes no arguments, and nothing was started.",
            args.join(" ")
        ))),
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match instead(&args) {
        Some(Ok(text)) => {
            println!("{text}");
            Ok(())
        }
        Some(Err(e)) => Err(e),
        None => serve::run().map_err(|e| e.to_string()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_word_never_starts_the_engine() {
        let ask = |a: &str| instead(&[a.to_string()]);
        assert!(ask("--version").unwrap().unwrap().starts_with("eomarad "));
        assert!(ask("--help").unwrap().is_ok());
        assert!(ask("--verison").unwrap().is_err());
        assert!(
            instead(&["--version".into(), "--extra".into()])
                .unwrap()
                .is_err()
        );
        assert!(instead(&[]).is_none(), "without arguments it starts");
    }
}
