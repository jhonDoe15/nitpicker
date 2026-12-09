//! Plugin rules in the file passes: each thread keeps one instance of each plugin and lends it to one rule on one
//! file at a time. An instance that stops is dropped, and the next file of that thread gets a fresh one.
use super::host::{Lines, Tree};
use super::{Instance, Plugin, Report, FUEL_PER_FILE};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static INSTANCES: RefCell<HashMap<usize, Instance>> = RefCell::new(HashMap::new());
}

/// One rule's plugin on one file: the instance it borrowed, the fuel left, and why it stopped, if it did.
pub struct Session<'p> {
    plugin: &'p Plugin,
    instance: Option<Instance>,
    fuel: u64,
    pub stopped: Option<String>,
}

impl<'p> Session<'p> {
    pub fn begin(plugin: &'p Plugin) -> Session<'p> {
        Session { plugin, instance: None, fuel: FUEL_PER_FILE, stopped: None }
    }

    /// The plugin's reports on a node its rule's match accepted, none once it has stopped on this file.
    pub fn check(&mut self, tree: &dyn Tree, lines: &Lines, captures: &[(String, Vec<u32>)], node: u32) -> Option<Vec<Report>> {
        if self.stopped.is_some() {
            return None;
        }
        if self.instance.is_none() {
            let pooled = INSTANCES.with(|pool| pool.borrow_mut().remove(&self.plugin.id));
            match pooled.map_or_else(|| self.plugin.instance(), Ok) {
                Ok(instance) => self.instance = Some(instance),
                Err(problem) => {
                    self.stopped = Some(format!("the plugin did not start: {problem}"));
                    return None;
                }
            }
        }
        let instance = self.instance.as_mut()?;
        match instance.check((tree, lines, captures), node, &mut self.fuel) {
            Ok(reports) => Some(reports),
            Err(problem) => {
                self.instance = None;
                self.stopped = Some(format!("the plugin stopped: {problem}"));
                None
            }
        }
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        if let Some(instance) = self.instance.take() {
            let _ = INSTANCES.try_with(|pool| pool.borrow_mut().insert(self.plugin.id, instance));
        }
    }
}

/// The text a report's captures give `$NAME` in a message, else the text of the match's capture.
pub fn captured<'r>(report: &'r Report, name: &str) -> Option<&'r str> {
    report.captures.iter().find(|(seen, _)| seen == name).map(|(_, value)| value.as_str())
}
