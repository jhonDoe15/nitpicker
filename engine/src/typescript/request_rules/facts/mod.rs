//! What one file says about request classes, kept apart from its syntax tree: its classes with their decorated fields,
//! the handler parameters it binds, and the names it imports and exports.
mod links;
mod marks;
mod written;

use super::decorators;
use crate::typescript::ParsedFile;
use crate::typescript::resolve::with_side_parsed;
pub use links::Links;
pub use marks::{Decorator, Pipe};
use marks::{marks, used_pipe};
use oxc_ast::ast::{
    Class, ClassElement, Declaration, ExportDefaultDeclarationKind, FormalParameter, MethodDefinition,
    PropertyDefinition, Statement,
};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
pub use written::Base;
use written::{bases, held};

/// A type that names one class, or a list of one.
#[derive(Clone)]
pub struct Held {
    pub name: String,
    pub is_list: bool,
}

pub struct Field {
    pub name: String,
    pub held: Option<Held>,
    pub decorators: Vec<Decorator>,
    pub is_optional: bool,
    pub place: (usize, usize),
}

pub struct RequestClass {
    pub name: String,
    pub fields: Vec<Field>,
    pub bases: Vec<Base>,
    pub is_stored: bool,
    /// A GraphQL input: the schema refuses values of another basic type before any rule runs.
    pub is_schema: bool,
    /// It extends something, or has a decorator, that may bring rules this file does not show.
    pub is_open: bool,
}

/// A handler parameter that NestJS fills from the request.
pub struct Bound {
    pub held: Held,
    pub place: (usize, usize),
    /// `ValidationPipe` stands on the parameter, the handler or the controller.
    pub has_pipe: bool,
    /// The decorators of the handler and the controller that are not NestJS's own, which may hold a pipe.
    pub wrappers: Vec<String>,
}

pub struct FileFacts {
    pub path: PathBuf,
    pub classes: HashMap<String, RequestClass>,
    pub bound: Vec<Bound>,
    pub links: Links,
    pub names_pipe: bool,
}

/// What a controller says about all its handlers.
struct Controller {
    pipe: Pipe,
    wrappers: Vec<String>,
}

pub fn may_bind(text: &str) -> bool {
    text.contains("@nestjs/") && (text.contains("@Controller") || text.contains("@Resolver"))
}

pub fn is_nest(source: &str) -> bool {
    source.starts_with("@nestjs/")
}

fn wrappers(marks: &[Decorator]) -> impl Iterator<Item = String> {
    marks.iter().filter(|mark| !mark.source.as_deref().is_some_and(is_nest)).map(|mark| mark.local.clone())
}

/// Validation packages and NestJS say what their decorators do; any other may register rules for the whole class.
fn may_add_rules(mark: &Decorator) -> bool {
    !matches!(mark.source.as_deref(), Some(source) if is_nest(source) || source.starts_with("class-"))
}

impl FileFacts {
    pub fn read(path: &Path, text: &str) -> Option<FileFacts> {
        with_side_parsed(&path.to_string_lossy(), text, |parsed| {
            let mut facts = FileFacts {
                path: path.to_path_buf(),
                classes: HashMap::new(),
                bound: Vec::new(),
                links: Links::of(parsed),
                names_pipe: text.contains("Pipe"),
            };
            for statement in &parsed.program.body {
                let class = match statement {
                    Statement::ClassDeclaration(class) => Some(class),
                    Statement::ExportDeclaration(export) => match &export.declaration {
                        Declaration::ClassDeclaration(class) => Some(class),
                        _ => None,
                    },
                    Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => Some(class),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(class) = class {
                    facts.class(parsed, class);
                }
            }
            facts
        })
    }

    fn class(&mut self, parsed: &ParsedFile, class: &Class) {
        let Some(name) = class.id.as_ref().map(|name| name.name.to_string()) else { return };
        let own = marks(parsed, &self.links, &class.decorators);
        let handles = own.iter().any(|mark| {
            matches!(
                (mark.source.as_deref(), mark.name.as_str()),
                (Some("@nestjs/common"), "Controller") | (Some("@nestjs/graphql"), "Resolver")
            )
        });
        let controller = handles.then(|| Controller { pipe: used_pipe(&own), wrappers: wrappers(&own).collect() });
        let parameters: Vec<&str> =
            class.type_parameters.iter().flat_map(|list| &list.params).map(|one| one.name.name.as_str()).collect();
        let mut fields = Vec::new();
        for element in &class.body.body {
            match (element, &controller) {
                (ClassElement::PropertyDefinition(property), _) => {
                    fields.extend(self.field(parsed, property, &parameters));
                }
                (ClassElement::MethodDefinition(method), Some(controller)) => self.handler(parsed, method, controller),
                _ => {}
            }
        }
        let bases = class.heritage.as_ref().map_or(Some(Vec::new()), |heritage| bases(&heritage.expression));
        let is_schema = own.iter().any(|mark| {
            mark.source.as_deref() == Some("@nestjs/graphql") && matches!(mark.name.as_str(), "InputType" | "ArgsType")
        });
        let facts = RequestClass {
            name: name.clone(),
            fields,
            is_open: bases.is_none() || own.iter().any(may_add_rules),
            bases: bases.unwrap_or_default(),
            is_stored: own.iter().any(decorators::stores),
            is_schema,
        };
        self.classes.insert(name, facts);
    }

    fn field(&self, parsed: &ParsedFile, property: &PropertyDefinition, parameters: &[&str]) -> Option<Field> {
        let name = property.key.static_name().filter(|_| !property.r#static)?.as_str()?.to_string();
        let held = property.type_annotation.as_ref().and_then(|kind| held(&kind.type_annotation));
        Some(Field {
            name,
            held: held.filter(|held| !parameters.contains(&held.name.as_str())),
            decorators: marks(parsed, &self.links, &property.decorators),
            is_optional: property.optional || property.value.is_some(),
            place: place(parsed, property.key.span()),
        })
    }

    fn handler(&mut self, parsed: &ParsedFile, method: &MethodDefinition, controller: &Controller) {
        let own = marks(parsed, &self.links, &method.decorators);
        let pipe = used_pipe(&own).max(controller.pipe);
        for parameter in &method.value.params.items {
            let Some((held, given)) = self.bound(parsed, parameter) else { continue };
            let pipe = pipe.max(given);
            if pipe == Pipe::Other {
                continue;
            }
            self.bound.push(Bound {
                held,
                place: place(parsed, parameter.pattern.span()),
                has_pipe: pipe == Pipe::Nest,
                wrappers: wrappers(&own).chain(controller.wrappers.iter().cloned()).collect(),
            });
        }
    }

    /// What a parameter takes from the request, and the pipe it is given.
    fn bound(&self, parsed: &ParsedFile, parameter: &FormalParameter) -> Option<(Held, Pipe)> {
        let marks = marks(parsed, &self.links, &parameter.decorators);
        let [mark] = marks.as_slice() else { return None };
        let binds = match mark.source.as_deref() {
            Some("@nestjs/common") => matches!(mark.name.as_str(), "Body" | "Query" | "Param"),
            Some("@nestjs/graphql") => mark.name == "Args",
            _ => false,
        };
        let held = held(&parameter.type_annotation.as_ref()?.type_annotation)?;
        binds.then_some((held, mark.pipe))
    }
}

fn place(parsed: &ParsedFile, span: Span) -> (usize, usize) {
    (parsed.lines.line(span.start) as usize, parsed.lines.column_utf16(parsed.text, span.start) as usize + 1)
}
