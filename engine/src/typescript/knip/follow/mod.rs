//! The config files knip goes on to read after a workspace's scripts and plugin config files name them
//! (`storeConfigFilePath` of `WorkspaceWorker.runPlugins`): each `config` input goes through `handleInput`, and a
//! file inside the workspace is kept for its plugin, either joining the plugin's own patterns when the plugin has not
//! run yet or read in the second pass that follows the plugins. A run with `--dir` as knip's only workspace.
pub(crate) mod handle;

#[cfg(test)]
mod tests;

use super::files::Globber;
use handle::{Handled, handle};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

pub struct Store<'a> {
    cwd: String,
    manifest: &'a Value,
    monorepo: bool,
    waiting: Vec<(String, Vec<String>)>,
    seen: BTreeMap<String, BTreeSet<String>>,
    pub pending: Vec<String>,
    /// Every config input given to `handleInput`, for the packages they name.
    pub handled: Vec<Value>,
    globber: OnceCell<Option<Globber>>,
}

impl<'a> Store<'a> {
    pub fn new(cwd: String, manifest: &'a Value, monorepo: bool) -> Store<'a> {
        let (waiting, seen, pending, handled) = (Vec::new(), BTreeMap::new(), Vec::new(), Vec::new());
        Store {
            cwd,
            manifest,
            monorepo,
            waiting,
            seen,
            pending,
            handled,
            globber: OnceCell::new(),
        }
    }

    /// The config files of one plugin already read, lent to one of its runs and given back with `keep_seen`.
    pub fn take_seen(&mut self, plugin: &str) -> BTreeSet<String> {
        self.seen.remove(plugin).unwrap_or_default()
    }

    pub fn keep_seen(&mut self, plugin: &str, seen: BTreeSet<String>) {
        self.seen.insert(plugin.to_string(), seen);
    }

    /// `storeConfigFilePath` for a `config` input whose `containingFile` is workspace-relative.
    pub fn store(&mut self, input: &Value) {
        let Some(plugin) = input["pluginName"].as_str() else {
            self.pending.push("config input without a plugin".to_string());
            return;
        };
        self.handled.push(input.clone());
        let Some(globber) = self.globber.get_or_init(|| Globber::new(&self.cwd)) else {
            return self.pending.push("gitignore".to_string());
        };
        let file = match handle(input, &self.cwd, self.manifest, globber) {
            Handled::File(file) => file,
            Handled::Nothing => return,
            Handled::Pending(reason) => return self.pending.push(reason.to_string()),
        };
        let Some(relative) = file.strip_prefix(&self.cwd).and_then(|rest| rest.strip_prefix('/')) else {
            return;
        };
        if self.monorepo {
            self.pending
                .push("config files in a workspace with workspaces".to_string());
            return;
        }
        if self.seen.get(plugin).is_some_and(|seen| seen.contains(relative)) {
            return;
        }
        match self.waiting.iter_mut().find(|(name, _)| name == plugin) {
            Some((_, files)) if files.iter().any(|known| known == relative) => {}
            Some((_, files)) => files.push(relative.to_string()),
            None => self.waiting.push((plugin.to_string(), vec![relative.to_string()])),
        }
    }

    /// The files stored for `plugin`, which are then no longer stored (`configFiles.delete`).
    pub fn take(&mut self, plugin: &str) -> Vec<String> {
        match self.waiting.iter().position(|(name, _)| name == plugin) {
            Some(index) => self.waiting.remove(index).1,
            None => Vec::new(),
        }
    }

    /// The first plugin that still has stored files, in the order knip's map keeps them, with its files.
    pub fn next(&mut self) -> Option<(String, Vec<String>)> {
        (!self.waiting.is_empty()).then(|| self.waiting.remove(0))
    }
}
