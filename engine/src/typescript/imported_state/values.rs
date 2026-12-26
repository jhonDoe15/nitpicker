//! Whether a write changes a value that the exporting module wrote out: an object or array literal, an instance of a
//! class of the project, or such a class.
use super::classes::{self, Side};
use super::exports::{self, Declared, Key};
use super::origins::{Origin, Step};
use super::writes::Change;
use crate::typescript::resolve::Modules;
use crate::typescript::row_fetches::find::Module;
use oxc_ast::ast::{Expression, NewExpression, ObjectExpression, ObjectPropertyKind, PropertyKind};
use std::path::{Path, PathBuf};

const ARRAY: [&str; 9] = [
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
];
const MAP: [&str; 3] = ["set", "delete", "clear"];
const SET: [&str; 3] = ["add", "delete", "clear"];
const MAX_DEPTH: usize = 16;

/// The written object, seen from the value the walk has reached.
#[derive(Clone, Copy)]
pub struct Rest<'r> {
    pub path: &'r [Step],
    pub change: &'r Change,
    /// The walk has left the exported value itself.
    pub nested: bool,
    pub depth: usize,
}

impl<'r> Rest<'r> {
    pub fn inside(self) -> Rest<'r> {
        Rest {
            path: self.path.get(1..).unwrap_or_default(),
            nested: true,
            depth: self.depth + 1,
            ..self
        }
    }

    fn calls(&self, methods: &[&str]) -> bool {
        matches!(self.change, Change::Method(method) if methods.contains(&method.as_str()))
    }
}

fn array(rest: Rest) -> bool {
    !matches!(rest.change, Change::Method(_)) || rest.calls(&ARRAY)
}

/// A literal made for others to write: an imported `let` cannot be assigned, its one property can.
fn is_holder(literal: &ObjectExpression) -> bool {
    let [ObjectPropertyKind::ObjectProperty(only)] = literal.properties.as_slice() else {
        return false;
    };
    only.key
        .static_name()
        .and_then(|name| name.as_str().map(|name| name == "current" || name == "value"))
        == Some(true)
}

fn object(module: Module, literal: &ObjectExpression, rest: Rest, at: Key) -> Option<Key> {
    let entry = |name: &str| {
        let mut entries = literal.properties.iter().rev().filter_map(|each| match each {
            ObjectPropertyKind::ObjectProperty(property) => Some(property),
            ObjectPropertyKind::SpreadProperty(_) => None,
        });
        entries.find(|each| each.key.static_name().is_some_and(|key| key == name))
    };
    if !rest.nested && is_holder(literal) {
        return None;
    }
    let Some(step) = rest.path.first() else {
        return match rest.change {
            Change::Method(_) => None,
            Change::Property(Some(name)) if entry(name).is_some_and(|found| found.kind != PropertyKind::Init) => None,
            _ => Some(at),
        };
    };
    let found = entry(step.as_deref()?).filter(|found| found.kind == PropertyKind::Init && !found.method)?;
    value(module, &found.value, rest.inside(), at)
}

fn constructed(module: Module, made: &NewExpression, rest: Rest, at: Key) -> Option<Key> {
    let Expression::Identifier(callee) = made.callee.get_inner_expression() else {
        return None;
    };
    let name = callee.name.as_str();
    let mut known = false;
    let found = exports::local(module, name, 0, &mut |home, declared, _| {
        let Declared::Class(class) = declared else { return None };
        known = true;
        classes::member(home, class, Side::Instance, rest, at.clone())
    });
    if known || found.is_some() {
        return found;
    }
    let empty = rest.path.is_empty();
    match name {
        "Array" => (empty && array(rest)).then_some(at),
        "Map" => (empty && rest.nested && rest.calls(&MAP)).then_some(at),
        "Set" => (empty && rest.nested && rest.calls(&SET)).then_some(at),
        _ => None,
    }
}

/// The key of the object when `expression`, written in `module`, is changed by the write.
pub fn value(module: Module, expression: &Expression, rest: Rest, at: Key) -> Option<Key> {
    if rest.depth > MAX_DEPTH {
        return None;
    }
    match expression.get_inner_expression() {
        Expression::ObjectExpression(literal) => object(module, literal, rest, at),
        Expression::ArrayExpression(literal) => match rest.path.first() {
            None => array(rest).then_some(at),
            Some(step) => {
                let index: usize = step.as_deref()?.parse().ok()?;
                value(module, literal.elements.get(index)?.as_expression()?, rest.inside(), at)
            }
        },
        Expression::NewExpression(made) => constructed(module, made, rest, at),
        Expression::Identifier(identifier) => {
            let deeper = Rest {
                depth: rest.depth + 1,
                ..rest
            };
            exports::local(module, &identifier.name, deeper.depth, &mut |home, declared, start| {
                reached(home, declared, start, deeper)
            })
        }
        _ => None,
    }
}

fn namespace(file: &Path, rest: Rest) -> Option<Key> {
    let name = rest.path.first()?.as_deref()?;
    let inner = Rest {
        nested: rest.nested,
        ..rest.inside()
    };
    exports::of(file, name, rest.depth, &mut |home, declared, start| {
        reached(home, declared, start, inner)
    })
}

fn reached(module: Module, declared: Declared, start: u32, rest: Rest) -> Option<Key> {
    let at = (module.path.to_string(), start);
    match declared {
        Declared::Value(expression) => value(module, expression, rest, at),
        Declared::Class(class) => classes::member(module, class, Side::Static, rest, at),
        Declared::Namespace(file) => namespace(&file, rest),
    }
}

/// The nearest folder with a manifest: a workspace package of its own.
fn package(file: &Path) -> Option<PathBuf> {
    file.ancestors()
        .skip(1)
        .find(|folder| folder.join("package.json").is_file())
        .map(Path::to_path_buf)
}

/// The object the write changes, when this package of the project exports it.
pub fn changed(module: Module, origin: &Origin, change: &Change) -> Option<Key> {
    let writer = Path::new(module.path);
    let file = Modules::shared().followed(origin.source, writer)?;
    let rest = Rest {
        path: &origin.path,
        change,
        nested: false,
        depth: 0,
    };
    let found = exports::of(&file, &origin.export, 0, &mut |home, declared, start| {
        reached(home, declared, start, rest)
    })?;
    (package(Path::new(&found.0)) == package(writer)).then_some(found)
}
