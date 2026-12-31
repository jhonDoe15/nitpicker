use crate::rust::bindings::{Binding, Bindings, Hint, Typer, head};
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, bound, callee, declaration, holder_value, receiver};
use crate::rust::rules::tokio::in_tokio;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const STD_TYPES: &[&str] = &["std::fs::File", "fs_err::File", "tempfile::NamedTempFile"];
const PASSES: &[&str] = &[
    "unwrap",
    "expect",
    "unwrap_or_else",
    "ok",
    "map_err",
    "context",
    "with_context",
    "wrap_err",
    "wrap_err_with",
];
const UNPACKS: &[&str] = &["and_then", "map", "map_or", "inspect", "is_some_and", "is_ok_and"];
const CREATES: &[&str] = &[
    "std::fs::File::open",
    "std::fs::File::create",
    "std::fs::File::create_new",
    "fs_err::File::open",
    "fs_err::File::create",
    "fs_err::File::create_new",
    "tempfile::NamedTempFile::new",
    "tempfile::NamedTempFile::new_in",
    "tempfile::tempfile",
    "tempfile::tempfile_in",
];
const OPTIONS: &[&str] = &[
    "std::fs::OpenOptions::new",
    "std::fs::File::options",
    "fs_err::OpenOptions::new",
    "fs_err::File::options",
];
const SYSTEM: &[&str] = &["\"/sys/", "\"/proc/", "\"/dev/"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Std,
    Tokio,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Binding(u32),
    Field(String),
    Made(u32),
}

pub struct Subject {
    pub key: Key,
    pub born: Option<u32>,
    pub name: Option<String>,
}

pub struct File {
    pub subject: Subject,
    pub kind: Kind,
    pub borrowed: bool,
}

pub struct Context<'v, 'f> {
    pub view: &'v View<'f>,
    pub bindings: std::rc::Rc<Bindings>,
    typer: Typer<'v, 'f>,
    /// The constants whose value names a folder of the system.
    devices: HashSet<&'f str>,
    /// Whether a field is ever given a file of the system, for each field asked about.
    device_fields: RefCell<HashMap<String, bool>>,
}

pub fn bare(view: &View, node: u32) -> u32 {
    let mut at = node;
    loop {
        let inner = match view.kind(at) {
            "reference_expression" => view.field(at, "value"),
            "parenthesized_expression" | "try_expression" | "await_expression" | "unary_expression" => {
                view.children(at).first().copied()
            }
            _ => None,
        };
        let Some(inner) = inner else { return at };
        at = inner;
    }
}

fn of_type(written: &str) -> Option<Kind> {
    let path = head(written);
    let tokio = in_tokio(path) == Some("tokio::fs::File");
    let std = STD_TYPES.contains(&path);
    tokio.then_some(Kind::Tokio).or(std.then_some(Kind::Std))
}

fn creates(view: &View, call: u32) -> Option<Kind> {
    let mut root = call;
    while let Some(inner) = receiver(view, root) {
        root = inner;
    }
    let path = resolved(view, root)?;
    let tokio = in_tokio(&path);
    let opens = matches!(callee(view, call), Some("open" | "tempfile" | "tempfile_in"));
    let options = OPTIONS.contains(&path.as_str())
        || path == "tempfile::Builder::new"
        || matches!(tokio, Some("tokio::fs::OpenOptions::new" | "tokio::fs::File::options"));
    let direct = root == call;
    if direct
        && matches!(
            tokio,
            Some("tokio::fs::File::open" | "tokio::fs::File::create" | "tokio::fs::File::create_new")
        )
    {
        return Some(Kind::Tokio);
    }
    if direct && CREATES.contains(&path.as_str()) {
        return Some(Kind::Std);
    }
    let kind = if tokio.is_some() { Kind::Tokio } else { Kind::Std };
    (opens && options).then_some(kind)
}

fn tail(view: &View, mut at: u32) -> Option<u32> {
    while matches!(view.kind(at), "block" | "else_clause") {
        at = *view.children(at).last()?;
    }
    Some(at)
}

fn hands_on(view: &View, matched: u32) -> bool {
    view.below(matched)
        .filter(|node| view.kind(*node) == "match_arm")
        .any(|arm| {
            let names = view
                .field(arm, "pattern")
                .map_or_default(|pattern| bound(view, pattern));
            let value = view.field(arm, "value").and_then(|value| tail(view, value));
            value.is_some_and(|value| names.iter().any(|name| name == view.text(value)))
        })
}

fn assigned_to(view: &View, field: &str) -> Vec<u32> {
    let value_of = |node: u32| match view.kind(node) {
        "field_initializer" => {
            let named = view.field(node, "field").or_else(|| view.field(node, "name"));
            named
                .filter(|name| view.text(*name) == field)
                .and_then(|_| view.field(node, "value"))
        }
        "assignment_expression" => {
            let left = view
                .field(node, "left")
                .filter(|left| view.text(*left).ends_with(field));
            left.and_then(|_| view.field(node, "right"))
        }
        _ => None,
    };
    view.all().filter_map(value_of).collect()
}

fn names_the_system(view: &View, node: u32) -> bool {
    SYSTEM.iter().any(|folder| view.text(node).contains(folder))
}

fn device_names<'f>(view: &View<'f>) -> HashSet<&'f str> {
    view.all()
        .filter(|node| matches!(view.kind(*node), "const_item" | "static_item"))
        .filter(|node| names_the_system(view, *node))
        .filter_map(|node| view.field(node, "name"))
        .map(|name| view.text(name))
        .collect()
}

