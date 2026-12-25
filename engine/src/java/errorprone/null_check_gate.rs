//! RedundantNullCheck (Error Prone 2.50.0): the classifier that decides, for the expression a `==`/`!=` null check
//! tests, whether Error Prone reports it. Error Prone decides from the symbol of the checked expression: only an
//! identifier, `this`, a field access, a call, `new` and `X.class` have one, and a symbol gets a row unless it is
//! "effectively nullable":
//! - a call: a non-null annotation (read by simple name, see `non_null`) on the method or its result type gives a row,
//!   a nullable one (see `nullable`) none; a result that is a type variable gives none; otherwise a row inside a
//!   null-marked scope. `new` always gives a row.
//! - a local or resource variable: no row without an initializer, when it is not final or effectively final, when its
//!   type is a type variable, or when its initializer is `null` or anything other than a literal or a call; a literal
//!   gives a row, a call follows the call rule.
//! - any other variable (parameter, field, catch parameter, pattern binding, enum constant): annotations as for a call,
//!   no row for a type variable or a lambda parameter without a written type, otherwise a row inside a null-marked scope.
//! - a null-marked scope is the nearest element, from the symbol outwards (method, classes, package, module), that has
//!   exactly one of `NullMarked` and `NullUnmarked` (JSpecify's, by full name).
//!
//! Annotations are read as `null_check_annotations` says; records, pattern bindings and other source files as
//! `null_check_places` says. The classifier answers `Row`, `NoRow` or `Unsure`. It is unsure wherever the engine does
//! not model the answer (a local the walk does not find, a pattern binding whose scope the gate does not prove, a call
//! it cannot resolve whose candidates disagree, a member Lombok writes, an annotation class it does not know on an
//! array, a `NullMarked` name it cannot resolve): the check then leaves the file to Error Prone.
use super::null_check_annotations::said;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::{Binding, Receiver, unwrap};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, Method, Type, flag};
use crate::java::types::scope::{FileScope, Resolver, TYPE_DECLARATIONS, enclosing_types, type_parameter};
use std::cell::Cell;
use std::collections::HashMap;
use tree_sitter::Node;

const NULL_MARKED: &str = "org.jspecify.annotations.NullMarked";
const NULL_UNMARKED: &str = "org.jspecify.annotations.NullUnmarked";

/// The kinds that are a literal other than `null` (a class literal is not one).
const LITERALS: &[&str] = &[
    "string_literal",
    "character_literal",
    "decimal_integer_literal",
    "hex_integer_literal",
    "octal_integer_literal",
    "binary_integer_literal",
    "decimal_floating_point_literal",
    "hex_floating_point_literal",
    "true",
    "false",
];

/// `(Recently)?<stem>(Decl|Type)?`, matched whole.
fn suffixed(name: &str, stem: &str) -> bool {
    name.strip_prefix("Recently")
        .unwrap_or(name)
        .strip_prefix(stem)
        .is_some_and(|rest| matches!(rest, "" | "Decl" | "Type"))
}

/// Error Prone's non-null annotation names (`(Recently)?NonNull(Decl|Type)?|NotNull|Nonnull`), by simple name.
pub fn non_null(name: &str) -> bool {
    suffixed(name, "NonNull") || matches!(name, "NotNull" | "Nonnull")
}

/// Error Prone's nullable annotation names, by simple name.
pub fn nullable(name: &str) -> bool {
    suffixed(name, "Nullable")
        || matches!(
            name,
            "CheckForNull"
                | "PolyNull"
                | "ProtoMethodMayReturnNull"
                | "ProtoMethodAcceptsNullParameter"
                | "ProtoPassThroughNullness"
        )
        || name
            .strip_prefix("MonotonicNonNull")
            .is_some_and(|rest| matches!(rest, "" | "Decl"))
}

#[derive(PartialEq)]
enum Mark {
    Marked,
    Unmarked,
}

