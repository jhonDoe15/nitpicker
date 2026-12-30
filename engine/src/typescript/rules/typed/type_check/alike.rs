//! Whether the program of a type check says the same about a lint program's files as that program does. It holds them
//! all and more; the files it adds must be modules that change nothing outside themselves.
use crate::typescript::typed::global_types;
use crate::typescript::types::server::{Project, Server};
use crate::typescript::types::session::Session;
use rustc_hash::FxHashSet;
use serde_json::Value;
use tsrs_ast::{SourceFile, is_external_or_common_js_module, try_get_ambient_module_name_from_symbol_name};
use tsrs_compiler::Program;
use tsrs_core::P;

/// What a lint program holds.
pub struct Facts {
    files: Vec<String>,
    options: Value,
    /// Every module name its files import or augment.
    named: FxHashSet<String>,
}

fn module_names(program: &'static Program) -> FxHashSet<String> {
    let files = program.get_source_files().iter();
    files
        .flat_map(|file| file.imports().iter().chain(file.module_augmentations()))
        .map(|name| name.text().to_string())
        .collect()
}

/// `None` when another compiler than the linked one opened the session.
pub fn facts(session: &mut Session) -> Option<Facts> {
    let named = session.server.lent(|program, _| module_names(program))?.ok()?;
    Some(Facts {
        files: session.files.clone(),
        options: shared_options(&session.project),
        named,
    })
}

/// The options without the path of the config that gave them.
fn shared_options(project: &Project) -> Value {
    let mut options = project.options.clone();
    if let Some(options) = options.as_object_mut() {
        options.remove("configFilePath");
    }
    options
}

/// Why the file can change what others mean: the checker merges its globals, its augmentations or its ambient modules
/// into every file. An ambient module that nobody imports merges with nothing.
fn reach(file: P<SourceFile>, named: &FxHashSet<String>) -> Option<&'static str> {
    if !file.module_augmentations().is_empty() {
        return Some("augments a module or the globals");
    }
    if !file.pattern_ambient_modules().is_empty() {
        return Some("declares modules by a pattern");
    }
    if file.global_exports().is_some_and(|exports| !exports.keys().is_empty()) {
        return Some("exports a global name");
    }
    if is_external_or_common_js_module(file) {
        return None;
    }
    let is_unnamed = |symbol: &str| {
        try_get_ambient_module_name_from_symbol_name(symbol)
            .is_some_and(|module| !named.contains(module.trim_matches('"')))
    };
    let locals = file.locals()?;
    (!locals.keys().into_iter().all(is_unnamed)).then_some("declares globals or a module that is imported")
}

fn misfit(program: &'static Program, extra: &[String], facts: &Facts) -> Option<String> {
    for name in extra {
        let Some(file) = program.get_source_file(name) else {
            return Some(format!("{name} is not in the program"));
        };
        if let Some(reason) = reach(file, &facts.named) {
            return Some(format!("{name} {reason}"));
        }
    }
    let shared = facts.files.iter().filter_map(|name| program.get_source_file(name));
    shared
        .filter(|file| !program.get_include_processor_diagnostics(*file).is_empty())
        .map(|file| format!("{} is included in conflicting ways", file.file_name()))
        .next()
}

/// The files the check's program adds, or why it says something else about the files of the lint program.
pub fn extra_files(
    server: &mut Server,
    (project, files): (&Project, &[String]),
    facts: &Facts,
) -> Result<Vec<String>, String> {
    if shared_options(project) != facts.options {
        return Err("its compiler options differ".to_string());
    }
    let known: FxHashSet<&String> = facts.files.iter().collect();
    if !files.iter().filter(|file| known.contains(file)).eq(&facts.files) {
        return Err("it lacks files of the lint project or holds them in another order".to_string());
    }
    if global_types::needed(&project.options, files) {
        return Err("it is asked for global diagnostics".to_string());
    }
    let extra: Vec<String> = files.iter().filter(|file| !known.contains(file)).cloned().collect();
    let misfit = server
        .lent(|program, _| misfit(program, &extra, facts))
        .ok_or("another compiler than the linked one opened it")??;
    misfit.map_or(Ok(extra), Err)
}

/// Whether the lint program holds every one of these root files, and with them all that they import.
pub fn holds_roots(facts: &Facts, roots: &[String]) -> bool {
    let known: FxHashSet<&String> = facts.files.iter().collect();
    roots.iter().all(|root| known.contains(root))
}
