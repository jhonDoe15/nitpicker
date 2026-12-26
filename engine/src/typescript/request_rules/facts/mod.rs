//! What one file says about request classes, kept apart from its syntax tree: its classes with their decorated fields,
//! the handler parameters it binds, and the names it imports and exports.
mod handlers;
mod marks;
mod written;

use super::decorators;
use crate::typescript::ParsedFile;
use crate::typescript::nest::modules::class_of;
use crate::typescript::nest::names::{Links, Source};
use crate::typescript::resolve::with_side_parsed;
use handlers::Controller;
pub use handlers::{Bound, Transport};
pub use marks::{Decorator, Pipe};
use marks::{marks, used_pipe};
use oxc_ast::ast::{Class, ClassElement, PropertyDefinition};
use oxc_span::{GetSpan, Span};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
pub use written::{Base, Form};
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
    /// What `@UsePipes` on the class puts before its handlers.
    pub pipe: Pipe,
    pub wrappers: Vec<String>,
    /// It extends something that does not say which classes it takes from.
    pub is_mixed: bool,
}

pub struct FileFacts {
    pub path: PathBuf,
    pub classes: HashMap<String, RequestClass>,
    pub bound: Vec<Bound>,
    /// The classes that put `ValidationPipe` before one of their handlers.
    pub piping: HashSet<String>,
    pub links: Links,
    pub names_pipe: bool,
    /// It declares something under the name of a helper, which its types then mean.
    pub declares_helper: bool,
}

pub fn may_bind(text: &str) -> bool {
    let handles = ["@Controller", "@Resolver", "@WebSocketGateway"];
    text.contains("@nestjs/") && handles.iter().any(|sign| text.contains(sign))
}

pub fn is_nest(source: &str) -> bool {
    source.starts_with("@nestjs/")
}

fn wrappers(marks: &[Decorator]) -> impl Iterator<Item = String> {
    marks
        .iter()
        .filter(|mark| !mark.source.as_deref().is_some_and(is_nest))
        .map(|mark| mark.local.clone())
}

/// Validation packages and NestJS say what their decorators do; any other may register rules for the whole class.
fn may_add_rules(mark: &Decorator) -> bool {
    !matches!(mark.source.as_deref(), Some(source) if is_nest(source) || source.starts_with("class-"))
}

fn handles(mark: &Decorator) -> bool {
    matches!(
        (mark.source.as_deref(), mark.name.as_str()),
        (Some("@nestjs/common"), "Controller")
            | (Some("@nestjs/graphql"), "Resolver")
            | (Some("@nestjs/websockets"), "WebSocketGateway")
    )
}

/// A class or type of the file under the name of one of TypeScript's helpers.
static OWN_HELPER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:class|interface|type)\s+(?:Partial|Pick|Omit|Readonly|Required)\b").expect("pattern")
});

impl Source for FileFacts {
    fn read(path: &Path, text: &str) -> Option<FileFacts> {
        with_side_parsed(&path.to_string_lossy(), text, |parsed| {
            let mut facts = FileFacts {
                path: path.to_path_buf(),
                classes: HashMap::new(),
                bound: Vec::new(),
                piping: HashSet::new(),
                links: Links::of(parsed),
                names_pipe: text.contains("Pipe"),
                declares_helper: OWN_HELPER.is_match(text),
            };
            for class in parsed.program.body.iter().filter_map(class_of) {
                facts.class(parsed, class);
            }
            facts
        })
    }
    fn path(&self) -> &Path {
        &self.path
    }
    fn links(&self) -> &Links {
        &self.links
    }
    fn declares(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }
}

impl FileFacts {
    fn class(&mut self, parsed: &ParsedFile, class: &Class) {
        let Some(name) = class.id.as_ref().map(|name| name.name.to_string()) else {
            return;
        };
        let own = marks(parsed, &self.links, &class.decorators);
        let type_parameters: Vec<&str> = class
            .type_parameters
            .iter()
            .flat_map(|list| &list.params)
            .map(|one| one.name.name.as_str())
            .collect();
        let controller = own.iter().any(handles).then(|| Controller {
            name: &name,
            pipe: used_pipe(&own),
            wrappers: wrappers(&own).collect(),
            type_parameters: type_parameters.clone(),
        });
        let mut fields = Vec::new();
        for element in &class.body.body {
            match (element, &controller) {
                (ClassElement::PropertyDefinition(property), _) => {
                    fields.extend(self.field(parsed, property, &type_parameters));
                }
                (ClassElement::MethodDefinition(method), Some(controller)) => self.handler(parsed, method, controller),
                _ => {}
            }
        }
        let bases = class
            .heritage
            .as_ref()
            .map_or(Some(Vec::new()), |heritage| bases(&heritage.expression));
        let is_schema = own.iter().any(|mark| {
            mark.source.as_deref() == Some("@nestjs/graphql") && matches!(mark.name.as_str(), "InputType" | "ArgsType")
        });
        let facts = RequestClass {
            name: name.clone(),
            fields,
            is_open: bases.is_none() || own.iter().any(may_add_rules),
            is_mixed: bases.is_none(),
            bases: bases.unwrap_or_default(),
            is_stored: own.iter().any(decorators::stores),
            is_schema,
            pipe: used_pipe(&own),
            wrappers: wrappers(&own).collect(),
        };
        self.classes.insert(name, facts);
    }

    fn field(&self, parsed: &ParsedFile, property: &PropertyDefinition, parameters: &[&str]) -> Option<Field> {
        let name = property
            .key
            .static_name()
            .filter(|_| !property.r#static)?
            .as_str()?
            .to_string();
        let held = property
            .type_annotation
            .as_ref()
            .and_then(|kind| held(&kind.type_annotation));
        Some(Field {
            name,
            held: held.filter(|held| !parameters.contains(&held.name.as_str())),
            decorators: marks(parsed, &self.links, &property.decorators),
            is_optional: property.optional || property.value.is_some(),
            place: place(parsed, property.key.span()),
        })
    }
}

fn place(parsed: &ParsedFile, span: Span) -> (usize, usize) {
    (
        parsed.lines.line(span.start) as usize,
        parsed.lines.column_utf16(parsed.text, span.start) as usize + 1,
    )
}
