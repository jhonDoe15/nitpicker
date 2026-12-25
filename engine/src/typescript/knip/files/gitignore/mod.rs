//! knip's gitignore handling (`findAndParseGitignores`, `getGitIgnoredHandler`): the `.gitignore` files above the
//! workspace up to the git root, `.git/info/exclude`, the workspace's own and every nested one the walk reaches,
//! converted to picomatch globs as knip converts them, the globs each folder adds to its globs' `ignore`, and the
//! matcher knip asks whether a file is ignored.
use super::paths::{dirname, join, relative};

mod convert;
mod reader;

use crate::typescript::knip::picomatch::{Matcher, Options, Set, js_trim};
use std::collections::HashSet;

pub const GLOBAL_IGNORES: [&str; 2] = ["**/node_modules", ".git/!(hooks)"];

/// What knip read: every ignore and unignore glob, and per folder the globs its globs ignore.
pub struct Gitignores {
    pub unignores: Ordered,
    pub per_dir: Vec<(String, Ordered, Ordered)>,
    matcher: Set,
    unmatcher: Option<Set>,
}

#[derive(Default, Clone)]
pub struct Ordered {
    pub items: Vec<String>,
    seen: HashSet<String>,
}

impl Ordered {
    pub(super) fn add(&mut self, item: &str) -> bool {
        if self.seen.insert(item.to_string()) {
            self.items.push(item.to_string());
            return true;
        }
        false
    }

    pub(super) fn has(&self, item: &str) -> bool {
        self.seen.contains(item)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub(super) fn remove(&mut self, item: &str) {
        if self.seen.remove(item) {
            self.items.retain(|kept| kept != item);
        }
    }
}

pub(super) struct Reader<'a> {
    pub(super) cwd: &'a str,
    pub(super) ignores: Ordered,
    pub(super) unignores: Ordered,
    pub(super) per_dir: Vec<(String, Ordered, Ordered)>,
    pub(super) seen_files: HashSet<String>,
    pub(super) compiled_ignores: Vec<Matcher>,
    pub(super) compiled_unignores: Vec<Matcher>,
}

impl Gitignores {
    /// Reads them for the workspace `cwd` (an absolute real path), knip's only workspace. `None` when a file or glob
    /// cannot be read exactly.
    pub fn read(cwd: &str) -> Option<Gitignores> {
        let mut reader = Reader {
            cwd,
            ignores: Ordered::default(),
            unignores: Ordered::default(),
            per_dir: Vec::new(),
            seen_files: HashSet::new(),
            compiled_ignores: Vec::new(),
            compiled_unignores: Vec::new(),
        };
        for pattern in GLOBAL_IGNORES {
            reader.ignores.add(pattern);
        }
        for file in ancestor_gitignores(cwd) {
            reader.add_file(&file, None)?;
        }
        if let Some(git_dir) = git_dir(cwd) {
            let exclude = join(&git_dir, "info/exclude");
            if is_file(&exclude) {
                reader.add_file(&exclude, Some(cwd))?;
            }
        }
        let root = join(cwd, ".gitignore");
        if is_file(&root) {
            reader.add_file(&root, None)?;
        }
        reader.walk(cwd)?;
        reader.drop_shadowed()?;
        let opts = Options::new(false, false);
        let expanded = |set: &Ordered| expand(&set.items);
        let matcher = Set::new(&expanded(&reader.ignores), &[] as &[String], opts)?;
        let unmatcher = if reader.unignores.len() > 0 {
            Some(Set::new(&expanded(&reader.unignores), &[] as &[String], opts)?)
        } else {
            None
        };
        Some(Gitignores {
            unignores: reader.unignores,
            per_dir: reader.per_dir,
            matcher,
            unmatcher,
        })
    }

    /// knip's `isGitIgnored` for an absolute path.
    pub fn is_ignored(&self, cwd: &str, path: &str) -> Option<bool> {
        let relative = relative(cwd, path);
        if !self.matcher.is_match(&relative)? {
            return Some(false);
        }
        match &self.unmatcher {
            Some(unmatcher) => Some(!unmatcher.is_match(&relative)?),
            None => Some(true),
        }
    }

    pub fn reconciles(&self) -> bool {
        self.unignores.len() > 0
    }

    /// The globs a glob in `dir` ignores, after knip's `**/node_modules` and `.git/!(hooks)`.
    pub fn glob_ignores(&self, dir: &str) -> Vec<String> {
        let mut out: Vec<String> = GLOBAL_IGNORES.iter().map(|pattern| pattern.to_string()).collect();
        let mut current = dir.to_string();
        loop {
            if let Some((_, ignores, _)) = self.per_dir.iter().find(|(key, _, _)| *key == current) {
                out.extend(ignores.items.iter().cloned());
            }
            let parent = dirname(&current);
            if parent == current || parent == "." {
                break;
            }
            current = parent;
        }
        out.retain(|pattern| !pattern.is_empty());
        out
    }
}

/// `expandIgnorePatterns`.
pub fn expand(patterns: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for pattern in patterns {
        out.push(pattern.clone());
        if pattern != "*" && pattern != "**" {
            out.push(format!("{pattern}/**"));
        }
    }
    out
}

pub(super) fn is_file(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

fn is_dir(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn is_git_root(dir: &str) -> bool {
    let git = join(dir, ".git");
    is_dir(&git) || is_file(&git)
}

fn git_dir(cwd: &str) -> Option<String> {
    let git = join(cwd, ".git");
    if is_dir(&git) {
        return Some(git);
    }
    if is_file(&git) {
        let text = crate::engine::encoding::read_typescript(&git).ok()?;
        let target = js_trim(&text).strip_prefix("gitdir:")?.trim_start_matches(is_js_space);
        if target.is_empty() || target.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
            return None;
        }
        return Some(join(cwd, target));
    }
    None
}

fn ancestor_gitignores(cwd: &str) -> Vec<String> {
    let mut found = Vec::new();
    if is_git_root(cwd) {
        return found;
    }
    let mut dir = dirname(cwd);
    loop {
        let file = join(&dir, ".gitignore");
        if is_file(&file) {
            found.push(file);
        }
        if is_git_root(&dir) {
            break;
        }
        let previous = dir.clone();
        dir = dirname(&previous);
        if previous == dir || dir == "." {
            break;
        }
    }
    found
}

fn is_js_space(char: char) -> bool {
    js_trim(char.encode_utf8(&mut [0; 4])).is_empty()
}
