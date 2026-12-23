use super::Request;
use super::scan::{Found, Import, Scanned};
use super::resolve::{Project, Target, package_of};
use crate::context::calls::{Call, Facts, LibraryCall};
use std::collections::{HashMap, HashSet};

struct Verdicts {
    reasons: HashMap<(usize, usize), &'static str>,
    names: HashMap<String, &'static str>,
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
        target = Target::Project(whole);
        imported = None;
    }
    for (member, used) in &found.uses {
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
                library.push(LibraryCall { package, member, constructs: *constructs, call });
            }
            (Target::Library, _) => {}
            (Target::Unknown, _) => {
                if let Some(name) = name.or_else(|| found.imported.clone()) {
                    verdicts.names.insert(name, "imported by a path that does not resolve");
                }
            }
            (Target::Project(targets), used) => {
                let function = name.as_ref().and_then(|name| targets.iter().find_map(|at| project.function(*at, name)));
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
                    (None, _) => {}
                }
            }
        }
    }
    if matches!(target, Target::Library) {
        for (member, call) in &found.built {
            let mut call = call.clone();
            project.settle(from, &mut call);
            let package = package_of(&found.source);
            library.push(LibraryCall { package, member: member.clone(), constructs: false, call });
        }
    }
}

fn mentions(text: &str, name: &str) -> bool {
    let word = |found: char| found.is_alphanumeric() || found == '_' || found == '$';
    text.match_indices(name).any(|(at, _)| {
        !text[..at].ends_with(word) && !text[at + name.len()..].starts_with(word)
    })
}

pub fn facts(request: &Request, files: Vec<Scanned>, lost: &[(String, String)]) -> Facts {
    let at = files.iter().enumerate().map(|(at, file)| (file.file.as_str(), at)).collect();
    let project = Project { request, files: &files, at };
    let mut verdicts = Verdicts { reasons: HashMap::new(), names: HashMap::new() };
    let mut calls: HashMap<(usize, usize), Vec<Call>> = HashMap::new();
    let mut library = Vec::new();
    for (from, file) in files.iter().enumerate() {
        for found in &file.imports {
            import(&project, from, found, &mut verdicts, &mut calls, &mut library);
        }
        for source in &file.loaded {
            if let Target::Project(targets) = project.target(from, source) {
                for function in targets.iter().flat_map(|at| project.all_shown(*at)) {
                    verdicts.refuse(function, "its module is used as a whole");
                }
            }
        }
    }
    for entry in request.packages.iter().flat_map(|package| &package.entries) {
        for function in project.at.get(entry.as_str()).into_iter().flat_map(|at| project.all_shown(*at)) {
            verdicts.refuse(function, "published");
        }
    }
    for entry in &request.entries {
        for function in project.at.get(entry.as_str()).into_iter().flat_map(|at| project.all_shown(*at)) {
            verdicts.refuse(function, "called by a framework or tool");
        }
    }
    let exported: HashSet<(usize, usize)> = (0..files.len()).flat_map(|file| project.all_shown(file)).collect();
    let mut functions = Vec::new();
    for (from, file) in files.iter().enumerate() {
        for (position, found) in file.functions.iter().enumerate() {
            let key = (from, position);
            let mut function = found.clone();
            function.calls.iter_mut().for_each(|call| project.settle(from, call));
            function.calls.extend(calls.remove(&key).unwrap_or_default());
            function.calls.sort_by(|left, right| (&left.file, left.line).cmp(&(&right.file, right.line)));
            function.exported = exported.contains(&key);
            let top = file.top.get(&function.name) == Some(&position);
            let open = verdicts.reasons.get(&key).copied().or_else(|| {
                let named = function.exported.then(|| verdicts.names.get(&function.name).copied()).flatten();
                named.or_else(|| {
                    if top && file.script {
                        Some("declared in a file that is not a module")
                    } else if function.exported && lost.iter().any(|(_, text)| mentions(text, &function.name)) {
                        Some("named by a file that was not read")
                    } else if function.exported && !function.calls.is_empty() && function.calls.iter().all(|c| c.test) {
                        Some("only tests call it")
                    } else {
                        None
                    }
                })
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
