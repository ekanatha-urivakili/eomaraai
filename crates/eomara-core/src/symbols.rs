//! What a source file defines: functions, types and methods, read with tree-sitter.
//!
//! Files in other languages are still searched, only without this knowledge.
use crate::{guard::clip, tools};
use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};
use tree_sitter::{Language, Node, Parser, Tree};

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub name: String,
    /// The first line of the definition, such as `pub fn open(path: &Path) -> R<Self> {`.
    pub head: String,
    pub line: usize,
    pub end: usize,
    pub depth: usize,
}

const KINDS: [&str; 24] = [
    "function_item",
    "function_signature_item",
    "struct_item",
    "enum_item",
    "union_item",
    "trait_item",
    "impl_item",
    "mod_item",
    "type_item",
    "macro_definition",
    "function_declaration",
    "generator_function_declaration",
    "class_declaration",
    "abstract_class_declaration",
    "method_definition",
    "interface_declaration",
    "type_alias_declaration",
    "enum_declaration",
    "function_definition",
    "class_definition",
    "method_declaration",
    "type_spec",
    "const_item",
    "static_item",
];

fn language(path: &str) -> Option<Language> {
    Some(match Path::new(path).extension()?.to_str()? {
        "rs" => tree_sitter_rust::LANGUAGE.into(),
        "ts" | "mts" | "cts" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        "js" | "jsx" | "mjs" | "cjs" => tree_sitter_javascript::LANGUAGE.into(),
        "py" => tree_sitter_python::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        _ => return None,
    })
}
fn parse(path: &str, text: &str) -> Option<Tree> {
    let mut p = Parser::new();
    p.set_language(&language(path)?).ok()?;
    p.parse(text, None)
}
pub fn of(path: &str, text: &str) -> Vec<Symbol> {
    let Some(tree) = parse(path, text) else {
        return vec![];
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    // A list instead of recursion, because a hostile file can be nested very deeply.
    let mut open = vec![(tree.root_node(), 0)];
    while let Some((n, depth)) = open.pop() {
        let mut inside = depth;
        if let Some(name) = name_of(n, text) {
            let line = n.start_position().row;
            out.push(Symbol {
                name,
                head: clip(lines.get(line).unwrap_or(&"").trim(), 160),
                line: line + 1,
                end: n.end_position().row + 1,
                depth,
            });
            inside += 1;
        }
        let mut c = n.walk();
        open.extend(n.named_children(&mut c).map(|x| (x, inside)));
    }
    out.sort_by_key(|s| (s.line, s.depth));
    out
}
fn name_of(n: Node, text: &str) -> Option<String> {
    let of = |field: &str| {
        n.child_by_field_name(field)
            .and_then(|x| x.utf8_text(text.as_bytes()).ok())
            .map(str::to_string)
    };
    if n.kind() == "impl_item" {
        return of("type");
    }
    if n.kind() == "variable_declarator" {
        // const save = async () => {}
        let v = n.child_by_field_name("value")?.kind();
        return ["arrow_function", "function_expression"]
            .contains(&v)
            .then(|| of("name"))?;
    }
    KINDS.contains(&n.kind()).then(|| of("name"))?
}
/// The line of the first syntax error that a change brings into a file that had none.
pub fn broken(path: &str, before: Option<&str>, after: &str) -> Option<usize> {
    if before
        .and_then(|b| parse(path, b))
        .is_some_and(|t| t.root_node().has_error())
    {
        return None;
    }
    let tree = parse(path, after)?;
    let mut n = tree.root_node();
    if !n.has_error() {
        return None;
    }
    loop {
        let mut c = n.walk();
        match n.children(&mut c).find(|x| x.has_error() || x.is_missing()) {
            Some(x) if !n.is_error() => n = x,
            _ => return Some(n.start_position().row + 1),
        }
    }
}
/// Cuts a file where definitions begin, so that a function stays in one piece. Returns the first line of each piece and its text.
pub fn pieces(path: &str, text: &str) -> Vec<(usize, String)> {
    const SMALL: usize = 40;
    const LARGE: usize = 80;
    let lines: Vec<&str> = text.lines().collect();
    let mut starts: BTreeSet<usize> = [0].into();
    for x in of(path, text).iter().filter(|s| s.depth < 2) {
        let mut at = x.line - 1;
        // Comments and attributes above belong to the definition.
        while at > 0
            && ["//", "#", "/*", "*", "@"]
                .iter()
                .any(|p| lines[at - 1].trim_start().starts_with(p))
        {
            at -= 1;
        }
        starts.insert(at);
    }
    let mut starts: Vec<usize> = starts.into_iter().collect();
    starts.push(lines.len());
    let mut out: Vec<(usize, usize)> = vec![];
    for w in starts.windows(2) {
        let (from, to) = (w[0], w[1]);
        match out.last_mut() {
            Some(last) if to - last.0 <= SMALL => last.1 = to,
            _ if to - from > LARGE => {
                out.extend((from..to).step_by(SMALL).map(|a| (a, (a + SMALL).min(to))))
            }
            _ => out.push((from, to)),
        }
    }
    out.into_iter()
        .filter(|(a, b)| a < b)
        .map(|(a, b)| (a + 1, lines[a..b].join("\n")))
        .collect()
}

/// All definitions of a folder.
pub struct Index {
    pub files: Vec<(String, Vec<Symbol>, String)>,
}
impl Index {
    pub fn read(root: &Path, at: &Path) -> Self {
        let (mut files, mut size) = (vec![], 0);
        for (name, text) in tools::texts(root, at) {
            if language(&name).is_none() {
                continue;
            }
            size += text.len();
            files.push((name.clone(), of(&name, &text), text));
            if size > 20_000_000 {
                break;
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        Self { files }
    }
    /// The outline of a folder, with less detail when it is large.
    pub fn map(&self) -> String {
        for depth in [2, 1, 0] {
            let mut out = String::new();
            for (name, list, _) in &self.files {
                out += &format!("{name}\n");
                if depth > 0 {
                    for x in list.iter().filter(|x| x.depth < depth) {
                        out += &format!("  {}{}: {}\n", "  ".repeat(x.depth), x.line, x.head);
                    }
                }
            }
            if out.len() <= 14_000 || depth == 0 {
                return if out.is_empty() {
                    "There is no code in a language that can be outlined (Rust, TypeScript, JavaScript, Python, Go).".into()
                } else if out.len() > 14_000 {
                    clip(&out, 14_000) + "\n[… name a path to see less]"
                } else {
                    out
                };
            }
        }
        unreachable!()
    }
    /// Where a name is defined and where it is used.
    pub fn find(&self, name: &str) -> String {
        let (mut defined, mut used) = (vec![], vec![]);
        for (file, list, text) in &self.files {
            let here: Vec<&Symbol> = list.iter().filter(|x| x.name == name).collect();
            for x in &here {
                let body: Vec<&str> = text
                    .lines()
                    .skip(x.line - 1)
                    .take((x.end + 1 - x.line).min(60))
                    .collect();
                defined.push(format!(
                    "--- {file}:{} to {}\n{}",
                    x.line,
                    x.end,
                    clip(&body.join("\n"), 3000)
                ));
            }
            used.extend(
                uses(text, name)
                    .filter(|(n, _)| !here.iter().any(|x| x.line == *n))
                    .map(|(n, l)| format!("{file}:{n}: {l}")),
            );
        }
        if defined.is_empty() && used.is_empty() {
            return format!("Nothing is named {name}. Try search_codebase.");
        }
        let count = used.len();
        used.truncate(40);
        let mut out = if defined.is_empty() {
            "It is not defined here.".into()
        } else {
            defined.truncate(4);
            defined.join("\n")
        };
        out += &format!("\n\nUsed in {count} other lines:\n{}", used.join("\n"));
        out
    }
    /// For a review: the head of everything that the changed lines name, and who uses what was changed.
    pub fn around(&self, path: &str, changed: &[usize], words: &str) -> String {
        let mut heads: HashMap<&str, Vec<String>> = HashMap::new();
        for (file, list, _) in &self.files {
            for x in list {
                heads
                    .entry(&x.name)
                    .or_default()
                    .push(format!("{file}:{}: {}", x.line, x.head));
            }
        }
        let named: BTreeSet<&str> = words
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| w.len() > 2)
            .collect();
        let mut out: Vec<String> = named
            .iter()
            .filter_map(|w| heads.get(w).filter(|l| l.len() <= 2))
            .flatten()
            .take(12)
            .cloned()
            .collect();
        let mine = self.files.iter().find(|f| f.0 == path);
        for x in mine
            .iter()
            .flat_map(|f| &f.1)
            .filter(|x| x.name.len() > 3 && changed.iter().any(|n| (x.line..=x.end).contains(n)))
            .take(6)
        {
            let calls: Vec<String> = self
                .files
                .iter()
                .flat_map(|(file, _, text)| uses(text, &x.name).map(move |u| (file, u)))
                .filter(|(file, u)| !(file.as_str() == path && (x.line..=x.end).contains(&u.0)))
                .take(3)
                .map(|(file, (n, l))| format!("{} is used in {file}:{n}: {l}", x.name))
                .collect();
            out.extend(calls);
        }
        clip(&out.join("\n"), 2400)
    }
}
/// The lines that hold a name as a whole word.
fn uses<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = (usize, String)> + 'a {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.lines()
        .enumerate()
        .filter(move |(_, l)| {
            !name.is_empty()
                && l.match_indices(name).any(|(at, _)| {
                    !word(l[..at].chars().next_back()) && !word(l[at + name.len()..].chars().next())
                })
        })
        .map(|(i, l)| (i + 1, clip(l.trim(), 160)))
}

#[cfg(test)]
mod tests {
    use super::*;
    const RUST: &str = "use a::b;\n\n/// Opens it.\n#[inline]\npub fn open(x: u8) -> u8 {\n    x\n}\nstruct Door;\nimpl Door {\n    fn close(&self) {\n        open(1);\n    }\n}\n";
    #[test]
    fn definitions_are_found_in_each_language() {
        let names = |p: &str, t: &str| {
            of(p, t)
                .into_iter()
                .map(|s| (s.name, s.line, s.depth))
                .collect::<Vec<_>>()
        };
        let n = |a: &str, l, d| (a.to_string(), l, d);
        assert_eq!(
            names("a.rs", RUST),
            [
                n("open", 5, 0),
                n("Door", 8, 0),
                n("Door", 9, 0),
                n("close", 10, 1)
            ]
        );
        assert_eq!(
            names(
                "a.ts",
                "export const save = async () => 1;\nclass A {\n  go() {}\n}\ninterface B { x: number }\nconst y = 2;"
            ),
            [n("save", 1, 0), n("A", 2, 0), n("go", 3, 1), n("B", 5, 0)]
        );
        assert_eq!(
            names("a.tsx", "function App() { return <p>hi</p>; }"),
            [n("App", 1, 0)]
        );
        assert_eq!(
            names("a.py", "class A:\n    def go(self):\n        pass\n"),
            [n("A", 1, 0), n("go", 2, 1)]
        );
        assert_eq!(
            names(
                "a.go",
                "package a\nfunc Open() {}\ntype Door struct{}\nfunc (d Door) Close() {}\n"
            ),
            [n("Open", 2, 0), n("Door", 3, 0), n("Close", 4, 0)]
        );
        assert!(names("a.txt", "fn x() {}").is_empty());
    }
    #[test]
    fn a_new_syntax_error_is_seen() {
        assert_eq!(
            broken("a.rs", Some("fn a() {}"), "fn a() {}\nfn b( {}"),
            Some(2)
        );
        assert_eq!(broken("a.rs", Some("fn a() {}"), "fn b() {}"), None);
        assert_eq!(
            broken("a.rs", Some("fn a( {}"), "fn b( {}"),
            None,
            "it was broken before"
        );
        assert_eq!(broken("a.txt", None, "fn b( {}"), None);
    }
    #[test]
    fn pieces_begin_at_definitions_and_lose_nothing() {
        let long: String = (0..6)
            .map(|i| {
                format!(
                    "/// Number {i}\nfn f{i}() {{\n{}}}\n",
                    "    x();\n".repeat(25)
                )
            })
            .collect();
        let p = pieces("a.rs", &long);
        assert!(p.iter().all(|(_, t)| t.starts_with("/// Number")), "{p:?}");
        let all: Vec<&str> = p.iter().map(|x| x.1.as_str()).collect();
        assert_eq!(all.join("\n"), long.trim_end());
        assert_eq!(pieces("a.txt", &"x\n".repeat(100)).len(), 3);
    }
    #[test]
    fn a_review_sees_heads_and_callers() {
        let file = |n: &str, t: &str| (n.to_string(), of(n, t), t.to_string());
        let x = Index {
            files: vec![
                file("a.rs", RUST),
                file("b.rs", "fn main() {\n    open(2);\n}\n"),
            ],
        };
        let t = x.around("a.rs", &[6], "    x.close()");
        assert!(t.contains("a.rs:10: fn close(&self) {"), "{t}");
        assert!(t.contains("open is used in b.rs:2: open(2);"), "{t}");
        assert!(
            x.find("open").contains("Used in 2 other lines"),
            "{}",
            x.find("open")
        );
        assert!(x.map().contains("a.rs\n  5: pub fn open(x: u8) -> u8 {"));
    }
}
