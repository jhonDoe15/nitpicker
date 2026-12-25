mod uses;

use super::mentions::words;
use super::objects::flow::{Flow, Passed};
use crate::typescript::ParsedFile;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind};
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, Span};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashSet};
use uses::Uses;

const ENVIRONMENTS: &[&str] = &["process.env", "import.meta.env", "Bun.env"];
const SAME_KEYS: &[&str] = &[
    "and",
    "merge",
    "extend",
    "safeExtend",
    "refine",
    "superRefine",
    "check",
    "strict",
    "strip",
    "passthrough",
    "loose",
    "partial",
    "required",
    "readonly",
    "describe",
    "meta",
    "catchall",
];
const OBJECTS: &[&str] = &["object", "strictObject", "looseObject"];
const MOST_STEPS: usize = 500;
const GROUPS: &[&str] = &["server", "client", "shared"];
const VALUES: &[&str] = &["runtimeEnv", "runtimeEnvStrict", "experimental__runtimeEnv"];

pub struct Key {
    pub name: String,
    pub line: usize,
    pub column: usize,
    pub read: bool,
}

pub struct Schema {
    pub shown: String,
    pub file: String,
    pub keys: Vec<Key>,
    pub names: BTreeSet<String>,
    pub shapes: BTreeSet<String>,
    pub handed_on: bool,
    pub passed: BTreeSet<Passed>,
}

type Property<'a> = &'a ObjectProperty<'a>;

struct Reader<'s, 'a> {
    file: &'s ParsedFile<'a>,
    semantic: &'s Semantic<'a>,
    steps: Cell<usize>,
    symbols: RefCell<BTreeSet<SymbolId>>,
}

struct Read<'a> {
    keys: Vec<Property<'a>>,
    values: Vec<Property<'a>>,
}

pub fn may_declare(text: &str) -> bool {
    ENVIRONMENTS.iter().any(|name| text.contains(name))
        && (text.contains("createEnv(") || text.contains("arse("))
        && text.contains("z.")
}

fn first<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    call.arguments.first().and_then(Argument::as_expression)
}

