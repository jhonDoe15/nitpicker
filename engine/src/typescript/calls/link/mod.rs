pub(in crate::typescript) mod exports;
mod installed;
mod outside;
mod patterns;
mod settle;

use super::Request;
use super::scan::{Found, Import, Scanned};
use crate::context::calls::{Call, Facts, LibraryCall};
use crate::typescript::context::module::Export;
use exports::{Project, Target, package_of};
use std::collections::{HashMap, HashSet};

/// Members of every function that call it or hand it on.
const BORROWED: [&str; 3] = ["bind", "call", "apply"];

struct Verdicts {
    reasons: HashMap<(usize, usize), &'static str>,
    names: HashSet<String>,
}

impl Verdicts {
    fn refuse(&mut self, function: (usize, usize), reason: &'static str) {
        self.reasons.entry(function).or_insert(reason);
    }
}

fn import(
    project: &Project,
    from: usize,
    found: &Import,
    verdicts: &mut Verdicts,
    calls: &mut HashMap<(usize, usize), Vec<Call>>,
    library: &mut Vec<LibraryCall>,
) {
    let mut target = project.target(from, &found.source);
    let mut imported = found.imported.as_ref();
    if let (Target::Project(targets), Some(name)) = (&target, imported)
        && let Some(whole) = targets.iter().find_map(|at| project.namespace(*at, name))
    {
        target = Target::Project(whole.clone());
        imported = None;
    }
    for (member, used) in &found.uses {
        if let (Target::Project(targets), Some(name), Some(member)) = (&target, imported, member)
            && BORROWED.contains(&member.as_str())
            && let Some(function) = targets.iter().find_map(|at| project.function(*at, name))
        {
            verdicts.refuse(function, "used as a value");
            continue;
        }
        let name = match imported {
            Some(imported) => member.is_none().then(|| imported.clone()),
            None => member.clone(),
        };
        match (&target, used) {
            (Target::Library, Found::Call(call, constructs)) => {
                let mut call = (**call).clone();
                project.settle(from, &mut call);
                let member = member.clone().or_else(|| found.imported.clone()).unwrap_or_default();
                let package = package_of(&found.source);
                library.push(LibraryCall {
                    package,
                    member,
                    constructs: *constructs,
                    call,
                });
            }
            (Target::Library, _) => {}
            (Target::Unknown, _) => match name.or_else(|| found.imported.clone()) {
                Some(name) if name == "default" => {
                    verdicts.names.insert(default_of(&found.source));
                }
                Some(name) => {
                    verdicts.names.insert(name);
                }
                None => {}
            },
            (Target::Project(targets), used) => {
                let function = name
                    .as_ref()
                    .and_then(|name| targets.iter().find_map(|at| project.function(*at, name)));
                match (function, used) {
                    (Some(function), Found::Call(call, false)) => {
                        let mut call = (**call).clone();
                        project.settle(from, &mut call);
                        calls.entry(function).or_default().push(call);
                    }
                    (Some(function), Found::Value(reason)) => verdicts.refuse(function, reason),
                    (Some(function), _) => verdicts.refuse(function, "used as a value"),
                    (None, _) if imported.is_none() && member.is_none() => {
                        for function in targets.iter().flat_map(|at| project.all_shown(*at)) {
                            verdicts.refuse(function, "its module is used as a whole");
                        }
                    }
                    (None, _) => {
                        let absent = name
                            .as_ref()
                            .filter(|name| targets.iter().all(|at| project.origin(*at, name).is_none()));
                        if let Some(name) = absent {
                            let key = if name == "default" {
                                default_of(&found.source)
                            } else {
                                name.clone()
                            };
                            verdicts.names.insert(key);
                        }
                        let inner = member
                            .as_ref()
                            .and_then(|member| targets.iter().find_map(|at| project.namespace(*at, member)));
                        for function in inner.into_iter().flatten().flat_map(|at| project.all_shown(*at)) {
                            verdicts.refuse(function, "its module is used as a whole");
                        }
                    }
                }
            }
        }
    }
    if matches!(target, Target::Library) {
        for (member, call) in &found.built {
            let mut call = call.clone();
            project.settle(from, &mut call);
            let package = package_of(&found.source);
            library.push(LibraryCall {
                package,
                member: member.clone(),
                constructs: false,
                call,
            });
        }
    }
}

