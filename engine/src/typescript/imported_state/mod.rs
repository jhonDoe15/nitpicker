//! `no-imported-state-change`: an object, array or class that another module of the project exports and this one
//! changes while it runs.
mod classes;
mod exports;
mod origins;
mod values;
mod writes;

use crate::typescript::EXTENSIONS;
use crate::typescript::ParsedFile;
use crate::typescript::row_fetches::find::Module;
use crate::typescript::rules::modules::load_effects::is_test_setup_file;
use crate::typescript::rules::support::composition_root::is_composition_root_path;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use std::collections::{BTreeMap, HashMap, HashSet};

const COMMAND: &str = "no-imported-state-change";
const SUPPORT: [&str; 6] = [".stories.", ".d.ts", "__mocks__", "__mock__", "/mocks/", ".mock."];

fn considered(relative: &str) -> bool {
    has_extension(relative, EXTENSIONS)
        && !SUPPORT.iter().any(|sign| relative.contains(sign))
        && !is_test_setup_file(relative)
        && !is_composition_root_path(relative)
}

fn rows(parsed: &ParsedFile) -> BTreeMap<u32, String> {
    let module = Module::of(parsed);
    let nodes = Nodes::of(module.program);
    let mut told = HashSet::new();
    let mut answers = HashMap::new();
    let mut rows = BTreeMap::new();
    for write in writes::all(&nodes) {
        let Some(origin) = origins::of(&nodes, module, write.object) else { continue };
        let asked = (origin.source, origin.export.clone(), origin.path.clone(), write.change.clone());
        let answer = answers.entry(asked).or_insert_with(|| values::changed(module, &origin, &write.change));
        let Some(changed) = answer.clone() else { continue };
        if told.insert(changed) {
            let message = format!(
                "`{}` belongs to `{}`, and changing it here changes it for every module that uses it. Let that module \
                 change it through a function it exports, or work on a copy.",
                origin.name, origin.source,
            );
            rows.insert(write.at, message);
        }
    }
    rows
}

pub fn run(args: &[String]) {
    let concerned = |text: &str| text.contains("import");
    each_file(COMMAND, args, Check { considered, concerned, found: |parsed| Some(rows(parsed)) });
}
