//! Plugin rules in the file passes: each rule gets a fresh instance of its plugin for each file it runs on, so no
//! state of one file reaches another and findings do not depend on which thread ran which file. A plugin that has
//! stopped on `MOST_STOPS` files in a run is not started again; each later file gets a row that says so. `view`
//! prints a file as plugins read it, for `tree --plugin-view`.
pub mod view;

use super::host::{Lines, Tree};
use super::{FUEL_PER_FILE, Instance, Plugin, Report};
use std::sync::atomic::Ordering;

/// How many files a plugin may stop on in one run before it is no longer started.
pub const MOST_STOPS: usize = 5;

/// One rule's plugin on one file: its instance, the fuel left, and why it stopped, if it did.
pub struct Session<'p> {
    plugin: &'p Plugin,
    instance: Option<Instance>,
    fuel: u64,
    pub stopped: Option<String>,
}

impl<'p> Session<'p> {
    pub fn begin(plugin: &'p Plugin) -> Session<'p> {
        Session {
            plugin,
            instance: None,
            fuel: FUEL_PER_FILE,
            stopped: None,
        }
    }

    fn stop(&mut self, why: String) {
        self.plugin.stops.fetch_add(1, Ordering::Relaxed);
        self.instance = None;
        self.stopped = Some(why);
    }

    /// The plugin's reports on a node its rule's match accepted, none once it has stopped on this file.
    pub fn check(
        &mut self,
        tree: &dyn Tree,
        lines: &Lines,
        captures: &[(String, Vec<u32>)],
        node: u32,
    ) -> Option<Vec<Report>> {
        if self.stopped.is_some() {
            return None;
        }
        if self.instance.is_none() {
            if self.plugin.retired(MOST_STOPS) {
                self.stopped = Some(format!(
                    "the plugin was not run: it stopped on {MOST_STOPS} other files of this run"
                ));
                return None;
            }
            match self.plugin.instance() {
                Ok(instance) => {
                    self.fuel -= instance.started.min(self.fuel);
                    self.instance = Some(instance);
                }
                Err(problem) => {
                    self.stop(format!("the plugin did not start: {problem}"));
                    return None;
                }
            }
        }
        let instance = self.instance.as_mut()?;
        match instance.check((tree, lines, captures), node, &mut self.fuel) {
            Ok(reports) => Some(reports),
            Err(problem) => {
                self.stop(format!("the plugin stopped: {problem}"));
                None
            }
        }
    }
}
