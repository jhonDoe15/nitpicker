//! What ArchUnit records from the code of the run's own classes (class-path classes get no code from ArchUnit):
//! per code unit the method and constructor calls and references with their lines and whether a `try` with a
//! `catch` holds them, and the `instanceof` checks. As in ArchUnit, what a lambda body (`lambda$…$n`) or a
//! synthetic accessor (`access$n`) does counts for the code units that create the lambda or call the accessor.
//! `throw_sites` is `web/ThrowSites.java`: where a constructor call is directly thrown (or returned by a
//! synthetic method, a lambda supplying the exception).
use super::super::Classes;
use super::bytecode::{self, Event};
use std::collections::{HashMap, HashSet};

const CONSTRUCTOR: &str = "<init>";
const METAFACTORY: &str = "java.lang.invoke.LambdaMetafactory";
const INVOKESPECIAL: u8 = 0xb7;
const ATHROW: u8 = 0xbf;
const ARETURN: u8 = 0xb0;
pub const ACC_SYNTHETIC: u16 = 0x1000;

/// A code unit: its class, name and descriptor.
pub type Key = (String, String, String);

pub struct Access {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub line: usize,
    /// No `try` block with a `catch` holds it (ArchUnit's `getContainingTryBlocks` all catch nothing).
    pub open: bool,
}

#[derive(Default)]
pub struct Unit {
    pub method_calls: Vec<Access>,
    pub constructor_calls: Vec<Access>,
    pub method_references: Vec<Access>,
    pub constructor_references: Vec<Access>,
    pub instanceof: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    MethodCall,
    ConstructorCall,
    MethodReference,
    ConstructorReference,
    InstanceOf,
    Lambda,
    Accessor,
}

pub(super) struct Record {
    pub kind: Kind,
    pub origin: Key,
    pub target: Key,
    pub line: usize,
    pub closed: bool,
}

#[derive(Default)]
pub struct Code {
    units: HashMap<Key, Unit>,
    sites: HashMap<String, HashSet<(String, usize)>>,
}

impl Code {
    pub fn read(classes: &Classes) -> Code {
        let mut files = Vec::new();
        for directory in &classes.main_dirs {
            class_files(directory, &mut files);
        }
        let mut read: Vec<(String, Vec<bytecode::Method>)> = Vec::new();
        let mut seen = HashSet::new();
        for file in files {
            let Some((name, methods)) = std::fs::read(&file).ok().and_then(|bytes| bytecode::read(&bytes)) else {
                continue;
            };
            if classes.main.contains_key(&name) && seen.insert(name.clone()) {
                read.push((name, methods));
            }
        }
        read.sort_by(|a, b| a.0.cmp(&b.0));
        let (mut records, mut code) = (Vec::new(), Code::default());
        for (name, methods) in read {
            let mut line = 0;
            for method in &methods {
                let origin = (name.clone(), method.name.clone(), method.descriptor.clone());
                bytecode::tries::record(&method.events, &origin, &mut line, &mut records);
            }
            code.sites.insert(name, throw_sites(&methods));
        }
        code.place(records);
        code
    }

    /// The accesses of a code unit; none for a unit outside the run.
    pub fn unit(&self, key: &Key) -> Option<&Unit> {
        self.units.get(key)
    }

    /// Whether the class's code throws a new `class` on `line`; `None` when ArchUnit could not read the class.
    pub fn is_throw_site(&self, origin: &str, class: &str, line: usize) -> Option<bool> {
        self.sites
            .get(origin)
            .map(|sites| sites.contains(&(class.to_string(), line)))
    }

    fn place(&mut self, records: Vec<Record>) {
        let mut lambdas: HashMap<Key, Vec<Key>> = HashMap::new();
        let mut accessors: HashMap<Key, Vec<Key>> = HashMap::new();
        for record in &records {
            match record.kind {
                Kind::Lambda => lambdas
                    .entry(record.target.clone())
                    .or_default()
                    .push(record.origin.clone()),
                Kind::Accessor => accessors
                    .entry(record.target.clone())
                    .or_default()
                    .push(record.origin.clone()),
                _ => {}
            }
        }
        for record in records {
            let through_accessors = matches!(
                record.kind,
                Kind::MethodCall | Kind::ConstructorCall | Kind::MethodReference
            );
            let first = if through_accessors {
                origins(&record.origin, &accessors, is_accessor, 0)
            } else {
                vec![record.origin.clone()]
            };
            for origin in first.iter().flat_map(|origin| origins(origin, &lambdas, is_lambda, 0)) {
                self.add(origin, &record);
            }
        }
    }