impl<'v, 'f> Context<'v, 'f> {
    pub fn new(view: &'v View<'f>) -> Context<'v, 'f> {
        Context {
            view,
            bindings: view.bindings(),
            typer: Typer::new(view),
            devices: device_names(view),
            device_fields: RefCell::default(),
        }
    }

    fn made(&self, value: u32) -> Option<Kind> {
        let view = self.view;
        let mut at = value;
        loop {
            at = match view.kind(at) {
                "try_expression" | "await_expression" | "parenthesized_expression" => *view.children(at).first()?,
                "reference_expression" => view.field(at, "value")?,
                "block" | "else_clause" => tail(view, at)?,
                "if_expression" => {
                    let other = self.made(view.field(at, "alternative")?);
                    return self
                        .made(view.field(at, "consequence")?)
                        .filter(|kind| other == Some(*kind));
                }
                "match_expression" if hands_on(view, at) => view.field(at, "value")?,
                "call_expression" if callee(view, at).is_some_and(|name| PASSES.contains(&name)) => receiver(view, at)?,
                "call_expression" => break,
                _ => return None,
            };
        }
        creates(view, at).filter(|_| !self.of_the_system(at))
    }

    fn of_the_system(&self, opened: u32) -> bool {
        let view = self.view;
        let earlier = |node: u32| {
            let held = declaration(view, node, view.text(node)).and_then(|held| view.field(held, "value"));
            held.is_some_and(|value| names_the_system(view, value))
        };
        names_the_system(view, opened)
            || view.below(opened).any(|node| {
                view.kind(node) == "identifier" && (self.devices.contains(view.text(node)) || earlier(node))
            })
    }

    fn is_device(&self, field: &str) -> bool {
        if let Some(known) = self.device_fields.borrow().get(field) {
            return *known;
        }
        let device = assigned_to(self.view, field)
            .into_iter()
            .any(|value| self.of_the_system(bare(self.view, value)));
        self.device_fields.borrow_mut().insert(field.to_string(), device);
        device
    }

    pub fn subject(&self, expression: u32) -> Option<Subject> {
        let view = self.view;
        let at = bare(view, expression);
        if view.kind(at) == "identifier" {
            let binding = self.bindings.resolve(at)?;
            let name = Some(binding.name.clone());
            return Some(Subject {
                key: Key::Binding(binding.node),
                born: Some(binding.node),
                name,
            });
        }
        let own = view.field(at, "value").is_some_and(|on| view.text(on) == "self");
        let field = view.field(at, "field").filter(|_| own)?;
        let name = view.text(field).to_string();
        Some(Subject {
            key: Key::Field(name.clone()),
            born: None,
            name: Some(name),
        })
    }

    fn bound_to(&self, binding: &Binding) -> Option<Kind> {
        let view = self.view;
        let holder = binding.holder;
        if let Hint::Written(written) = &binding.hint
            && let Some(kind) = of_type(written)
        {
            return Some(kind);
        }
        let pattern = view.field(holder, "pattern");
        let found = || {
            pattern.is_some_and(|pattern| {
                let text = view.text(pattern);
                text.starts_with("Ok(") || text.starts_with("Some(")
            })
        };
        let otherwise = view.field(holder, "alternative").is_some();
        match view.kind(holder) {
            "let_declaration" if pattern == Some(binding.node) || otherwise && found() => {
                let value = view.field(holder, "value")?;
                let renamed = bare(view, value);
                if view.kind(renamed) == "identifier" {
                    return self.bound_to(self.bindings.resolve(renamed)?);
                }
                self.made(value)
            }
            "let_condition" | "match_arm" if found() => self.made(holder_value(view, holder)?),
            "closure_parameters" => {
                let list = view.parent(view.parent(holder)?)?;
                let unpacks = callee(view, view.parent(list)?).is_some_and(|name| UNPACKS.contains(&name));
                self.made(holder_value(view, holder).filter(|_| unpacks)?)
            }
            _ => None,
        }
    }

    pub fn file(&self, expression: u32) -> Option<File> {
        let view = self.view;
        let at = bare(view, expression);
        if view.kind(at) == "identifier" {
            let binding = self.bindings.resolve(at)?;
            let kind = self.bound_to(binding)?;
            let parameter = view.kind(binding.holder) == "parameter";
            let mutably = |written: &str| written.starts_with('&') && written.contains("mut ");
            let borrowed = parameter && matches!(&binding.hint, Hint::Written(written) if mutably(written));
            return Some(File {
                subject: self.subject(at)?,
                kind,
                borrowed,
            });
        }
        if view.kind(at) == "field_expression" {
            let known = |node: u32| {
                self.bindings
                    .resolve(node)
                    .map_or(Hint::Unknown, |found| found.hint.clone())
            };
            let Hint::Written(written) = self.typer.value(at, &known) else {
                return None;
            };
            let kind = of_type(&written)?;
            let subject = self.subject(at)?;
            let device = self.is_device(subject.name.as_deref().unwrap_or_default());
            return (!device).then_some(File {
                subject,
                kind,
                borrowed: false,
            });
        }
        let kind = self.made(expression)?;
        let subject = Subject {
            key: Key::Made(at),
            born: Some(at),
            name: None,
        };
        Some(File {
            subject,
            kind,
            borrowed: false,
        })
    }

    pub fn arguments(&self, call: u32) -> Vec<u32> {
        arguments(self.view, call)
    }
}
