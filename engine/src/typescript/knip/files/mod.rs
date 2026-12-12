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
use serde_json::{Value, json};

pub struct Globber {
    cwd: String,
    gitignores: Gitignores,
}

impl Globber {
    /// For the workspace `cwd`, an absolute real path; `None` when its gitignore files cannot be read exactly.
    pub fn new(cwd: &str) -> Option<Globber> {
        Some(Globber { cwd: cwd.to_string(), gitignores: Gitignores::read(cwd)? })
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
            GLOBAL_IGNORES.iter().map(|pattern| pattern.to_string()).collect()
        };
        ignore.extend(negated.iter().map(|pattern| pattern[1..].to_string()));
        let mut paths = crawl::glob(&self.cwd, &positive, &ignore)?;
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
        self.gitignores.is_ignored(&self.cwd, path)
    }
}

/// `typescript-knip-glob`: one JSON request per stdin line, `{"cwd", "patterns", "gitignore", "ignored"}`, answered
/// with `{"paths", "ignored"}`: the glob's sorted absolute paths and per path of `ignored` whether knip calls it
/// gitignored (`null` where this port cannot answer).
pub fn run_lines() {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-knip-glob: {problem}")));
        let request: Value = serde_json::from_str(&line).unwrap_or_default();
        let cwd = request["cwd"].as_str().unwrap_or("");
        let strings = |key: &str| -> Vec<String> {
            request[key].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
        };
        let globber = Globber::new(cwd);
        let paths = globber.as_ref().and_then(|g| g.glob(cwd, &strings("patterns"), request["gitignore"] != false));
        let ignored: Vec<Option<bool>> =
            strings("ignored").iter().map(|path| globber.as_ref().and_then(|g| g.is_ignored(path))).collect();
        println!("{}", json!({ "paths": paths, "ignored": ignored }));
    }
}
