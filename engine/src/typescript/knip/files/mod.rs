//! The files knip's globs find in a workspace: knip's `_glob` (globs taken from the workspace folder, a trailing
//! production `!` dropped, negated globs as ignores, gitignored files left out as knip leaves them out) on a port of
//! tinyglobby and of knip's gitignore reading. Only one workspace, knip's `cwd`, is covered.
mod crawl;
pub mod gitignore;
pub mod paths;

#[cfg(test)]
mod tests;

use gitignore::{GLOBAL_IGNORES, Gitignores};
use paths::{join, relative};
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    /// The workspaces read so far: a report reads its gitignore files for the plugins and for its own globs.
    static KNOWN: RefCell<HashMap<String, Option<Rc<Globber>>>> = RefCell::default();
}

pub struct Globber {
    cwd: String,
    gitignores: Gitignores,
    /// Every glob of a report asks about the same files again.
    ignored: RefCell<FxHashMap<String, bool>>,
}

/// knip's `_syncGlob`: `patterns`, a negated one leaving out what it matches, without names that start with a dot and
/// whatever the gitignore files say.
pub fn sync_glob(cwd: &str, patterns: &[String]) -> Option<Vec<String>> {
    crawl::glob(cwd, patterns, &[], false)
}

/// Forgets the folders read so far.
#[cfg(test)]
pub fn forget() {
    KNOWN.take();
    crawl::forget();
}

impl Globber {
    /// For the workspace `cwd`, an absolute real path; `None` when its gitignore files cannot be read exactly.
    pub fn of(cwd: &str) -> Option<Rc<Globber>> {
        if let Some(known) = KNOWN.with_borrow(|known| known.get(cwd).cloned()) {
            return known;
        }
        let globber = Gitignores::read(cwd).map(|gitignores| {
            Rc::new(Globber {
                cwd: cwd.to_string(),
                gitignores,
                ignored: RefCell::default(),
            })
        });
        KNOWN.with_borrow_mut(|known| known.insert(cwd.to_string(), globber.clone()));
        globber
    }

    /// knip's `_glob({ cwd, dir, patterns, gitignore, label })`: absolute paths, sorted.
    pub fn glob(&self, dir: &str, patterns: &[String], gitignore: bool) -> Option<Vec<String>> {
        if patterns.is_empty() {
            return Some(Vec::new());
        }
        let from = relative(&self.cwd, dir);
        let mut prepared: Vec<String> = Vec::new();
        for pattern in patterns {
            let unbanged = pattern.strip_prefix('!').unwrap_or(pattern);
            let prepended = if unbanged.starts_with('/') {
                pattern.clone()
            } else if let Some(negated) = pattern.strip_prefix('!') {
                format!("!{}", join(&from, negated))
            } else {
                join(&from, pattern)
            };
            let prepared_pattern = prepended.strip_suffix('!').unwrap_or(&prepended).to_string();
            if !prepared_pattern.is_empty() && !prepared.contains(&prepared_pattern) {
                prepared.push(prepared_pattern);
            }
        }
        if prepared.iter().all(|pattern| pattern.starts_with('!')) {
            return Some(Vec::new());
        }
        let (negated, positive): (Vec<String>, Vec<String>) = prepared.into_iter().partition(|p| p.starts_with('!'));
        let mut ignore: Vec<String> = if gitignore {
            self.gitignores.glob_ignores(dir)
        } else {
            GLOBAL_IGNORES.iter().map(ToString::to_string).collect()
        };
        ignore.extend(negated.iter().map(|pattern| pattern[1..].to_string()));
        let mut paths = crawl::glob(&self.cwd, &positive, &ignore, true)?;
        if gitignore && self.gitignores.reconciles() {
            let mut kept = Vec::new();
            for path in paths {
                if !self.is_ignored(&path)? {
                    kept.push(path);
                }
            }
            paths = kept;
        }
        paths.sort();
        Some(paths)
    }

    /// knip's `isGitIgnored` for an absolute path.
    pub fn is_ignored(&self, path: &str) -> Option<bool> {
        if let Some(answer) = self.ignored.borrow().get(path) {
            return Some(*answer);
        }
        let answer = self.gitignores.is_ignored(&self.cwd, path)?;
        self.ignored.borrow_mut().insert(path.to_string(), answer);
        Some(answer)
    }
}
