//! Puts a new version in the place of this one. The engine has downloaded it and compared its checksum. This side looks at what is
//! inside, and replaces the app only when the engine has ended. When something fails, the old app stays and says why.
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

const ID: &str = "com.eomara.desktop";
type Did<T> = Result<T, String>;

/// A version that waits to be put in place when this app ends.
pub struct Next {
    /// The new app beside the old one on a Mac, and the setup file on Windows.
    pub from: PathBuf,
    pub notes: PathBuf,
}

/// The folder `Eomara AI.app` that a program lies in.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let b = exe.ancestors().nth(3)?;
    (b.extension()? == "app" && exe.parent()?.ends_with("Contents/MacOS")).then(|| b.to_path_buf())
}
/// What the engine is told about this app: `yes` when it can replace itself, `fixed` when it cannot where it is, or nothing.
pub fn place() -> Option<&'static str> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(target_os = "macos") {
        return Some(replaceable(&bundle_of(&exe)?));
    }
    // Only what the setup installed can be renewed by the setup.
    (cfg!(windows) && exe.with_file_name("uninstall.exe").is_file()).then_some("yes")
}
fn replaceable(bundle: &Path) -> &'static str {
    // macOS starts an app that was not moved yet from a place that is made up and cannot be written.
    let moved = !bundle
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation");
    let try_at = bundle.with_file_name(format!(".eomara-{}", std::process::id()));
    if moved && std::fs::create_dir(&try_at).is_ok() {
        let _ = std::fs::remove_dir(&try_at);
        "yes"
    } else {
        "fixed"
    }
}

/// The version and the file that the engine has ready. The note is taken away, so that nothing is tried twice.
pub fn take(folder: &Path) -> Option<(String, PathBuf)> {
    let at = folder.join("ready.json");
    let text = std::fs::read_to_string(&at).ok()?;
    std::fs::remove_file(&at).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let (version, file) = (v["version"].as_str()?, v["file"].as_str()?);
    let plain = Path::new(file).file_name().is_some_and(|n| n == file);
    plain.then(|| (version.to_string(), folder.join(file)))
}
/// Leaves the reason where the engine reads it.
pub fn problem(folder: &Path, why: &str) {
    let _ = std::fs::create_dir_all(folder);
    if let Err(e) = std::fs::write(folder.join("problem.txt"), why) {
        eprintln!("The update failed: {why} ({e})");
    }
}

