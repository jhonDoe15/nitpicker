//! Names a reference must carry to stand for a project type or a module constant. A name outside these sets
//! cannot resolve to one, so its symbol is not asked for.
use super::syntax::{T, descendants, has_modifier, name_of, own_text};
use super::{Cx, Found};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as K;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use std::rc::Rc;

#[derive(Default)]
pub struct Names {
    pub entries: HashSet<String>,
    constants_by_file: HashMap<u32, HashSet<String>>,
    script_constants: HashSet<String>,
    bound_by_file: HashMap<u32, Rc<HashSet<String>>>,
}

const MODULE_STATEMENTS: [u32; 3] = [K::IMPORT_DECLARATION, K::EXPORT_DECLARATION, K::EXPORT_ASSIGNMENT];
const BINDINGS: [u32; 4] = [
    K::IMPORT_CLAUSE,
    K::IMPORT_SPECIFIER,
    K::NAMESPACE_IMPORT,
    K::IMPORT_EQUALS_DECLARATION,
];

/// Whether the file may be a script, whose top-level declarations are global. A file with an import or an
/// export is a module; any other file is taken as a script, whatever `moduleDetection` says.
pub fn may_be_script(t: T) -> bool {
    !t.listed(ROOT, "statements").into_iter().any(|statement| {
        MODULE_STATEMENTS.contains(&t.kind(statement)) || has_modifier(t, statement, K::EXPORT_KEYWORD)
    })
}

/// Records the module constants of an owned file.
pub fn add_constants(cx: &mut Cx, file: u32, constants: Vec<String>) {
    let script = may_be_script(&cx.table(file));
    let names = &mut cx.registry.names;
    if script {
        names.script_constants.extend(constants.iter().cloned());
    }
    names.constants_by_file.insert(file, constants.into_iter().collect());
}

/// The local names imports bind anywhere in a file, whatever module they name.
fn bound_names(cx: &mut Cx, file: u32) -> Found<Rc<HashSet<String>>> {
    if let Some(known) = cx.registry.names.bound_by_file.get(&file) {
        return Ok(Rc::clone(known));
    }
    let table = cx.table(file);
    let t = &*table;
    let names: HashSet<String> = descendants(t, ROOT)
        .into_iter()
        .filter(|node| BINDINGS.contains(&t.kind(*node)))
        .filter_map(|node| name_of(t, node))
        .map(|name| own_text(t, name))
        .collect();
    let names = Rc::new(names);
    cx.registry.names.bound_by_file.insert(file, Rc::clone(&names));
    Ok(names)
}

/// Whether a plain type name in a file may stand for a project type: it is the name of one, or an import binds it.
pub fn may_name_entry(cx: &mut Cx, file: u32, name: &str) -> Found<bool> {
    Ok(cx.registry.names.entries.contains(name) || bound_names(cx, file)?.contains(name))
}

/// Whether a name in a file may read a module constant: one of this file, a global one of a script, or an import.
pub fn may_name_constant(cx: &mut Cx, file: u32, name: &str) -> Found<bool> {
    let names = &cx.registry.names;
    if names.script_constants.contains(name)
        || names
            .constants_by_file
            .get(&file)
            .is_some_and(|constants| constants.contains(name))
    {
        return Ok(true);
    }
    Ok(bound_names(cx, file)?.contains(name))
}