    fn add(&mut self, origin: Key, record: &Record) {
        let unit = self.units.entry(origin).or_default();
        let (owner, name, descriptor) = record.target.clone();
        let access = Access {
            owner,
            name,
            descriptor,
            line: record.line,
            open: !record.closed,
        };
        match record.kind {
            Kind::MethodCall => unit.method_calls.push(access),
            Kind::ConstructorCall => unit.constructor_calls.push(access),
            Kind::MethodReference => unit.method_references.push(access),
            Kind::ConstructorReference => unit.constructor_references.push(access),
            Kind::InstanceOf => unit.instanceof.push(access.owner),
            Kind::Lambda | Kind::Accessor => {}
        }
    }
}

/// The code units a record of `origin` counts for: `origin` itself, or for a synthetic one the units that invoke it.
fn origins(origin: &Key, invokers: &HashMap<Key, Vec<Key>>, synthetic: fn(&str) -> bool, depth: usize) -> Vec<Key> {
    if !synthetic(&origin.1) {
        return vec![origin.clone()];
    }
    if depth > 64 {
        return Vec::new();
    }
    let callers = invokers.get(origin).map_or(&[][..], Vec::as_slice);
    callers
        .iter()
        .flat_map(|caller| origins(caller, invokers, synthetic, depth + 1))
        .collect()
}

fn numbered(rest: &str) -> bool {
    !rest.is_empty() && rest.bytes().all(|digit| digit.is_ascii_digit())
}

/// ArchUnit's lambda method names: `lambda\$.*\$\d+`.
pub fn is_lambda(name: &str) -> bool {
    name.strip_prefix("lambda$")
        .and_then(|rest| rest.rsplit_once('$'))
        .is_some_and(|(_, number)| numbered(number))
}

/// ArchUnit's synthetic accessor names: `access\$\d+`.
pub fn is_accessor(name: &str) -> bool {
    name.strip_prefix("access$").is_some_and(numbered)
}

/// Turns one instruction into its record, if ArchUnit keeps one: `None` for the rest.
pub(super) fn record_of(event: &Event) -> Option<(Kind, Key)> {
    let key = |owner: &str, name: &str, descriptor: &str| (owner.to_string(), name.to_string(), descriptor.to_string());
    match event {
        Event::Invoke {
            owner,
            name,
            descriptor,
            ..
        } => {
            let kind = if name == CONSTRUCTOR {
                Kind::ConstructorCall
            } else if is_accessor(name) {
                Kind::Accessor
            } else {
                Kind::MethodCall
            };
            Some((kind, key(owner, name, descriptor)))
        }
        Event::Dynamic {
            bootstrap,
            handle: Some((owner, name, descriptor)),
        } if bootstrap == METAFACTORY => {
            let kind = if is_lambda(name) {
                Kind::Lambda
            } else if name == CONSTRUCTOR {
                Kind::ConstructorReference
            } else {
                Kind::MethodReference
            };
            Some((kind, key(owner, name, descriptor)))
        }
        Event::InstanceOf(class) => Some((Kind::InstanceOf, key(class, "", ""))),
        _ => None,
    }
}

fn throw_sites(methods: &[bytecode::Method]) -> HashSet<(String, usize)> {
    let mut sites = HashSet::new();
    for method in methods {
        let supplier = method.access & ACC_SYNTHETIC != 0;
        let mut line = 0;
        let instructions: Vec<(usize, &Event)> = method
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Line(_, found) => {
                    line = *found;
                    None
                }
                Event::Label(_) | Event::TryCatch { .. } => None,
                instruction => Some((line, instruction)),
            })
            .collect();
        for (at, (line, instruction)) in instructions.iter().enumerate() {
            let Event::Invoke {
                opcode: INVOKESPECIAL,
                owner,
                name,
                ..
            } = instruction
            else {
                continue;
            };
            let next = instructions.get(at + 1).map(|(_, next)| *next);
            let leaves =
                matches!(next, Some(Event::Op(ATHROW))) || (supplier && matches!(next, Some(Event::Op(ARETURN))));
            if name == CONSTRUCTOR && leaves {
                sites.insert((owner.clone(), *line));
            }
        }
    }
    sites
}

/// The class files under a directory, in directory order (the first directory that holds a class wins).
pub fn class_files(directory: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let mut paths: Vec<std::path::PathBuf> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            class_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "class") {
            out.push(path);
        }
    }
}