fn run(program: &str, args: &[&std::ffi::OsStr]) -> Did<String> {
    let o = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program} did not start: {e}"))?;
    if !o.status.success() {
        let e = String::from_utf8_lossy(&o.stderr);
        return Err(format!("{program}: {}", e.trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}
/// Makes everything ready while the old version still runs, so that the change itself takes a moment only.
pub fn prepare(folder: &Path, version: &str, file: &Path) -> Did<Next> {
    let from = if cfg!(target_os = "macos") {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let bundle = bundle_of(&exe).ok_or("This is not an installed app.")?;
        unpack(file, version, &bundle)?
    } else {
        if !file.is_file()
            || !file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            return Err("The downloaded installer is missing or not an executable.".into());
        }
        file.to_path_buf()
    };
    Ok(Next {
        from,
        notes: folder.to_path_buf(),
    })
}
fn beside(bundle: &Path, what: &str) -> PathBuf {
    bundle.with_file_name(format!(".Eomara AI {what}.app"))
}
struct MountGuard(PathBuf);
impl MountGuard {
    fn new(image: &Path) -> Did<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let at = image.with_file_name(format!(
            "image-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::create_dir(&at).map_err(|e| e.to_string())?;
        Ok(Self(at))
    }
}
impl Drop for MountGuard {
    fn drop(&mut self) {
        let word = std::ffi::OsStr::new;
        let _ = run(
            "/usr/bin/hdiutil",
            &[
                word("detach"),
                word("-quiet"),
                word("-force"),
                self.0.as_os_str(),
            ],
        );
        let _ = std::fs::remove_dir(&self.0);
    }
}
/// Copies the app out of the disk image to a place beside the old one, and looks whether it is what it should be.
fn unpack(image: &Path, version: &str, bundle: &Path) -> Did<PathBuf> {
    let new = beside(bundle, "new");
    let _ = std::fs::remove_dir_all(&new);
    let mount = MountGuard::new(image)?;
    let word = std::ffi::OsStr::new;
    run(
        "/usr/bin/hdiutil",
        &[
            word("attach"),
            word("-quiet"),
            word("-nobrowse"),
            word("-readonly"),
            word("-mountpoint"),
            mount.0.as_os_str(),
            image.as_os_str(),
        ],
    )?;
    let src = mount.0.join("Eomara AI.app");
    let copied = match std::fs::symlink_metadata(&src) {
        Ok(m) if m.file_type().is_dir() => {
            run("/usr/bin/ditto", &[src.as_os_str(), new.as_os_str()])
        }
        _ => Err("The disk image does not contain Eomara AI.app.".into()),
    };
    drop(mount);
    let good = copied.and_then(|_| check(&new, version));
    if let Err(e) = good {
        let _ = std::fs::remove_dir_all(&new);
        return Err(e);
    }
    Ok(new)
}
fn check(new: &Path, version: &str) -> Did<()> {
    let word = std::ffi::OsStr::new;
    run(
        "/usr/bin/codesign",
        &[
            word("--verify"),
            word("--deep"),
            word("--strict"),
            new.as_os_str(),
        ],
    )?;
    let plist = new.join("Contents/Info.plist");
    for (key, wanted) in [
        ("CFBundleIdentifier", ID),
        ("CFBundleShortVersionString", version),
    ] {
        let args = ["-extract", key, "raw", "-o", "-"].map(word);
        let has = run(
            "/usr/bin/plutil",
            &[args.as_slice(), &[plist.as_os_str()]].concat(),
        )?;
        if has != wanted {
            return Err(format!(
                "The new app says {has} where {wanted} was expected."
            ));
        }
    }
    Ok(())
}
/// Puts the new app in the place of the old one. When the second step fails, the first is taken back.
fn swap(new: &Path, bundle: &Path) -> Did<()> {
    let old = beside(bundle, "old");
    let _ = std::fs::remove_dir_all(&old);
    let no = |e: std::io::Error| format!("The app could not be replaced: {e}");
    std::fs::rename(bundle, &old).map_err(no)?;
    if let Err(e) = std::fs::rename(new, bundle) {
        std::fs::rename(&old, bundle).map_err(no)?;
        return Err(no(e));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}
/// The last thing that this app does, after its engine has ended.
pub fn finish(next: &Next) {
    if cfg!(windows) {
        // Shows its progress, asks nothing, and starts the new version.
        let setup = Command::new(&next.from)
            .args(["/P", "/R", "/UPDATE"])
            .spawn();
        if let Err(e) = setup {
            problem(&next.notes, &format!("The setup did not start: {e}"));
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe).spawn();
            }
        }
        return;
    }
    let Some(bundle) = std::env::current_exe().ok().and_then(|e| bundle_of(&e)) else {
        return;
    };
    if let Err(e) = swap(&next.from, &bundle) {
        let _ = std::fs::remove_dir_all(&next.from);
        problem(&next.notes, &e);
    }
    // Opens the app when this one is gone. Paths and values are arguments, and never part of the script. With `-n` it is really
    // this app: without it, macOS only shows another copy that runs, such as one in a disk image.
    let mut c = Command::new("/bin/sh");
    c.args([
        "-c",
        "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; shift; exec /usr/bin/open -n \"$@\"",
        "sh",
    ])
    .arg(std::process::id().to_string());
    // An app that is opened this way does not get the settings of this one.
    for (k, v) in std::env::vars().filter(|(k, _)| k.starts_with("EOMARA_")) {
        c.arg("--env").arg(format!("{k}={v}"));
    }
    c.arg(&bundle);
    if let Err(e) = c.spawn() {
        eprintln!("The app was replaced, but did not start again: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("eomara-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    #[test]
    fn the_app_is_found_from_its_program() {
        let b = bundle_of(Path::new(
            "/Applications/Eomara AI.app/Contents/MacOS/eomara-desktop",
        ));
        assert_eq!(b, Some("/Applications/Eomara AI.app".into()));
        assert_eq!(bundle_of(Path::new("/a/target/debug/eomara-desktop")), None);
    }
    #[test]
    fn a_note_of_the_engine_is_taken_once_and_names_a_file_in_the_folder() {
        let d = dir("note");
        let write = |t: &str| std::fs::write(d.0.join("ready.json"), t).unwrap();
        write(r#"{"version":"2.0.0","file":"new.dmg"}"#);
        assert_eq!(take(&d.0), Some(("2.0.0".into(), d.0.join("new.dmg"))));
        assert_eq!(take(&d.0), None, "only once");
        for wrong in [
            r#"{"version":"2.0.0","file":"../new.dmg"}"#,
            r#"{"version":"2.0.0","file":"/tmp/new.dmg"}"#,
            r#"{"file":"new.dmg"}"#,
            "not json",
        ] {
            write(wrong);
            assert_eq!(take(&d.0), None, "{wrong}");
        }
    }
    #[test]
    fn the_old_app_comes_back_when_the_new_one_cannot_take_its_place() {
        let d = dir("swap");
        let (app, new) = (d.0.join("Eomara AI.app"), d.0.join("new.app"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("v"), "1").unwrap();
        assert!(swap(&new, &app).is_err(), "there is no new one");
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "1");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("v"), "2").unwrap();
        swap(&new, &app).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "2");
        assert_eq!(
            std::fs::read_dir(&d.0).unwrap().count(),
            1,
            "nothing is left"
        );
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn only_a_whole_app_of_the_right_version_is_taken_out_of_the_image() {
        let d = dir("image");
        let app = d.0.join("in/Eomara AI.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/eomara-desktop")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{ID}</string><key>CFBundleExecutable</key><string>eomara-desktop</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>2.0.0</string></dict></plist>"#)).unwrap();
        let word = std::ffi::OsStr::new;
        let sign = [word("--force"), word("--sign"), word("-"), app.as_os_str()];
        run("/usr/bin/codesign", &sign).unwrap();
        let image = d.0.join("new.dmg");
        let make = [
            word("create"),
            word("-quiet"),
            word("-srcfolder"),
            d.0.join("in").into_os_string().leak(),
            image.as_os_str(),
        ];
        run("/usr/bin/hdiutil", &make).unwrap();
        let place = d.0.join("Applications/Eomara AI.app");
        std::fs::create_dir_all(&place).unwrap();
        assert_eq!(replaceable(&place), "yes");
        let e = unpack(&image, "2.0.1", &place).unwrap_err();
        assert!(e.contains("2.0.1"), "{e}");
        assert!(!beside(&place, "new").exists());
        assert!(unpack(&d.0.join("missing.dmg"), "2.0.0", &place).is_err());
        assert!(!std::fs::read_dir(&d.0).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("image-")
        }));
        let new = unpack(&image, "2.0.0", &place).unwrap();
        assert!(new.join("Contents/Info.plist").is_file());
        // Somebody changed the program after it was signed.
        std::fs::write(new.join("Contents/MacOS/eomara-desktop"), "other").unwrap();
        assert!(check(&new, "2.0.0").is_err());
    }
}
