//! Every function a request can reach by itself is a root. One that only the project calls is judged by its callers.
use super::eval::{Machine, identity};
use super::project::Project;
use super::value::rows::Row;
use super::value::{Library, Value};
use crate::typescript::syntax::{Class, Function, Kind, Node, Pattern, Stmt};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

enum Root {
    Function(Arc<Function>),
    Method(Arc<Class>, Arc<Function>),
    /// The statements of the module itself, with the handlers they register.
    Module,
}

fn functions_of(node: &Node, found: &mut Vec<Root>) {
    match &node.kind {
        Kind::Function(function) => found.push(Root::Function(function.clone())),
        Kind::Object(entries) => entries.iter().for_each(|entry| functions_of(&entry.value, found)),
        _ => {}
    }
}

fn roots(statements: &[Stmt]) -> Vec<Root> {
    let mut found = vec![Root::Module];
    for statement in statements {
        match statement {
            Stmt::Function(_, function) => found.push(Root::Function(function.clone())),
            Stmt::Let(_, Some(value)) => functions_of(value, &mut found),
            Stmt::Class(class) => {
                let methods = class.methods.iter().filter(|method| method.name != "constructor");
                found.extend(methods.map(|method| Root::Method(class.clone(), method.clone())));
            }
            _ => {}
        }
    }
    found
}

/// The libraries that find the open transaction by themselves.
fn ambient_libraries(project: &Project) -> HashSet<Library> {
    let mentions = |word: &str| project.sources.iter().any(|source| source.text.contains(word));
    let mut found = HashSet::new();
    if mentions("typeorm-transactional") || mentions("@nestjs-cls/transactional") {
        found.insert(Library::TypeOrm);
    }
    if mentions("useCLS") {
        found.insert(Library::Sequelize);
    }
    if mentions("transactionAsyncLocalStorage") {
        found.insert(Library::Mongoose);
    }
    found
}

/// The parameters of a component that only show data, such as `{ post }`.
fn shown_rows(machine: &mut Machine, function: &Function) {
    let is_view = machine.project.sources[machine.file].relative.ends_with('x');
    let Some(Pattern::Object(fields, _)) = function.params.first().map(|param| &param.pattern) else {
        return;
    };
    if !is_view {
        return;
    }
    for (_, pattern) in fields {
        let Pattern::Name(name) = pattern else { continue };
        let Value::Client(client) = machine.client(Library::Supabase, Default::default()) else {
            continue;
        };
        let mut row = Row::new(client);
        row.from_props = true;
        row.session = true;
        let row = machine.new_row(row);
        machine.scopes.push([(name.clone(), Value::Row(row))].into());
    }
}

fn run(machine: &mut Machine, file: usize, root: &Root) {
    machine.reset(file);
    let project = machine.project;
    match root {
        Root::Module => {
            machine.root = 0;
            machine.block(&project.modules[file].body);
        }
        Root::Function(function) | Root::Method(_, function) => {
            machine.root = identity(&**function);
            machine.scopes = Vec::new();
            if let Root::Method(class, _) = root {
                machine.this = machine.instance(file, class);
            }
            let mut arguments = machine.inputs(function, "argument");
            shown_rows(machine, function);
            let shown: Vec<_> = std::mem::take(&mut machine.scopes);
            if !shown.is_empty() {
                let mut merged = std::collections::HashMap::new();
                shown.into_iter().for_each(|scope| merged.extend(scope));
                for (index, param) in function.params.iter().enumerate() {
                    if let Pattern::Object(fields, rest) = &param.pattern
                        && index == 0
                    {
                        let items = fields.iter().filter_map(|(key, pattern)| match pattern {
                            Pattern::Name(name) => merged.get(name).map(|value| (key.as_str(), value.clone())),
                            _ => None,
                        });
                        let _ = rest;
                        arguments[index] = Value::object(items.collect());
                    }
                }
            }
            let closure = super::value::Closure {
                file,
                function: function.clone(),
                scopes: Vec::new(),
                this: machine.this.clone(),
            };
            let found = machine.invoke(&closure, arguments);
            machine.settle(found);
        }
    }
}

pub fn findings(project: &Project) -> BTreeMap<(usize, u32), String> {
    let mut machine = Machine::new(project);
    machine.ambient_libraries = ambient_libraries(project);
    let mut by_root = Vec::new();
    for file in 0..project.sources.len() {
        if !project.sources[file].serves {
            continue;
        }
        for root in roots(&project.modules[file].body) {
            run(&mut machine, file, &root);
            let found = std::mem::take(&mut machine.findings);
            let handed = std::mem::take(&mut machine.handed_out);
            by_root.push((machine.root, found, handed));
        }
    }
    let mut texts = BTreeMap::new();
    for (root, found, handed) in by_root {
        if machine.called.contains(&root) {
            continue;
        }
        for (place, finding) in found {
            let mut text = finding.text;
            if finding.taken && finding.sums.iter().any(|sum| handed.contains(sum)) {
                text.push_str(" Take the new number from the result of that update.");
            }
            texts.entry(place).or_insert(text);
        }
    }
    texts
}
