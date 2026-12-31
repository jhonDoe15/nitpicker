//! Turns the syntax into the operations of the document, with the rules of both formatters on where a line may
//! break.
mod annotations;
mod branches;
mod declare;
mod express;
mod statements;
mod switches;
mod types;

use super::doc::{Blank, Builder, Fill, Indent, Tag, ZERO};
use super::input::Input;
use super::syntax::{Child, Node, NodeKind, TypeKind};
use super::{Options, Release};
use std::collections::HashSet;

/// Annotations on the type and not on the declaration, when they are imported.
const TYPE_ANNOTATIONS: [&str; 4] = [
    "org.jspecify.annotations.NonNull",
    "org.jspecify.annotations.Nullable",
    "org.checkerframework.checker.nullness.qual.NonNull",
    "org.checkerframework.checker.nullness.qual.Nullable",
];

/// The palantir-java-format release that no longer breaks before every `switch` that is the value of a variable, nor
/// once more behind each `case … ->`.
const PLAIN_SWITCHES: Release = (2, 99);

pub struct Visitor<'i, 't> {
    pub builder: Builder<'i, 't>,
    pub input: &'i Input<'t>,
    pub unit: i32,
    pub is_palantir: bool,
    /// Whether the original is palantir-java-format since `PLAIN_SWITCHES`.
    has_plain_switches: bool,
    type_annotations: HashSet<&'t str>,
}

impl<'i, 't> Visitor<'i, 't> {
    pub fn new(input: &'i Input<'t>, options: Options) -> Self {
        Visitor {
            builder: Builder::new(input, options.is_palantir),
            input,
            unit: options.unit,
            is_palantir: options.is_palantir,
            has_plain_switches: options.release >= PLAIN_SWITCHES,
            type_annotations: HashSet::new(),
        }
    }

    fn plus(&self, columns: i32) -> Indent {
        Indent::Const(columns * self.unit)
    }

    /// Four more columns when the break was taken.
    fn plus_if(&self, tag: Tag) -> Indent {
        Indent::If(tag, 4 * self.unit, 0)
    }

    fn token(&mut self, text: &str) {
        self.builder.token(text, ZERO, None);
    }

    /// The signs of an operator, each a token of its own.
    fn signs(&mut self, operator: &str) {
        for at in 0..operator.len() {
            self.token(&operator[at..=at]);
        }
    }

    fn closing_brace(&mut self) {
        let indent = self.plus(2);
        self.builder.token("}", indent, None);
    }

    fn opening_brace(&mut self) {
        let indent = self.plus(2);
        self.builder.token("{", ZERO, Some(indent));
    }

    fn drop_semicolons(&mut self) {
        while self.builder.peek() == ";" {
            self.builder.forced();
            self.token(";");
        }
    }

    /// Items with a sign and a break between them.
    fn list(&mut self, items: &[Node<'t>], sign: &str, fill: Fill) {
        for (at, item) in items.iter().enumerate() {
            if at > 0 {
                self.token(sign);
                self.builder.break_op(fill, " ", ZERO);
            }
            self.scan(item);
        }
    }

    pub fn file(&mut self, node: &Node<'t>) {
        let NodeKind::File {
            package,
            imports,
            types,
            module,
        } = &node.kind
        else {
            return;
        };
        let mut is_after_first = false;
        if let Some(package) = package {
            self.scan(package);
            self.builder.forced();
            is_after_first = true;
        }
        self.drop_semicolons();
        for (at, import) in imports.iter().enumerate() {
            if at == 0 && is_after_first {
                self.builder.blank(Blank::Yes);
            }
            self.builder.blank(Blank::Preserve);
            self.scan(import);
            self.builder.has_failed |= self.is_palantir && self.builder.peek() == ";";
            self.builder.forced();
        }
        is_after_first |= !imports.is_empty();
        self.drop_semicolons();
        for declared in types.iter().chain(module.as_deref()) {
            if is_after_first {
                self.builder.blank(Blank::Yes);
            }
            self.scan(declared);
            self.builder.forced();
            is_after_first = true;
            if !matches!(declared.kind, NodeKind::Module { .. }) {
                self.drop_semicolons();
            }
        }
        self.builder.drain();
    }

    fn import(&mut self, name: &Child<'t>) {
        let text = &self.input.text[name.start..name.end];
        let simple = text.rsplit('.').next().unwrap_or(text);
        if !self.is_palantir && TYPE_ANNOTATIONS.contains(&text) {
            self.type_annotations.insert(simple);
        }
        self.token("import");
        self.builder.space();
        if self.builder.peek() == "module" && !matches!(self.builder.peek_at(1), "." | ";") {
            self.builder.has_failed |= self.is_palantir;
            self.token("module");
            self.builder.space();
        }
        if self.builder.peek() == "static" {
            self.token("static");
            self.builder.space();
        }
        self.dotted(name);
        self.token(";");
    }

    /// A qualified name that never breaks.
    fn dotted(&mut self, node: &Node<'t>) {
        match &node.kind {
            NodeKind::Select(on, name) => {
                self.dotted(on);
                self.token(".");
                self.token(name);
            }
            NodeKind::Identifier(name) => self.token(name),
            _ => self.builder.has_failed = true,
        }
    }

    pub fn scan(&mut self, node: &Node<'t>) {
        match &node.kind {
            NodeKind::Import(name) => self.import(name),
            NodeKind::Package(annotations, name) => {
                for annotation in annotations {
                    self.builder.forced();
                    self.scan(annotation);
                }
                if !annotations.is_empty() {
                    self.builder.forced();
                }
                self.builder.open(self.plus(4));
                self.token("package");
                self.builder.space();
                self.dotted(name);
                self.builder.close();
                self.token(";");
            }
            NodeKind::Module {
                annotations,
                name,
                directives,
            } => self.module(annotations, name, directives),
            NodeKind::Type(declared) => match declared.kind {
                TypeKind::Class | TypeKind::Interface => self.class(declared),
                TypeKind::Enum => self.enumeration(declared),
                TypeKind::Record => self.record(declared),
                TypeKind::Annotation => self.annotation_type(declared),
                TypeKind::Implicit => {
                    self.builder.has_failed |= self.is_palantir;
                    self.builder.open(self.plus(-2));
                    self.body(&declared.members, false, true);
                    self.builder.close();
                }
            },
            NodeKind::Method(method) => self.method(method),
            NodeKind::Variable(variable) => {
                let is_vertical = Self::has_arguments(&variable.modifiers.annotations);
                self.variables(&[node], false, is_vertical);
            }
            kind if self.statement(kind) => {}
            _ => self.expression(node),
        }
    }
}
