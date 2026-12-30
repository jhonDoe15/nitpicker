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

const HELPERS: [&str; 4] = ["test-utils", "test-util", "test-helpers", "test-support"];
const CAMEL_HELPERS: [&str; 4] = ["TestUtils", "TestUtil", "TestHelpers", "TestHelper"];

/// A folder or a file that only tests use.
fn is_test_helper(relative: &str) -> bool {
    let (folders, name) = relative
        .rsplit_once('/')
        .map_or(("", relative), |(folders, name)| (folders, name));
    let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
    folders.split('/').chain([stem]).any(|part| {
        let lower = part.to_ascii_lowercase().replace('_', "-");
        part == "spec"
            || HELPERS
                .iter()
                .any(|helper| lower == *helper || lower.ends_with(&format!("-{helper}")))
            || ["testutils", "testhelpers"].contains(&lower.as_str())
            || CAMEL_HELPERS.iter().any(|helper| part.ends_with(helper))
    })
}

fn considered(relative: &str) -> bool {
    has_extension(relative, EXTENSIONS)
        && !is_test_helper(relative)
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
        let Some(origin) = origins::of(&nodes, module, write.object) else {
            continue;
        };
        let asked = (
            origin.source,
            origin.export.clone(),
            origin.path.clone(),
            write.change.clone(),
        );
        let answer = answers
            .entry(asked)
            .or_insert_with(|| values::changed(module, &origin, &write.change));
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

pub fn check() -> Check<String> {
    let concerned = |text: &str| text.contains("import");
    Check {
        command: COMMAND,
        considered,
        concerned,
        found: |file| Some(rows(file.parsed)),
    }
}

pub fn run(args: &[String]) {
    each_file(args, &check());
}
