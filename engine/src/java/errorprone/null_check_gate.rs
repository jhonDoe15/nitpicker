//! The precondition of `RedundantNullCheck`: whether one of the null checks in a file is one Error Prone 2.50.0 could
//! flag. The check decides per null check from the symbol of the checked expression, so each null check of the file is
//! classified instead of asking for the word `null`.
//!
//! A null check is a `==` or `!=` with the `null` literal on one side, or a call named `requireNonNull` (Error Prone
//! only looks at `java.util.Objects` and only with an option; the receiver and the option are not read here). The
//! checked expression is the other side, or the first argument. Only an identifier, `this`, a field access, a call,
//! `new` and `X.class` have a symbol; any other expression gets no row. A symbol gets a row unless it is "effectively
//! nullable":
//! - a call: a non-null annotation (read by simple name, see `non_null`) on the method or its result type gives a row,
//!   a nullable one (see `nullable`) none; a result that is a type variable gives none; otherwise a row inside a
//!   null-marked scope. `new` always gives a row.
//! - a local or resource variable: no row without an initializer, when it is not final or effectively final, when its
//!   type is a type variable, or when its initializer is `null` or anything other than a literal or a call; a literal
//!   gives a row, a call follows the call rule.
//! - any other variable (parameter, field, catch parameter, pattern binding, enum constant): annotations as for a call,
//!   no row for a type variable or a lambda parameter without a written type, otherwise a row inside a null-marked scope.
//! - a null-marked scope is the nearest element, from the symbol outwards (method, classes, package, module), that has
//!   exactly one of `NullMarked` and `NullUnmarked`.
//!
//! The gate holds when the file has a unicode escape, a syntax error, a null check that may report, or (with Lombok)
//! an annotation Lombok turns into a null check. It reads more than Error Prone does wherever the engine does not model
//! the answer (a member of another source file, a record component, a local the walk does not find): the answer there
//! is "may report".
use super::may_report::has_word;
use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use crate::java::helpers::{declarators, has_modifier, modifiers};
use crate::java::types::expr::{Binding, Receiver, unwrap};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, Method, Type, flag};
use crate::java::types::scope::{FileScope, Resolver, TYPE_DECLARATIONS, enclosing_types, type_parameter};
use tree_sitter::Node;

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

fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// `(Recently)?<stem>(Decl|Type)?`, matched whole.
fn suffixed(name: &str, stem: &str) -> bool {
    name.strip_prefix("Recently").unwrap_or(name).strip_prefix(stem).is_some_and(|rest| matches!(rest, "" | "Decl" | "Type"))
}

/// Error Prone's non-null annotation names (`(Recently)?NonNull(Decl|Type)?|NotNull|Nonnull`), by simple name.
pub fn non_null(name: &str) -> bool {
    suffixed(name, "NonNull") || matches!(name, "NotNull" | "Nonnull")
}

/// Error Prone's nullable annotation names, by simple name.
pub fn nullable(name: &str) -> bool {
    suffixed(name, "Nullable")
        || matches!(name, "CheckForNull" | "PolyNull" | "ProtoMethodMayReturnNull" | "ProtoMethodAcceptsNullParameter" | "ProtoPassThroughNullness")
        || name.strip_prefix("MonotonicNonNull").is_some_and(|rest| matches!(rest, "" | "Decl"))
}

#[derive(PartialEq)]
enum Mark {
    Marked,
    Unmarked,
}

/// Marked by a name as written or resolved whose last part is `NullMarked`: more than Error Prone's own class, so the
/// gate holds more. Unmarked only by the full name of JSpecify's, so it never holds less.
fn mark_of<'n>(names: impl IntoIterator<Item = &'n str>) -> Option<Mark> {
    let (mut marked, mut unmarked) = (false, false);
    for name in names {
        marked |= simple(name) == "NullMarked";
        unmarked |= name == NULL_UNMARKED;
    }
    match (marked, unmarked) {
        (true, false) => Some(Mark::Marked),
        (false, true) => Some(Mark::Unmarked),
        _ => None,
    }
}

fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "marker_annotation" | "annotation")
}

/// The null checks of a file: the expression each one checks.
fn checked_expressions<'t>(file: &SourceFile, root: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(root, |node| match node.kind() {
        "binary_expression" => {
            let operator = node.child_by_field_name("operator").map(|operator| file.text_of(operator));
            let (Some("==" | "!="), Some(left), Some(right)) = (operator, node.child_by_field_name("left"), node.child_by_field_name("right")) else { return };
            if unwrap(right).kind() == "null_literal" {
                found.push(left);
            } else if unwrap(left).kind() == "null_literal" {
                found.push(right);
            }
        }
        "method_invocation" if node.child_by_field_name("name").is_some_and(|name| file.text_of(name) == "requireNonNull") => {
            let first = node.child_by_field_name("arguments").and_then(|list| named_children(list).into_iter().find(|argument| !argument.kind().ends_with("comment")));
            found.extend(first);
        }
        _ => {}
    });
    found
}

