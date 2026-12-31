//! The types of a Java file with their methods and fields.
mod declarations;
mod javadoc;
mod methods;
mod nullable;
#[cfg(test)]
mod tests;

use crate::java::review::Main;
use crate::java::review::source::{At, Source};
use declarations::declared_at;
pub use declarations::{Declared, declared_in};
use methods::{Method, methods_of};
pub use nullable::is_eligible;
use nullable::{Nullable, nullable_of};
use rustc_hash::FxHashMap;

pub struct Class<'a> {
    pub name: &'a str,
    /// With the package and the types around it.
    pub qualified: String,
    pub nested: bool,
    pub open: At,
    /// Whether it can inherit methods that the file does not show.
    pub derived: bool,
    pub methods: Vec<Method<'a>>,
    /// How each method can return `null`.
    pub nullable: Vec<Option<Nullable>>,
    /// The types of its fields by their names.
    pub fields: FxHashMap<&'a str, &'a str>,
}

/// The `{` of the type that the keyword at `index` declares.
fn body_open(source: &Source, index: At) -> Option<At> {
    let declares = matches!(source.text(index), "class" | "interface" | "enum" | "record")
        && source.is_name(index + 1)
        && source.text(index - 1) != ".";
    if !declares {
        return None;
    }
    source
        .forward(index + 2)
        .map(|step| step.index)
        .find(|at| matches!(source.text(*at), "{" | ";"))
        .filter(|at| source.text(*at) == "{")
}

fn fields_of<'a>(source: &Source<'a>, open: At) -> FxHashMap<&'a str, &'a str> {
    (open + 1..source.partner(open))
        .filter(|index| source.opener(*index) == open && matches!(source.text(index + 1), "=" | ";"))
        .filter_map(|index| declared_at(source, index, true))
        .map(|declared| (declared.name, declared.kind))
        .collect()
}

pub fn classes_of<'a>(main: &'a Main<'a>, package: &str) -> Vec<Class<'a>> {
    let source = &main.source;
    let documented = javadoc::documented_nullable(main.text);
    let mut found: Vec<Class> = Vec::new();
    for index in 0..source.len() {
        let Some(open) = body_open(source, index) else {
            continue;
        };
        let outer = source
            .openers(open)
            .find_map(|around| found.iter().rev().find(|class| class.open == around))
            .map(|class| class.qualified.as_str());
        let name = source.text(index + 1);
        let prefix = outer.unwrap_or(package);
        let qualified = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}.{name}")
        };
        let methods = methods_of(source, open);
        found.push(Class {
            name,
            nested: outer.is_some(),
            qualified,
            open,
            derived: (index + 2..open).any(|at| matches!(source.text(at), "extends" | "implements")),
            nullable: methods
                .iter()
                .map(|method| nullable_of(source, method, &documented))
                .collect(),
            methods,
            fields: fields_of(source, open),
        });
    }
    found
}
