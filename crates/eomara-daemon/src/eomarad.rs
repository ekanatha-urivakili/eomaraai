//! The headless engine.
mod serve;
fn main() {
    if let Err(e) = serve::run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