/// Lombok turns `@NonNull` (any annotation with a non-null name) on a parameter into a null check that Error Prone flags.
fn writes_non_null(file: &SourceFile) -> bool {
    let mut found = false;
    walk(file.tree.root_node(), |node| {
        found |= is_annotation(node) && node.child_by_field_name("name").is_some_and(|name| non_null(simple(file.text_of(name))));
    });
    found
}

pub fn holds(file: &SourceFile, index: &TypeIndex) -> bool {
    let root = file.tree.root_node();
    if file.text.contains("\\u") || root.has_error() || (index.lombok && writes_non_null(file)) {
        return true;
    }
    if !has_word(&file.text, "null") && !has_word(&file.text, "requireNonNull") {
        return false;
    }
    let checked = checked_expressions(file, root);
    if checked.is_empty() {
        return false;
    }
    let scope = FileScope::of(file);
    let gate = Gate { file, index, scope: &scope, resolver: Resolver::new(index, file, &scope) };
    checked.into_iter().any(|expression| gate.reports(expression))
}

struct Gate<'a> {
    file: &'a SourceFile,
    index: &'a TypeIndex,
    scope: &'a FileScope,
    resolver: Resolver<'a>,
}

impl<'a> Gate<'a> {
    fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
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
            _ => true,
        }
    }

    fn parameter_name(&self, parameter: Node) -> &str {
        let named = parameter.child_by_field_name("name").or_else(|| {
            children(parameter).into_iter().find(|part| part.kind() == "variable_declarator").and_then(|part| part.child_by_field_name("name"))
        });
        named.map_or("", |name| self.text(name))
    }

    fn parameter(&self, owner: Node<'a>, name: &str) -> Option<Node<'a>> {
        let list = owner.child_by_field_name("parameters")?;
        named_children(list).into_iter().find(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter") && self.parameter_name(*part) == name)
    }

    /// The answer for a name that a declaration of this file introduces around the usage: `Some(may report)`. A name
    /// the walk does not find (a field, a local of an enclosing class, a `for` header variable) gives `None`.
    fn declared_here(&self, usage: Node<'a>, name: &str) -> Option<bool> {
        let mut inner = usage;
        let mut current = parent(usage);
        while let Some(at) = current {
            match at.kind() {
                "block" | "constructor_body" | "switch_block_statement_group" => {
                    for statement in children(at).into_iter().filter(|part| part.kind() == "local_variable_declaration" && part.start_byte() < inner.start_byte()) {
                        let named = declarators(statement).into_iter().find(|part| part.child_by_field_name("name").is_some_and(|n| self.text(n) == name));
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
                        if children(list).into_iter().any(|part| part.kind() == "identifier" && self.text(part) == name) {
                            return Some(false);
                        }
                    }
                    _ => {
                        if let Some(parameter) = self.parameter(at, name) {
                            return Some(self.variable(parameter, None));
                        }
                    }
                },
                "enhanced_for_statement" => {
                    if at.child_by_field_name("body") == Some(inner) && at.child_by_field_name("name").is_some_and(|n| self.text(n) == name) {
                        return Some(false);
                    }
                }
                "catch_clause" => {
                    let named = children(at).into_iter().find(|part| part.kind() == "catch_formal_parameter" && self.parameter_name(*part) == name);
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
                        return Some(!self.type_variable(resource.child_by_field_name("type"), resource) && self.initializer(resource.child_by_field_name("value")));
                    }
                }
                "class_body" => return None,
                _ => {}
            }
            if member_scope(at) {
                if let Some(found) = self.pattern_binding(at, name) {
                    return Some(found);
                }
                if at.kind() == "compact_constructor_declaration" {
                    // A name that is no local there is a record component, whose annotations propagate in ways this gate does not model.
                    return Some(true);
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
                "type_pattern" | "record_pattern_component" => children(node).into_iter().rev().find(|part| part.kind() == "identifier"),
                _ => None,
            };
            if binding.is_some_and(|binding| self.text(binding) == name) {
                found.push(node);
            }
        });
        (!found.is_empty()).then(|| found.into_iter().any(|node| self.variable(node, None)))
    }

    /// A local declared in `block`: it can only be flagged when it is never reassigned (or is final) and set from a
    /// literal or a call.
    fn local(&self, statement: Node<'a>, declarator: Node<'a>, block: Node<'a>) -> bool {
        let Some(value) = declarator.child_by_field_name("value") else { return false };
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
        target.is_some_and(|target| target.kind() == "identifier" && self.text(target) == name) || children(node).into_iter().any(|part| self.writes(part, name))
    }

    /// A type written as one identifier that names a type parameter in scope.
    fn type_variable(&self, written: Option<Node>, from: Node) -> bool {
        written.is_some_and(|written| written.kind() == "type_identifier" && type_parameter(self.file, from, self.text(written)).is_some())
    }

    /// Variable rule: a parameter, catch parameter, pattern binding, field, enum constant or method result, from its
    /// declaration node.
    fn variable(&self, declaration: Node, declarator: Option<Node>) -> bool {
        let modified: Vec<&str> = modifiers(declaration)
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter(|part| is_annotation(*part))
            .filter_map(|part| part.child_by_field_name("name"))
            .map(|name| simple(self.text(name)))
            .collect();
        let written = match declaration.kind() {
            "enum_constant" => None,
            "instanceof_expression" => declaration.child_by_field_name("right"),
            _ => declaration.child_by_field_name("type"),
        };
        let regions: Vec<Node> = match declaration.kind() {
            "spread_parameter" | "catch_formal_parameter" | "type_pattern" | "record_pattern_component" => children(declaration),
            _ => written.into_iter().collect(),
        };
        let mut inside = Vec::new();
        for region in regions {
            walk(region, |node| {
                inside.extend(is_annotation(node).then(|| node.child_by_field_name("name")).flatten().map(|name| simple(self.text(name))));
            });
        }
        if modified.iter().chain(&inside).any(|name| non_null(name)) {
            return true;
        }
        let array = written.is_some_and(|written| written.kind() == "array_type")
            || declaration.child_by_field_name("dimensions").is_some()
            || declarator.is_some_and(|part| part.child_by_field_name("dimensions").is_some());
        // A type-use `@Nullable String[]` sits on the element, and Error Prone flags the array in a null-marked scope.
        if !array && declaration.kind() != "spread_parameter" && modified.iter().any(|name| nullable(name)) {
            return false;
        }
        let typed = written.or_else(|| match declaration.kind() {
            "type_pattern" | "record_pattern_component" => named_children(declaration).into_iter().next(),
            _ => None,
        });
        if self.type_variable(typed, declaration) {
            return false;
        }
        self.marked_around(declaration)
    }

    /// Scope rule for a node of this file: the annotations of the methods, constructors and classes around it, then
    /// the package and the module.
    fn marked_around(&self, start: Node) -> bool {
        let mut current = Some(start);
        while let Some(node) = current {
            let element = matches!(node.kind(), "method_declaration" | "constructor_declaration" | "compact_constructor_declaration")
                || TYPE_DECLARATIONS.contains(&node.kind());
            if element {
                let names = self.resolver.annotation_names(node);
                if let Some(mark) = mark_of(names.iter().map(String::as_str)) {
                    return mark == Mark::Marked;
                }
            }
            current = parent(node);
        }
        self.beyond(&self.scope.package, true)
    }

    /// Scope rule for a member of an index class: its own annotations, then the class and the classes around it.
    fn marked_by_class(&self, class: &ClassInfo, own: &[String]) -> bool {
        if let Some(mark) = mark_of(own.iter().map(String::as_str)) {
            return mark == Mark::Marked;
        }
        let mut current = class.name.clone();
        loop {
            if let Some(info) = self.index.get(&current) {
                let named = mark_of(info.class_annotations.iter().map(String::as_str));
                let mark = if named.is_none() && info.flags & flag::NULL_MARKED != 0 { Some(Mark::Marked) } else { named };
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
        let name = if package.is_empty() { "package-info".to_string() } else { format!("{package}.package-info") };
        let on_package = self.index.get(&name).is_some_and(|info| info.flags & flag::NULL_MARKED != 0 || mark_of(info.class_annotations.iter().map(String::as_str)) == Some(Mark::Marked));
        on_package || if source { self.index.module_flags & flag::NULL_MARKED != 0 } else { self.index.module_marked(package) }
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
        body.into_iter().flat_map(|part| if part.kind() == "enum_body_declarations" { children(part) } else { vec![part] }).collect()
    }

    /// A field of the index: from this file's source, from another source file (left to the cross-file ticket), or from a class file.
    fn field(&self, class: &ClassInfo, field: &Field) -> bool {
        if class.flags & flag::SOURCE != 0 {
            return self.source_field(class, &field.name);
        }
        let names: Vec<&str> = field.annotations.iter().chain(&field.type_marks).map(|name| simple(name)).collect();
        if names.iter().any(|name| non_null(name)) {
            return true;
        }
        if names.iter().any(|name| nullable(name)) || matches!(field.generic, Type::Variable(_)) {
            return false;
        }
        self.marked_by_class(class, &[])
    }

    fn source_field(&self, class: &ClassInfo, name: &str) -> bool {
        let Some(declaration) = self.class_node(&class.name) else { return true };
        for member in self.members(declaration) {
            match member.kind() {
                "field_declaration" => {
                    let named = declarators(member).into_iter().find(|part| part.child_by_field_name("name").is_some_and(|n| self.text(n) == name));
                    if let Some(declarator) = named {
                        return self.variable(member, Some(declarator));
                    }
                }
                "enum_constant" if member.child_by_field_name("name").is_some_and(|n| self.text(n) == name) => return self.variable(member, None),
                _ => {}
            }
        }
        // A record component or a field Lombok writes.
        true
    }

    fn field_access(&self, access: Node) -> bool {
        let (Some(field), Some(object)) = (access.child_by_field_name("field"), access.child_by_field_name("object")) else { return true };
        if field.kind() == "this" {
            return self.marked_around(access);
        }
        let class = match self.resolver.receiver(object) {
            Some(Receiver::Value(kind)) => kind.erased().name(),
            Some(Receiver::Static(class)) => class,
            None => return true,
        };
        match self.index.field(&class, self.text(field)) {
            Some((info, found)) => self.field(info, found),
            None => true,
        }
    }

    /// `X.class`: the scope of `X`.
    fn class_literal(&self, literal: Node) -> bool {
        let named = named_children(literal).into_iter().next().and_then(|written| self.resolver.type_node(written));
        let Some(Type::Class(name, _)) = named else { return true };
        let Some(info) = self.index.get(&name) else { return true };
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
        let Some(name) = call.child_by_field_name("name").map(|name| self.text(name)) else { return Vec::new() };
        let count = call.child_by_field_name("arguments").map_or(0, |list| named_children(list).iter().filter(|part| !part.kind().ends_with("comment")).count());
        let owners = match call.child_by_field_name("object") {
            Some(object) => match self.resolver.receiver(object) {
                Some(Receiver::Value(kind)) => vec![kind.erased().name()],
                Some(Receiver::Static(class)) => vec![class],
                None => Vec::new(),
            },
            None => enclosing_types(self.scope, call),
        };
        let fits = |method: &Method| method.parameters.len() == count || (method.varargs && count + 1 >= method.parameters.len());
        owners.iter().flat_map(|owner| self.index.methods(owner, name)).filter(|(_, method)| fits(method)).map(|(info, method)| (info.name.clone(), method.clone())).collect()
    }

    fn call(&self, call: Node) -> bool {
        let candidates = self.candidates(call);
        candidates.is_empty() || candidates.iter().any(|(class, method)| self.method(class, method))
    }

    fn method(&self, class: &str, method: &Method) -> bool {
        let Some(info) = self.index.get(class) else { return true };
        if info.flags & flag::SOURCE != 0 {
            return self.source_method(info, method);
        }
        let names: Vec<&str> = method.detail.annotations.iter().chain(&method.detail.result_marks).map(|name| simple(name)).collect();
        if names.iter().any(|name| non_null(name)) {
            return true;
        }
        if names.iter().any(|name| nullable(name)) || matches!(method.generic_returns, Type::Variable(_)) {
            return false;
        }
        self.marked_by_class(info, &method.detail.annotations)
    }

    fn source_method(&self, class: &ClassInfo, method: &Method) -> bool {
        let Some(declaration) = self.class_node(&class.name) else { return true };
        let declared: Vec<Node> = self
            .members(declaration)
            .into_iter()
            .filter(|member| {
                member.kind() == "method_declaration"
                    && member.child_by_field_name("name").is_some_and(|n| self.text(n) == method.name)
                    && member.child_by_field_name("parameters").map_or(0, |list| named_children(list).iter().filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter")).count())
                        == method.parameters.len()
            })
            .collect();
        // Nothing written for it: a method Lombok or the compiler adds.
        declared.is_empty() || declared.into_iter().any(|member| self.variable(member, None))
    }
}

/// The nodes in which a pattern binding's scope is searched whole.
fn member_scope(node: Node) -> bool {
    matches!(node.kind(), "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "static_initializer" | "field_declaration")
        || (node.kind() == "block" && parent(node).is_some_and(|holder| holder.kind() == "class_body"))
}