/// The expression a `==` or `!=` null check tests, and the offset of its operator (javac's position of a binary).
pub fn null_check<'t>(file: &SourceFile, node: Node<'t>) -> Option<(usize, Node<'t>)> {
    if node.tag() != "binary_expression" {
        return None;
    }
    let operator = node
        .child_by_field_name("operator")
        .filter(|operator| matches!(file.text_of(*operator), "==" | "!="))?;
    let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
    if unwrap(right).kind() == "null_literal" {
        Some((operator.start_byte(), left))
    } else if unwrap(left).kind() == "null_literal" {
        Some((operator.start_byte(), right))
    } else {
        None
    }
}

/// What Error Prone does with a null check.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Row,
    NoRow,
    /// The engine does not model the answer.
    Unsure,
}

pub struct Gate<'a> {
    file: &'a SourceFile,
    index: &'a TypeIndex,
    scope: &'a FileScope,
    resolver: Resolver<'a>,
    /// Set when an answer was given without the engine modelling it.
    unsure: Cell<bool>,
    /// The source file that declares each class of the run, and the run's number (`JavaProject::run`).
    sources: Option<(&'a HashMap<String, String>, u64)>,
}

impl<'a> Gate<'a> {
    pub fn new(file: &'a SourceFile, index: &'a TypeIndex, scope: &'a FileScope) -> Self {
        Gate {
            file,
            index,
            scope,
            resolver: Resolver::exact(index, file, scope),
            unsure: Cell::new(false),
            sources: None,
        }
    }

    /// Lets the gate read the declarations of other source files of the run.
    pub fn with_sources(self, sources: Option<(&'a HashMap<String, String>, u64)>) -> Self {
        Gate { sources, ..self }
    }

    pub(super) fn sources(&self) -> Option<&'a HashMap<String, String>> {
        self.sources.map(|(sources, _)| sources)
    }

    pub(super) fn run(&self) -> u64 {
        self.sources.map_or(u64::MAX, |(_, run)| run)
    }