/// The words of the files that could not be parsed: names, and file names with their dashes.
fn words(lost: &[(String, String)]) -> HashSet<&str> {
    let name = |found: char| found.is_alphanumeric() || found == '_' || found == '$';
    let texts = || lost.iter().map(|(_, text)| text.as_str());
    let names = texts().flat_map(|text| text.split(move |found| !name(found)));
    let dashed = texts().flat_map(|text| text.split(move |found| !name(found) && found != '-'));
    names.chain(dashed).filter(|word| !word.is_empty()).collect()
}

fn stem(path: &str) -> &str {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let name = name.split('.').next().unwrap_or_default();
    if name == "index" {
        parts.next().unwrap_or(name)
    } else {
        name
    }
}

fn default_of(source: &str) -> String {
    format!("default:{}", stem(source))
}

fn unresolved(project: &Project, verdicts: &mut Verdicts) {
    let mut refused = Vec::new();
    for at in 0..project.files.len() {
        for export in &project.files[at].exports {
            let Export::Local { exported, .. } = export else {
                continue;
            };
            let key = if exported == "default" {
                default_of(&project.files[at].file)
            } else {
                exported.clone()
            };
            if verdicts.names.contains(&key) {
                refused.extend(project.function(at, exported));
            }
        }
    }
    for function in refused {
        verdicts.refuse(function, "imported by a path that does not resolve");
    }
}

fn refusals(project: &Project, request: &Request, verdicts: &mut Verdicts) {
    for (from, file) in project.files.iter().enumerate() {
        for source in &file.loaded {
            let targets = match project.target(from, source) {
                Target::Project(targets) => targets,
                Target::Unknown => outside::targets(project, &request.project.join(&file.file), source),
                Target::Library => Vec::new(),
            };
            for function in targets.iter().flat_map(|at| project.all_shown(*at)) {
                verdicts.refuse(function, "its module is used as a whole");
            }
        }
    }
    let published = request.packages.iter().flat_map(|package| &package.entries);
    let called = request
        .entries
        .iter()
        .map(|entry| (entry, "called by a framework or tool"));
    for (entry, reason) in published.map(|entry| (entry, "published")).chain(called) {
        for function in project
            .at
            .get(entry.as_str())
            .into_iter()
            .flat_map(|at| project.all_shown(*at))
        {
            verdicts.refuse(function, reason);
        }
    }
    unresolved(project, verdicts);
}

pub fn facts(request: &Request, files: Vec<Scanned>, scripts: &[Scanned], lost: &[(String, String)]) -> Facts {
    let lost = words(lost);
    let project = Project::new(request, &files);
    let mut verdicts = Verdicts {
        reasons: HashMap::new(),
        names: HashSet::new(),
    };
    let mut calls: HashMap<(usize, usize), Vec<Call>> = HashMap::new();
    let mut library = Vec::new();
    for (from, file) in files.iter().enumerate() {
        for found in &file.imports {
            import(&project, from, found, &mut verdicts, &mut calls, &mut library);
        }
    }
    outside::refuse(&project, scripts, &mut verdicts);
    refusals(&project, request, &mut verdicts);
    let exported: HashSet<(usize, usize)> = (0..files.len()).flat_map(|file| project.all_shown(file)).collect();
    let mut functions = Vec::new();
    for (from, file) in files.iter().enumerate() {
        for (position, found) in file.functions.iter().enumerate() {
            let key = (from, position);
            let mut function = found.clone();
            function.calls.iter_mut().for_each(|call| project.settle(from, call));
            function.calls.extend(calls.remove(&key).unwrap_or_default());
            function
                .calls
                .sort_by(|left, right| (&left.file, left.line).cmp(&(&right.file, right.line)));
            function.exported = exported.contains(&key);
            if function.asynchronous {
                function
                    .calls
                    .iter_mut()
                    .filter(|call| !call.awaited)
                    .for_each(|call| call.catch = None);
            }
            let top = file.top.get(&function.name) == Some(&position);
            let open = verdicts.reasons.get(&key).copied().or_else(|| {
                if top && file.script {
                    Some("declared in a file that is not a module")
                } else if function.exported && lost.contains(function.name.as_str()) {
                    Some("named by a file that was not read")
                } else if project.function(from, "default") == Some(key) && lost.contains(stem(&file.file)) {
                    Some("named by a file that was not read")
                } else if function.exported && !function.calls.is_empty() && function.calls.iter().all(|c| c.test) {
                    Some("only tests call it")
                } else {
                    None
                }
            });
            function.incomplete = function.incomplete.take().or_else(|| open.map(str::to_string));
            functions.push(function);
        }
    }
    library.sort_by(|left, right| {
        (&left.call.file, left.call.line, &left.member).cmp(&(&right.call.file, right.call.line, &right.member))
    });
    Facts { functions, library }
}
