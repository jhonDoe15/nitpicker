//! The types that the Java files of a project declare, with their methods and fields, as the rules that follow a class
//! to its superclass and interfaces read them.
mod fields;
mod headers;
mod index;
mod members;
#[cfg(test)]
mod tests;

use super::Main;
use super::source::{Source, Span};
use crate::java::members::{Layout, read_header};
pub use fields::{Field, statement_start};
pub use index::Index;
use members::Member;
pub use members::Method;
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Class,
    Interface,
    Enum,
    Record,
}

/// What the types of a file share.
pub struct File {
    /// Its place among the files read.
    pub main: usize,
    package: String,
    /// The names imported, those of a whole package or type as `a.b.*`.
    imports: Vec<String>,
}

pub struct Type<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub file: Arc<File>,
    /// The package and the types around it.
    scope: String,
    pub line: u32,
    pub body: Span,
    superclass: Option<String>,
    interfaces: Vec<String>,
    pub methods: Vec<Method<'a>>,
    pub fields: Vec<Field<'a>>,
}

impl Type<'_> {
    fn path(&self) -> String {
        format!("{}.{}", self.scope, self.name)
    }

    pub fn package(&self) -> &str {
        &self.file.package
    }

    pub fn has_superclass(&self) -> bool {
        self.superclass.is_some()
    }
}

fn file_of(source: &Source, main: usize) -> File {
    let first_body = source.tokens.iter().position(|token| token.text == "{");
    let head = &source.tokens[..first_body.unwrap_or(source.tokens.len())];
    let header = read_header(&Layout::new(head, false));
    let imports = header.imports.into_iter().filter(|import| !import.is_static);
    File {
        main,
        package: header.package_name,
        imports: imports
            .map(|import| {
                if import.wildcard {
                    format!("{}.*", import.path)
                } else {
                    import.path
                }
            })
            .collect(),
    }
}

fn members_in<'a>(source: &Source<'a>, span: Span) -> impl Iterator<Item = Member<'a>> {
    let mut next = span.from;
    std::iter::from_fn(move || {
        if next >= span.to {
            return None;
        }
        let (member, end) = members::member_at(source, next);
        next = end.max(next + 1);
        Some(member)
    })
}

fn body_of<'a>(source: &Source<'a>, body: Span, type_name: &str) -> (Vec<Method<'a>>, Vec<Field<'a>>) {
    let (mut methods, mut fields) = (Vec::new(), Vec::new());
    for member in members_in(source, body) {
        match member {
            Member::Method(method) if method.name != type_name => methods.push(method),
            Member::Fields(found) => fields.extend(found),
            _ => {}
        }
    }
    (methods, fields)
}

fn types_of<'a>(source: &Source<'a>, main: usize) -> Vec<Type<'a>> {
    let file = Arc::new(file_of(source, main));
    let mut found = Vec::new();
    let mut spans = vec![(Span::new(0, source.len()), file.package.clone())];
    let mut next = 0;
    while next < spans.len() {
        let (span, scope) = spans[next].clone();
        next += 1;
        for member in members_in(source, span) {
            let Member::Type { kind, keyword, body } = member else {
                continue;
            };
            let name = source.text(keyword + 1);
            let header = headers::header_of(source, keyword, kind);
            let (methods, fields) = if kind == Kind::Enum {
                (Vec::new(), Vec::new())
            } else {
                spans.push((body, format!("{scope}.{name}")));
                body_of(source, body, name)
            };
            found.push(Type {
                name,
                kind,
                file: Arc::clone(&file),
                scope: scope.clone(),
                line: source.line(keyword + 1),
                body,
                superclass: header.superclass,
                interfaces: header.interfaces,
                methods,
                fields,
            });
        }
    }
    found
}

/// The types of all Java files, those of a file from the outside in.
pub fn declared<'a>(main: &[Main<'a>]) -> Vec<Type<'a>> {
    let java = main.par_iter().enumerate().filter(|(_, main)| !main.source.kotlin);
    java.flat_map_iter(|(at, main)| types_of(&main.source, at)).collect()
}
