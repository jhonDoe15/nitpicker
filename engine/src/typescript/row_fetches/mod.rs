//! `list-item-fetch`: a list renders a component for each entry and that component asks for the entry's data itself,
//! so a list of 100 sends 100 requests. The list and the fetch are usually in different files.
mod fetch;
pub mod find;
pub mod render;
mod value;
pub(crate) mod walk;

use crate::typescript::ParsedFile;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use find::{Callable, Module, default_function, resolve};
use std::collections::BTreeMap;
use walk::{Frame, Site, Walk, bind_parameters};

const COMMAND: &str = "list-item-fetch";
const EXTENSIONS: [&str; 2] = ["tsx", "jsx"];

fn considered(relative: &str) -> bool {
    has_extension(relative, &EXTENSIONS) && !relative.contains(".stories.") && !relative.contains("__mocks__")
}

/// The names of the functions a module declares at its top level.
pub fn declared_names(parsed: &ParsedFile) -> Vec<String> {
    let semantic = parsed.semantic();
    let scoping = semantic.scoping();
    let own = scoping
        .iter_bindings_in(scoping.root_scope_id())
        .filter(|id| !scoping.symbol_flags(*id).is_import());
    let mut names: Vec<String> = own.map(|id| scoping.symbol_name(id).to_string()).collect();
    names.sort();
    names
}

fn component(walk: &mut Walk, module: Module, found: Module, name: &str, callable: Callable) {
    if found.path != module.path {
        return;
    }
    let mut env = std::collections::HashMap::new();
    let props = value::Bound::Record(Default::default(), value::Value::other());
    bind_parameters(&mut env, callable, &[props]);
    let mut frame = Frame::new(found, name, env, false);
    walk.body(&mut frame, callable.body);
}

/// The lists of the file whose rows fetch, or nothing to say when there is too much to read.
fn sites(parsed: &ParsedFile) -> Option<BTreeMap<u32, String>> {
    let module = Module::of(parsed);
    if module.batches() {
        return Some(BTreeMap::new());
    }
    let mut walk = Walk::of(module.path);
    for name in declared_names(parsed) {
        resolve(module, &name, &mut |found, callable| {
            component(&mut walk, module, found, &name, callable);
        });
    }
    default_function(module, &mut |found, callable| {
        component(&mut walk, module, found, "default", callable);
    });
    if walk.exhausted {
        return None;
    }
    if walk.batched {
        return Some(BTreeMap::new());
    }
    let mut found: Vec<(u32, String)> = walk
        .sites
        .into_iter()
        .map(|site| (site.hit.at, message(&site)))
        .collect();
    found.sort();
    found.dedup_by_key(|(at, _)| *at);
    Some(found.into_iter().collect())
}

fn message(Site { list, hit }: &Site) -> String {
    let through = if hit.component == hit.row {
        String::new()
    } else {
        format!(" in `{}`", hit.component)
    };
    format!(
        "`{}` is rendered for each entry of `{list}`, and `{}`{through} fetches with `{}`, so the list sends a request \
         for each entry. Fetch them in one request above the list and pass the results down.",
        hit.row, hit.hook, hit.path,
    )
}

pub fn check() -> Check<String> {
    let concerned = |text: &str| text.contains(".map(") || text.contains(".flatMap(");
    Check {
        command: COMMAND,
        considered,
        concerned,
        found: |file| sites(file.parsed),
    }
}

pub fn run(args: &[String]) {
    each_file(args, &check());
}
