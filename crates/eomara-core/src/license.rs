//! Which licence a project has, and what the person should know before its code is changed or used elsewhere.
//! This is a hint from the text of the file, and no legal advice.
use std::path::Path;

/// The short name of the licence in a folder, as SPDX writes it. `other` is a file that is not known here.
pub fn of(root: &Path) -> Option<&'static str> {
    let mut names: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            let n = n.to_lowercase();
            ["license", "licence", "copying", "unlicense"]
                .iter()
                .any(|p| n.starts_with(p))
        })
        .collect();
    names.sort();
    let text = crate::tools::text_file(&root.join(names.first()?))?;
    Some(known(&text))
}
fn known(text: &str) -> &'static str {
    // Only the beginning counts: the GPL names its relatives further down.
    let t = text
        .split_whitespace()
        .take(400)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let head = &t[..t.floor_char_boundary(300)];
    let v3 = head.contains("version 3");
    if head.contains("affero general public license") {
        "AGPL-3.0"
    } else if head.contains("lesser general public license") {
        if v3 { "LGPL-3.0" } else { "LGPL-2.1" }
    } else if head.contains("gnu general public license") {
        if v3 { "GPL-3.0" } else { "GPL-2.0" }
    } else if head.contains("mozilla public license") {
        "MPL-2.0"
    } else if head.contains("eclipse public license") {
        "EPL-2.0"
    } else if head.contains("european union public licence") {
        "EUPL-1.2"
    } else if head.contains("business source license") {
        "BUSL-1.1"
    } else if head.contains("apache license") {
        "Apache-2.0"
    } else if t.contains("permission is hereby granted, free of charge") {
        "MIT"
    } else if t.contains("permission to use, copy, modify, and/or distribute") {
        "ISC"
    } else if t.contains("redistribution and use in source and binary forms") {
        if t.contains("neither the name") {
            "BSD-3-Clause"
        } else {
            "BSD-2-Clause"
        }
    } else if t.contains("this is free and unencumbered software") {
        "Unlicense"
    } else {
        "other"
    }
}
/// What has to be said about a licence. Nothing for the ones that allow almost everything, and nothing for an own project.
pub fn note(license: Option<&str>, own: bool) -> Option<&'static str> {
    if own {
        return None;
    }
    Some(match license {
        None => {
            "This repository has no licence. You may look at it, but to use, change or pass on its code you need the permission of its owner."
        }
        Some(l) if l.starts_with("AGPL") => {
            "Changed versions have to stay under the same licence with their source, also when people only use them over a network."
        }
        Some(l) if l.starts_with("GPL") => {
            "When you pass on a program with this code, it has to be under the same licence with its source."
        }
        Some(l)
            if ["LGPL", "MPL", "EPL", "EUPL"]
                .iter()
                .any(|p| l.starts_with(p)) =>
        {
            "When you pass on changes to these files, they have to stay under the same licence with their source."
        }
        Some("BUSL-1.1") => {
            "This licence limits the use in production. Read its terms before you use the code."
        }
        Some("other") => {
            "The licence of this repository is not one that this app knows. Read it before you use the code elsewhere."
        }
        Some(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn licences_are_told_apart() {
        for (text, want) in [
            (
                "MIT License\n\nCopyright (c) 2026\n\nPermission is hereby granted, free of\ncharge, to any person",
                "MIT",
            ),
            (
                "GNU GENERAL PUBLIC LICENSE\n Version 3, 29 June 2007",
                "GPL-3.0",
            ),
            (
                "GNU AFFERO GENERAL PUBLIC LICENSE\n Version 3, 19 November 2007",
                "AGPL-3.0",
            ),
            (
                "GNU LESSER GENERAL PUBLIC LICENSE\n Version 2.1",
                "LGPL-2.1",
            ),
            ("Apache License\n Version 2.0, January 2004", "Apache-2.0"),
            ("All rights reserved.", "other"),
        ] {
            assert_eq!(known(text), want);
        }
    }
    #[test]
    fn only_what_matters_is_said() {
        assert!(note(None, false).unwrap().contains("no licence"));
        assert!(note(Some("GPL-3.0"), false).is_some());
        assert!(note(Some("other"), false).is_some());
        for l in ["MIT", "Apache-2.0", "BSD-3-Clause"] {
            assert!(note(Some(l), false).is_none(), "{l}");
        }
        assert!(note(None, true).is_none() && note(Some("AGPL-3.0"), true).is_none());
    }
}
