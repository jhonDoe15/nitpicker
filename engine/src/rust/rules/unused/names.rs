//! How often each wanted name is written in the files of a repository. Comment lines do not count, except code in a
//! doc comment, which runs as a test.
use super::ID;
use super::built::{Built, is_joined, plain};
use super::items::Item;
use crate::stated::settings::repository::{File, each_file, is_whole};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Files that repeat names without using them, or hold none.
const UNREAD: &[&str] = &[
    "lock", "snap", "svg", "map", "csv", "po", "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "woff", "woff2",
    "ttf", "otf", "pdf", "mp4", "webm", "zip", "gz", "wasm", "patch", "diff",
];
/// Where nitpicker writes its own reports, which name what it found.
const REPORTS: &str = "reports/quality/";
const MANIFESTS: &[&str] = &["Cargo.toml", "package.json", "pom.xml"];
const FENCES: &[&str] = &["```", "~~~"];
const CODE_INDENT: &str = "     ";

#[derive(Default)]
pub struct Names {
    written: HashMap<String, usize>,
    /// Wanted names in another writing style, such as `getUser` for `get_user`: outside Rust sources, and in them.
    styled: HashSet<String>,
    styled_in_rust: HashSet<String>,
    built: Built,
}

/// The names to look for, as they are and as `built::plain` makes them.
pub struct Wanted<'n> {
    names: HashSet<&'n str>,
    plain: HashSet<String>,
}

impl<'n> Wanted<'n> {
    pub fn new(names: impl Iterator<Item = &'n str>) -> Wanted<'n> {
        let names: HashSet<&str> = names.collect();
        let plain = names
            .iter()
            .filter(|name| is_joined(name))
            .map(|name| plain(name))
            .collect();
        Wanted { names, plain }
    }
}

/// The folder whose files may use the item: the git repository, or the one it is a submodule of. Without git, the
/// outermost folder with a manifest.
pub fn root_of(folder: &Path) -> PathBuf {
    let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let is_submodule = |root: &&Path| {
        std::fs::read_to_string(root.join(".git")).is_ok_and(|link| link.replace('\\', "/").contains("/modules/"))
    };
    let mut roots = folder.ancestors().filter(|root| root.join(".git").exists()).peekable();
    let nearest = roots.peek().copied();
    if let Some(root) = roots.find(|root| !is_submodule(root)).or(nearest) {
        return root.to_path_buf();
    }
    let packages = folder
        .ancestors()
        .filter(|root| MANIFESTS.iter().any(|file| root.join(file).is_file()));
    packages.last().map(Path::to_path_buf).unwrap_or(folder)
}

fn is_letter(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// The names in a line: an escape such as the `\n` of `"\nname"` belongs to no name.
fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split('\\').enumerate().flat_map(|(index, piece)| {
        let escaped = piece.chars().next().filter(|_| index > 0).map_or(0, char::len_utf8);
        piece[escaped..]
            .split(|letter| !is_letter(letter))
            .filter(|word| !word.is_empty())
    })
}

/// The lines of a Rust source that hold code.
fn code(text: &str) -> impl Iterator<Item = &str> {
    let mut in_example = false;
    text.lines().filter(move |line| {
        let line = line.trim_start();
        if !line.starts_with("//") {
            in_example = false;
            return true;
        }
        if !(line.starts_with("///") || line.starts_with("//!")) {
            return false;
        }
        if FENCES.iter().any(|fence| line.contains(fence)) {
            in_example = !in_example;
            return false;
        }
        in_example || line[3..].starts_with(CODE_INDENT)
    })
}

pub fn count(text: &str, name: &str) -> usize {
    code(text).flat_map(words).filter(|word| *word == name).count()
}

fn may_read(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    !UNREAD.contains(&extension)
}

fn is_report(file: &File) -> bool {
    file.path.starts_with(REPORTS) || file.path.contains(&format!("/{REPORTS}")) || file.text.contains(ID)
}

fn read(file: &File, wanted: &Wanted) -> Names {
    let mut found = Names::default();
    let is_rust = file.path.ends_with(".rs");
    if !is_rust && is_report(file) {
        return found;
    }
    let mut add = |line: &str| {
        for word in words(line).filter(|word| wanted.names.contains(word)) {
            *found.written.entry(word.to_string()).or_default() += 1;
        }
        for word in line
            .split(|letter| !(is_letter(letter) || letter == '-'))
            .filter(|word| is_joined(word))
        {
            let plain = plain(word);
            if wanted.plain.contains(&plain) && !wanted.names.contains(word) {
                if is_rust {
                    &mut found.styled_in_rust
                } else {
                    &mut found.styled
                }
                .insert(plain);
            }
        }
    };
    if is_rust {
        code(&file.text).for_each(&mut add);
        found.built.add(&code(&file.text).collect::<Vec<_>>().join("\n"));
    } else {
        file.text.lines().for_each(&mut add);
    }
    found
}

impl Names {
    /// `None` when a submodule is not checked out, so its uses cannot be seen.
    pub fn of(root: &Path, wanted: &Wanted) -> Option<Names> {
        if !is_whole(root) {
            return None;
        }
        let mut names = Names::default();
        for found in each_file(root, may_read, |file| read(&file, wanted)) {
            for (name, times) in found.written {
                *names.written.entry(name).or_default() += times;
            }
            names.styled.extend(found.styled);
            names.styled_in_rust.extend(found.styled_in_rust);
            names.built.join(found.built);
        }
        Some(names)
    }

    /// Whether the item is the only one that names it, and no macro or tool may build its name.
    pub fn only_in(&self, item: &Item) -> bool {
        let plain = plain(&item.name);
        let is_styled = self.styled.contains(&plain) || (self.built.converts && self.styled_in_rust.contains(&plain));
        self.written.get(&item.name) == Some(&item.own) && !is_styled && !self.built.may_be(&item.name)
    }
}
