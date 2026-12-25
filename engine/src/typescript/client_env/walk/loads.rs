//! What loading the modules of the browser loads with them, and which of them throw.
use super::super::apps::App;
use super::super::code::live::Want;
use super::super::code::load::memo::Memo;
use super::super::code::load::{self, Loaded};
use super::super::code::module::Module;
use super::findings::Crash;
use super::{Step, Walk, parsed};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::Modules;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

fn load_one(app: &App, memo: &Memo, file: &Path, process: bool, parsed: &ParsedFile) -> (Vec<Crash>, Vec<Loaded>) {
    let module = Module::of(parsed, app, process);
    if module.is_server_module() {
        return Default::default();
    }
    let server = match app.is_page(file, module.has_directive("use client")) {
        true => load::server::server_symbols(&module),
        false => HashSet::new(),
    };
    let crashes = load::throws(&module, app, memo, file, &server);
    (
        crashes.into_iter().filter_map(Crash::of).collect(),
        load::imports(&module, &server),
    )
}

impl Walk<'_> {
    /// Loads what the used modules load, and gives the modules that are imported only for what they do.
    pub(super) fn loads(&mut self) -> Vec<Step> {
        let mut queue: BTreeSet<(PathBuf, PathBuf, bool)> = self
            .used
            .iter()
            .map(|(file, (origin, process))| (origin.clone(), file.clone(), *process))
            .collect();
        let mut bare = Vec::new();
        while !queue.is_empty() {
            let level: Vec<_> = std::mem::take(&mut queue)
                .into_iter()
                .filter(|(_, file, _)| self.loaded.insert(file.clone()))
                .collect();
            let (app, project, memo) = (self.app, self.project, &self.memo);
            let answers: Vec<_> = level
                .par_iter()
                .map(|(_, file, process)| parsed(project, file, |parsed| load_one(app, memo, file, *process, parsed)))
                .collect();
            for ((origin, file, process), ((crashes, sources), lost)) in level.into_iter().zip(answers) {
                self.unread.extend(lost);
                self.crashes
                    .extend(crashes.into_iter().map(|crash| (origin.clone(), crash)));
                for Loaded { source, is_bare } in sources {
                    let Some(target) = Modules::shared().followed(&source, &file) else {
                        continue;
                    };
                    if !self.used.contains_key(&target) && self.packages.is_droppable(&target) {
                        continue;
                    }
                    if is_bare {
                        let want = Want {
                            is_effect: true,
                            ..Want::default()
                        };
                        bare.push(Step {
                            file: target.clone(),
                            want,
                            origin: origin.clone(),
                            process,
                        });
                    }
                    queue.insert((origin.clone(), target, process));
                }
            }
        }
        bare.retain(|step| {
            !self
                .asked
                .contains(&(step.file.clone(), step.want.clone(), step.process))
        });
        bare
    }
}