    pub(super) fn file_path(&self) -> &'a str {
        &self.file.path
    }

    pub(super) fn was_unsure(&self) -> bool {
        self.unsure.get()
    }

    /// Whether Error Prone flags a null check of this expression.
    pub fn verdict(&self, expression: Node<'a>) -> Verdict {
        self.unsure.set(false);
        let row = self.reports(expression);
        match (self.unsure.get(), row) {
            (true, _) => Verdict::Unsure,
            (false, true) => Verdict::Row,
            (false, false) => Verdict::NoRow,
        }
    }

    /// An answer the engine does not model: it says "row" and the verdict becomes unsure.
    pub(super) fn guess(&self) -> bool {
        self.unsure.set(true);
        true
    }

    /// A mark by the names of the annotations on one element. Only JSpecify's `NullMarked` and `NullUnmarked` count for
    /// Error Prone; another one is ignored, and a name left unresolved makes the verdict unsure.
    fn mark_of<'n>(&self, names: impl IntoIterator<Item = &'n str>) -> Option<Mark> {
        let (mut marked, mut unmarked) = (false, false);
        for name in names {
            // Error Prone reads JSpecify's by full name only; a name the engine could not resolve may still be it.
            if name == NULL_MARKED {
                marked = true;
            } else if !name.contains('.') && matches!(name, "NullMarked" | "NullUnmarked") {
                self.guess();
            }
            unmarked |= name == NULL_UNMARKED;
        }
        match (marked, unmarked) {
            (true, false) => Some(Mark::Marked),
            (false, true) => Some(Mark::Unmarked),
            _ => None,
        }
    }

    pub(super) fn text(&self, node: Node) -> &'a str {
        self.file.text_of(node)
    }

    pub(super) fn file(&self) -> &'a SourceFile {
        self.file
    }

    pub(super) fn file_text(&self) -> &'a str {
        &self.file.text
    }

    pub(super) fn resolver(&self) -> &Resolver<'a> {
        &self.resolver
    }

    pub(super) fn index(&self) -> &'a TypeIndex {
        self.index
    }

    /// Whether Error Prone could flag a null check of this expression.
    fn reports(&self, expression: Node) -> bool {
        match expression.kind() {
            "object_creation_expression" => true,
            "identifier" => self.identifier(expression),
            "this" => self.marked_around(expression),
            "field_access" => self.field_access(expression),
            "method_invocation" => self.call(expression),
            "class_literal" => self.class_literal(expression),
            _ => false,
        }
    }

    fn identifier(&self, usage: Node) -> bool {
        let name = self.text(usage);
        if let Some(found) = self.declared_here(usage, name) {
            return found;
        }
        match self.resolver.binding(usage, name) {
            Some(Binding::Field(_, class, field)) => self.field(class, field),
            _ => self.own_record_field(usage, name).unwrap_or_else(|| self.guess()),
        }
    }

    fn parameter_name(&self, parameter: Node) -> &str {
        let named = parameter.child_by_field_name("name").or_else(|| {
            children(parameter)
                .into_iter()
                .find(|part| part.kind() == "variable_declarator")
                .and_then(|part| part.child_by_field_name("name"))
        });
        named.map_or("", |name| self.text(name))
    }

    fn parameter(&self, owner: Node<'a>, name: &str) -> Option<Node<'a>> {
        let list = owner.child_by_field_name("parameters")?;
        named_children(list).into_iter().find(|part| {
            matches!(part.kind(), "formal_parameter" | "spread_parameter") && self.parameter_name(*part) == name
        })
    }

    /// The answer for a name that a declaration of this file introduces around the usage: `Some(may report)`. A name
    /// the walk does not find (a field, a local of an enclosing class, a `for` header variable) gives `None`.
    fn declared_here(&self, usage: Node<'a>, name: &str) -> Option<bool> {
        match self.binding_in_scope(usage, name) {
            Some((binding, false)) => return Some(self.variable(binding, None)),
            // A binding seen through a class body: the class may have a member of the name.
            Some((_, true)) => return Some(self.guess()),
            None => {}
        }
        let mut inner = usage;
        let mut current = parent(usage);
        while let Some(at) = current {
            match at.kind() {
                "block" | "constructor_body" | "switch_block_statement_group" => {
                    for statement in children(at).into_iter().filter(|part| {
                        part.kind() == "local_variable_declaration" && part.start_byte() < inner.start_byte()
                    }) {
                        let named = declarators(statement)
                            .into_iter()
                            .find(|part| part.child_by_field_name("name").is_some_and(|n| self.text(n) == name));
                        if let Some(declarator) = named {
                            return Some(self.local(statement, declarator, at));
                        }
                    }
                }
                "method_declaration" | "constructor_declaration" => {
                    if let Some(parameter) = self.parameter(at, name) {
                        return Some(self.variable(parameter, None));
                    }
                }
                "lambda_expression" => match at.child_by_field_name("parameters") {
                    Some(list) if list.kind() == "identifier" => {
                        if self.text(list) == name {
                            return Some(false);
                        }
                    }
                    Some(list) if list.kind() == "inferred_parameters" => {
                        if children(list)
                            .into_iter()
                            .any(|part| part.kind() == "identifier" && self.text(part) == name)
                        {
                            return Some(false);
                        }
                    }
                    _ => {
                        if let Some(parameter) = self.parameter(at, name) {
                            // `(var x) -> ...` declares no type: Error Prone takes the parameter as nullable.
                            let implicit = parameter
                                .child_by_field_name("type")
                                .is_some_and(|written| self.text(written) == "var");
                            if implicit {
                                return Some(self.annotated(parameter, None).unwrap_or(false));
                            }
                            return Some(self.variable(parameter, None));
                        }
                    }
                },
                "for_statement" => {
                    let declared = children(at).into_iter().filter(|part| {
                        part.kind() == "local_variable_declaration" && part.end_byte() <= usage.start_byte()
                    });
                    for statement in declared {
                        let named = declarators(statement)
                            .into_iter()
                            .find(|part| part.child_by_field_name("name").is_some_and(|n| self.text(n) == name));
                        if let Some(declarator) = named {
                            return Some(self.local(statement, declarator, at));
                        }
                    }
                }
                "enhanced_for_statement" => {
                    if at.child_by_field_name("body") == Some(inner)
                        && at.child_by_field_name("name").is_some_and(|n| self.text(n) == name)
                    {
                        return Some(false);
                    }
                }
                "catch_clause" => {
                    let named = children(at)
                        .into_iter()
                        .find(|part| part.kind() == "catch_formal_parameter" && self.parameter_name(*part) == name);
                    if let Some(parameter) = named.filter(|_| inner.kind() == "block") {
                        return Some(self.variable(parameter, None));
                    }
                }
                "try_with_resources_statement" => {
                    let resources = at.child_by_field_name("resources").map(children).unwrap_or_default();
                    let named = resources.into_iter().find(|part| {
                        part.kind() == "resource"
                            && part.child_by_field_name("name").is_some_and(|n| self.text(n) == name)
                            && (inner.kind() == "block" || part.end_byte() <= usage.start_byte())
                    });
                    if let Some(resource) = named {
                        return Some(
                            !self.type_variable(resource.child_by_field_name("type"), resource)
                                && self.initializer(resource.child_by_field_name("value")),
                        );
                    }
                }
                // A class written in a method sees that method's variables, unless the class itself has a field of the name.
                // Enums, interfaces and records written in a method are static: they see none of its variables.
                "enum_body" | "interface_body" | "annotation_type_body" => return None,
                "class_body" => match self.resolver.binding(usage, name) {
                    Some(Binding::Local(_))
                        if parent(at).is_some_and(|holder| {
                            matches!(holder.kind(), "object_creation_expression" | "class_declaration")
                        }) => {}
                    _ => return None,
                },
                _ => {}
            }
            if member_scope(at) {
                if let Some(found) = self.pattern_binding(at, name) {
                    return Some(found);
                }
                if at.kind() == "compact_constructor_declaration" {
                    if let Some(found) = self.compact_parameter(at, name) {
                        return Some(found);
                    }
                }
            }
            inner = at;
            current = parent(at);
        }
        None
    }

    /// A pattern binding of that name anywhere in a member, whose flow scope is not worked out: it may report when any may.
    fn pattern_binding(&self, member: Node<'a>, name: &str) -> Option<bool> {
        let mut found = Vec::new();
        walk(member, |node| {
            let binding = match node.kind() {
                "instanceof_expression" => node.child_by_field_name("name"),
                "type_pattern" | "record_pattern_component" => children(node)
                    .into_iter()
                    .rev()
                    .find(|part| part.kind() == "identifier"),
                _ => None,
            };
            if binding.is_some_and(|binding| self.text(binding) == name) {
                found.push(node);
            }
        });
        (!found.is_empty()).then(|| {
            self.guess();
            found.into_iter().any(|node| self.variable(node, None))
        })
    }

    /// A local declared in `block`: it can only be flagged when it is never reassigned (or is final) and set from a
    /// literal or a call.
    fn local(&self, statement: Node<'a>, declarator: Node<'a>, block: Node<'a>) -> bool {
        let Some(value) = declarator.child_by_field_name("value") else {
            return false;
        };
        let name = declarator.child_by_field_name("name").map_or("", |n| self.text(n));
        if self.type_variable(statement.child_by_field_name("type"), statement) {
            return false;
        }
        if !has_modifier(statement, "final") && self.writes(block, name) {
            return false;
        }
        self.initializer(Some(value))
    }

    fn initializer(&self, value: Option<Node>) -> bool {
        match value {
            Some(value) if value.kind() == "method_invocation" => self.call(value),
            Some(value) => LITERALS.contains(&value.kind()),
            None => false,
        }
    }

    /// An assignment or `++`/`--` of that name inside a block, outside the class bodies in it (a write there may be to
    /// another variable of the same name).
    fn writes(&self, node: Node, name: &str) -> bool {
        if node.kind() == "class_body" {
            return false;
        }
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => named_children(node).into_iter().next(),
            _ => None,
        };
        target.is_some_and(|target| target.kind() == "identifier" && self.text(target) == name)
            || children(node).into_iter().any(|part| self.writes(part, name))
    }

    /// A type written as one identifier that names a type parameter in scope.
    pub(super) fn type_variable(&self, written: Option<Node>, from: Node) -> bool {
        written.is_some_and(|written| {
            written.kind() == "type_identifier" && type_parameter(self.file, from, self.text(written)).is_some()
        })
    }

    /// Variable rule: a parameter, catch parameter, pattern binding, field, enum constant or method result, from its
    /// declaration node.
    fn variable(&self, declaration: Node, declarator: Option<Node>) -> bool {
        if let Some(said) = self.annotated(declaration, declarator) {
            return said;
        }
        let written = match declaration.kind() {
            "enum_constant" => None,
            "instanceof_expression" => declaration.child_by_field_name("right"),
            "type_pattern" | "record_pattern_component" => named_children(declaration).into_iter().next(),
            _ => declaration.child_by_field_name("type"),
        };
        if self.type_variable(written, declaration) {
            return false;
        }
        self.marked_around(declaration)
    }

    /// Scope rule for a node of this file: the annotations of the methods, constructors and classes around it, then
    /// the package and the module.
    pub(super) fn marked_around(&self, start: Node) -> bool {
        let mut current = Some(start);
        while let Some(node) = current {
            let element = matches!(
                node.kind(),
                "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
            ) || TYPE_DECLARATIONS.contains(&node.kind());
            if element {
                let names = self.resolver.annotation_names(node);
                if let Some(mark) = self.mark_of(names.iter().map(String::as_str)) {
                    return mark == Mark::Marked;
                }
            }
            current = parent(node);
        }
        self.beyond(&self.scope.package, true)
    }

    /// Scope rule for a member of an index class: its own annotations, then the class and the classes around it.
    fn marked_by_class(&self, class: &ClassInfo, own: &[String]) -> bool {
        if let Some(mark) = self.mark_of(own.iter().map(String::as_str)) {
            return mark == Mark::Marked;
        }
        let mut current = class.name.clone();
        loop {
            if let Some(info) = self.index.get(&current) {
                let named = self.mark_of(info.class_annotations.iter().map(String::as_str));
                let mark = if named.is_none() && flag_marked(info) {
                    Some(Mark::Marked)
                } else {
                    named
                };
                if let Some(mark) = mark {
                    return mark == Mark::Marked;
                }
            }
            match current.rsplit_once('.') {
                Some((outer, _)) if outer.len() > class.package.len() => current = outer.to_string(),
                _ => break,
            }
        }
        self.beyond(&class.package, class.flags & flag::SOURCE != 0)
    }

    /// After the classes: a `package-info` that is marked (an unmarked one is not looked for), then the module.
    fn beyond(&self, package: &str, source: bool) -> bool {
        let name = if package.is_empty() {
            "package-info".to_string()
        } else {
            format!("{package}.package-info")
        };
        let on_package = self.index.get(&name).is_some_and(|info| {
            flag_marked(info) || self.mark_of(info.class_annotations.iter().map(String::as_str)) == Some(Mark::Marked)
        });
        on_package
            || if source {
                self.index.module_flags & flag::NULL_MARKED != 0
            } else {
                self.index.module_marked(package)
            }
    }

    fn class_node(&self, name: &str) -> Option<Node<'a>> {
        let (id, _) = self.scope.names.iter().find(|(_, known)| known.as_str() == name)?;
        let mut found = None;
        walk(self.file.tree.root_node(), |node| {
            if node.id() == *id && TYPE_DECLARATIONS.contains(&node.kind()) {
                found = Some(node);
            }
        });
        found
    }

    /// The members a type declaration writes directly.
    fn members(&self, class: Node<'a>) -> Vec<Node<'a>> {
        let body = class.child_by_field_name("body").map(children).unwrap_or_default();
        body.into_iter()
            .flat_map(|part| {
                if part.kind() == "enum_body_declarations" {
                    children(part)
                } else {
                    vec![part]
                }
            })
            .collect()
    }

    /// A field of the index: from this file's source, from another source file (left to the cross-file ticket), or from a class file.
    fn field(&self, class: &ClassInfo, field: &Field) -> bool {
        if class.flags & flag::SOURCE != 0 {
            return self.source_field(class, &field.name);
        }
        if let Some(said) = said(&field.type_marks).or_else(|| said(&field.annotations)) {
            return said;
        }
        if matches!(field.generic, Type::Variable(_)) {
            return false;
        }
        self.marked_by_class(class, &[])
    }

    /// Whether a method declaration's parameters erase to the types of an index method.
    fn same_parameters(&self, member: Node, method: &Method) -> bool {
        let list = member
            .child_by_field_name("parameters")
            .map(named_children)
            .unwrap_or_default();
        let parameters = list
            .into_iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"));
        parameters.zip(&method.parameters).all(|(parameter, wanted)| {
            let written = parameter.child_by_field_name("type").or_else(|| {
                named_children(parameter)
                    .into_iter()
                    .find(|part| part.kind() != "modifiers")
            });
            let spread =
                parameter.kind() == "spread_parameter" || parameter.child_by_field_name("dimensions").is_some();
            let found = written
                .and_then(|written| self.resolver.type_node(written))
                .map(|found| found.erased());
            match (found, spread) {
                (Some(found), false) => found == *wanted,
                (Some(found), true) => matches!(wanted, Type::Array(element) if **element == found) || found == *wanted,
                (None, _) => false,
            }
        })
    }

    pub(super) fn source_field(&self, class: &ClassInfo, name: &str) -> bool {
        let Some(declaration) = self.class_node(&class.name) else {
            return self
                .elsewhere(&class.name, |other| other.source_field(class, name))
                .unwrap_or_else(|| self.guess());
        };
        if let Some(found) = self.record_field(declaration, name) {
            return found;
        }
        for member in self.members(declaration) {
            match member.kind() {
                "field_declaration" => {
                    let named = declarators(member)
                        .into_iter()
                        .find(|part| part.child_by_field_name("name").is_some_and(|n| self.text(n) == name));
                    if let Some(declarator) = named {
                        return self.variable(member, Some(declarator));
                    }
                }
                "enum_constant" if member.child_by_field_name("name").is_some_and(|n| self.text(n) == name) => {
                    return self.variable(member, None);
                }
                _ => {}
            }
        }
        // A record component or a field Lombok writes.
        self.guess()
    }

    fn field_access(&self, access: Node) -> bool {
        let (Some(field), Some(object)) = (
            access.child_by_field_name("field"),
            access.child_by_field_name("object"),
        ) else {
            return self.guess();
        };
        if field.kind() == "this" {
            return self.marked_around(access);
        }
        let class = match self.resolver.receiver(object) {
            Some(Receiver::Value(kind)) => kind.erased().name(),
            Some(Receiver::Static(class)) => class,
            None => return self.guess(),
        };
        match self.index.field(&class, self.text(field)) {
            Some((info, found)) => self.field(info, found),
            None => self.guess(),
        }
    }

    /// `X.class`: the scope of `X`.
    fn class_literal(&self, literal: Node) -> bool {
        let named = named_children(literal)
            .into_iter()
            .next()
            .and_then(|written| self.resolver.type_node(written));
        let Some(Type::Class(name, _)) = named else {
            return self.guess();
        };
        let Some(info) = self.index.get(&name) else {
            return self.guess();
        };
        match self.class_node(&name).filter(|_| info.flags & flag::SOURCE != 0) {
            Some(declaration) => self.marked_around(declaration),
            None => self.marked_by_class(info, &[]),
        }
    }

    /// The methods a call may be: the one the resolver picks, else every method of that name and arity on the receiver.
    fn candidates(&self, call: Node) -> Vec<(String, Method)> {
        if let Some(found) = self.resolver.resolve_call(call) {
            return vec![(found.declaring, found.method)];
        }
        let Some(name) = call.child_by_field_name("name").map(|name| self.text(name)) else {
            return Vec::new();
        };
        let count = call.child_by_field_name("arguments").map_or(0, |list| {
            named_children(list)
                .iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .count()
        });
        let owners = match call.child_by_field_name("object") {
            Some(object) => match self.resolver.receiver(object) {
                Some(Receiver::Value(kind)) => vec![kind.erased().name()],
                Some(Receiver::Static(class)) => vec![class],
                None => Vec::new(),
            },
            None => enclosing_types(self.scope, call),
        };
        let fits = |method: &Method| {
            method.parameters.len() == count || (method.varargs && count + 1 >= method.parameters.len())
        };
        owners
            .iter()
            .flat_map(|owner| self.index.methods(owner, name))
            .filter(|(_, method)| fits(method))
            .map(|(info, method)| (info.name.clone(), method.clone()))
            .collect()
    }

    fn call(&self, call: Node) -> bool {
        let candidates = self.candidates(call);
        let answers: Vec<bool> = candidates
            .iter()
            .map(|(class, method)| self.method(class, method))
            .collect();
        self.agreed(&answers)
    }

    /// The one answer of several candidates; none, or candidates that differ, is a guess.
    fn agreed(&self, answers: &[bool]) -> bool {
        match answers.split_first() {
            Some((first, rest)) if rest.iter().all(|answer| answer == first) => *first,
            _ => self.guess(),
        }
    }

    fn method(&self, class: &str, method: &Method) -> bool {
        let Some(info) = self.index.get(class) else {
            return self.guess();
        };
        if info.flags & flag::SOURCE != 0 {
            return self.source_method(info, method);
        }
        if let Some(said) = said(&method.detail.result_marks).or_else(|| said(&method.detail.annotations)) {
            return said;
        }
        if matches!(method.generic_returns, Type::Variable(_)) {
            return false;
        }
        self.marked_by_class(info, &method.detail.annotations)
    }

    pub(super) fn source_method(&self, class: &ClassInfo, method: &Method) -> bool {
        let Some(declaration) = self.class_node(&class.name) else {
            return self
                .elsewhere(&class.name, |other| other.source_method(class, method))
                .unwrap_or_else(|| self.guess());
        };
        let mut declared: Vec<Node> = self
            .members(declaration)
            .into_iter()
            .filter(|member| {
                member.kind() == "method_declaration"
                    && member
                        .child_by_field_name("name")
                        .is_some_and(|n| self.text(n) == method.name)
                    && member.child_by_field_name("parameters").map_or(0, |list| {
                        named_children(list)
                            .iter()
                            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
                            .count()
                    }) == method.parameters.len()
            })
            .collect();
        if declared.len() > 1 {
            let same: Vec<Node> = declared
                .iter()
                .copied()
                .filter(|member| self.same_parameters(*member, method))
                .collect();
            if !same.is_empty() {
                declared = same;
            }
        }
        if declared.is_empty() {
            if let Some(found) = self.record_accessor(method, declaration) {
                return found;
            }
        }
        // Nothing written for it: a method Lombok or the compiler adds.
        let answers: Vec<bool> = declared.into_iter().map(|member| self.variable(member, None)).collect();
        self.agreed(&answers)
    }
}

/// The index's null-marked flag, which it sets by simple name: not when the name it saw is another package's.
fn flag_marked(info: &ClassInfo) -> bool {
    let foreign = info
        .class_annotations
        .iter()
        .any(|name| name.rsplit('.').next() == Some("NullMarked") && name != NULL_MARKED);
    info.flags & flag::NULL_MARKED != 0 && !foreign
}

/// The nodes in which a pattern binding's scope is searched whole.
fn member_scope(node: Node) -> bool {
    matches!(
        node.kind(),
        "method_declaration"
            | "constructor_declaration"
            | "compact_constructor_declaration"
            | "static_initializer"
            | "field_declaration"
    ) || (node.kind() == "block" && parent(node).is_some_and(|holder| holder.kind() == "class_body"))
}