fn is_setting(name: &str) -> bool {
    name.len() > 3
        && name.starts_with(|first: char| first.is_ascii_uppercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

impl<'a> Reader<'_, 'a> {
    fn constant(&self, expression: &'a Expression<'a>) -> &'a Expression<'a> {
        let inner = expression.get_inner_expression();
        let Expression::Identifier(id) = inner else {
            return inner;
        };
        let scoping = self.semantic.scoping();
        let declared = id
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        let Some(symbol) = declared.filter(|_| self.steps.get() < MOST_STEPS) else {
            return inner;
        };
        self.steps.set(self.steps.get() + 1);
        match self.semantic.nodes().kind(scoping.symbol_declaration(symbol)) {
            AstKind::VariableDeclarator(declarator) if declarator.id.is_binding_identifier() => {
                self.symbols.borrow_mut().insert(symbol);
                declarator.init.as_ref().map_or(inner, |init| self.constant(init))
            }
            _ => inner,
        }
    }

    fn object(&self, expression: &'a Expression<'a>) -> Option<&'a ObjectExpression<'a>> {
        match self.constant(expression) {
            Expression::ObjectExpression(object) => Some(object),
            Expression::StaticMemberExpression(member) => {
                self.object(self.property(self.object(&member.object)?, &member.property.name)?)
            }
            _ => None,
        }
    }

    fn property(&self, object: &'a ObjectExpression<'a>, name: &str) -> Option<&'a Expression<'a>> {
        object.properties.iter().find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) if property.key.is_specific_static_name(name) => {
                Some(&property.value)
            }
            _ => None,
        })
    }

    fn properties(&self, expression: &'a Expression<'a>, found: &mut Vec<Property<'a>>) {
        let Some(object) = self.object(expression) else { return };
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => found.push(property),
                ObjectPropertyKind::SpreadProperty(spread) => self.properties(&spread.argument, found),
            }
        }
    }

    fn schema(&self, expression: &'a Expression<'a>, found: &mut Vec<Property<'a>>) -> bool {
        let Expression::CallExpression(call) = self.constant(expression) else {
            return false;
        };
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let name = member.property.name.as_str();
        if OBJECTS.contains(&name) {
            if let Some(shape) = first(call) {
                self.properties(shape, found);
            }
            return true;
        }
        if !SAME_KEYS.contains(&name) || !self.schema(&member.object, found) {
            return false;
        }
        match (name, first(call)) {
            ("extend" | "safeExtend", Some(shape)) => self.properties(shape, found),
            ("and" | "merge", Some(other)) => {
                self.schema(other, found);
            }
            _ => {}
        }
        true
    }

    fn created(&self, call: &'a CallExpression<'a>) -> Option<Read<'a>> {
        let options = self.object(first(call)?)?;
        let mut read = Read {
            keys: Vec::new(),
            values: Vec::new(),
        };
        for name in GROUPS {
            if let Some(group) = self.property(options, name) {
                self.properties(group, &mut read.keys);
            }
        }
        let listed = self.symbols.take();
        for name in VALUES {
            if let Some(group) = self.property(options, name) {
                self.properties(group, &mut read.values);
            }
        }
        self.symbols.replace(listed);
        Some(read)
    }

    fn parsed(&self, call: &'a CallExpression<'a>) -> Option<(Read<'a>, bool)> {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        let wrapped = match member.property.name.as_str() {
            "parse" | "parseAsync" => false,
            "safeParse" | "safeParseAsync" => true,
            _ => return None,
        };
        let argument = first(call)?;
        let source = self.constant(argument);
        let written = self.file.slice(source.span().start, source.span().end);
        if !ENVIRONMENTS.iter().any(|name| written.contains(name)) {
            return None;
        }
        let mut read = Read {
            keys: Vec::new(),
            values: Vec::new(),
        };
        self.properties(argument, &mut read.values);
        self.symbols.borrow_mut().clear();
        self.schema(&member.object, &mut read.keys).then_some((read, wrapped))
    }

    fn within(&self, span: Span, at: usize) -> bool {
        (span.start as usize..span.end as usize).contains(&at)
    }

    fn is_retired(&self, property: Property<'a>) -> bool {
        let written = self.file.slice(property.span.start, property.span.end);
        let mut start = property.span.start;
        let above = |comment: &&oxc_ast::ast::Comment| comment.span.end <= property.span.start;
        for comment in self.file.program.comments.iter().rev().filter(above) {
            if !self.file.slice(comment.span.end, start).trim().is_empty() {
                break;
            }
            if self
                .file
                .slice(comment.span.start, comment.span.end)
                .to_ascii_lowercase()
                .contains("deprecated")
            {
                return true;
            }
            start = comment.span.start;
        }
        ["z.undefined(", "z.never(", "deprecated"]
            .iter()
            .any(|word| written.contains(word))
    }

    fn keys(&self, read: &Read<'a>) -> Vec<Key> {
        let (mut keys, mut known) = (Vec::new(), HashSet::new());
        for property in &read.keys {
            let written = property.key.static_name();
            let Some(name) = written.and_then(|name| name.as_str().map(str::to_string)) else {
                continue;
            };
            let start = property.key.span().start;
            if !is_setting(&name) || !known.insert(start) {
                continue;
            }
            let own = |at: usize| {
                let passed =
                    |value: &Property<'a>| value.key.is_specific_static_name(&name) && self.within(value.span, at);
                self.within(property.span, at)
                    || read.values.iter().any(&passed)
                    || self
                        .file
                        .program
                        .comments
                        .iter()
                        .any(|comment| self.within(comment.span, at))
            };
            let mentioned = words(self.file.text).any(|(at, word)| word == name && !own(at));
            keys.push(Key {
                line: self.file.lines.line(start) as usize,
                column: self.file.lines.column_utf16(self.file.text, start) as usize,
                read: mentioned || self.is_retired(property),
                name,
            });
        }
        keys
    }
}

pub fn read(shown: &str, file: &str, text: &str) -> Vec<Schema> {
    crate::typescript::with_parsed(shown, text, |parsed| {
        if parsed.panicked || !parsed.errors.is_empty() {
            return Vec::new();
        }
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(parsed.program)
            .semantic;
        let mut schemas = Vec::new();
        for node in semantic.nodes().iter() {
            let AstKind::CallExpression(call) = node.kind() else {
                continue;
            };
            let (steps, symbols) = (Cell::new(0), RefCell::new(BTreeSet::new()));
            let reader = Reader {
                file: parsed,
                semantic: &semantic,
                steps,
                symbols,
            };
            let created = matches!(&call.callee, Expression::Identifier(id) if id.name == "createEnv");
            let read = if created {
                reader.created(call).map(|read| (read, false))
            } else {
                reader.parsed(call)
            };
            let Some((read, wrapped)) = read else { continue };
            let uses = Uses::of(&semantic, &reader.symbols.borrow());
            let mut flow = Flow::new(&semantic);
            flow.wrapped = wrapped;
            flow.value(node.id());
            schemas.push(Schema {
                shown: shown.to_string(),
                file: file.to_string(),
                keys: reader.keys(&read),
                names: flow.names,
                shapes: uses.exported,
                handed_on: flow.handed_on || uses.listed,
                passed: flow.passed,
            });
        }
        schemas
    })
}
