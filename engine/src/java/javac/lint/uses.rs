//! `deprecation` and `removal` at the uses of deprecated classes, fields, methods and constructors, as javac's
//! `checkDeprecated` gives them: not in imports, not in `case` labels, not inside the same outermost class. A use is
//! at the line of its name, or of the `.` before it; a constructor call at `new`; a method reference at its start.
use super::shown::{annotated_parameters, class_location, class_shown, method_shown};
use super::{DEPRECATION, Lint, REMOVAL, status};
use crate::engine::source::{children, parent};
use crate::java::fields::Fields;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::{Field, Method, Type};
use tree_sitter::Node;

mod inferred;

pub const BOTH: &[&str] = &[DEPRECATION, REMOVAL];

pub fn check(lint: &Lint) {
    let mut stack = vec![lint.file.tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "import_declaration" => {
                super::import(lint, node);
                continue;
            }
            "package_declaration" | "module_declaration" => continue,
            "type_identifier" => type_name(lint, node),
            "identifier" => identifier(lint, node),
            "field_access" => field_access(lint, node),
            "method_invocation" => call(lint, node),
            "method_reference" => reference(lint, node),
            "object_creation_expression" => creation(lint, node),
            "explicit_constructor_invocation" => delegation(lint, node),
            "constructor_declaration" => super::overrides::implicit_super(lint, node),
            "class_declaration" => super::overrides::default_constructor(lint, node),
            "marker_annotation" | "annotation" => annotation(lint, node),
            "record_pattern" => record_pattern(lint, node),
            "lambda_expression" => inferred::lambda(lint, node),
            "enhanced_for_statement" => inferred::enhanced_for(lint, node),
            "type_parameter" => inferred::bounded_variable(lint, node),
            _ => {}
        }
        stack.extend(children(node).into_iter().rev());
    }
}

pub fn class_use(lint: &Lint, line: usize, user: Node, class: &str) {
    let Some(info) = lint.index.get(class) else {
        lint.hand_back(BOTH, user, "class not in the index");
        return;
    };
    if let Some(removal) = status(info.flags, &info.class_annotations) {
        lint.deprecated_use(
            line,
            user,
            class,
            removal,
            class_shown(lint.index, class),
            class_location(lint.index, class),
        );
    }
}

/// A use of a method or constructor as the resolver gives it; the index's own copy holds its annotations.
pub fn method_use(lint: &Lint, line: usize, user: Node, declaring: &str, method: &Method, extra: &[String]) {
    let declared = lint.index.get(declaring).and_then(|info| {
        info.methods
            .iter()
            .find(|own| own.name == method.name && own.parameters == method.parameters)
    });
    let method = declared.unwrap_or(method);
    let Some(removal) = status(method.flags, &method.detail.annotations) else {
        return;
    };
    if annotated_parameters(lint.index, declaring, method) {
        return lint.hand_back(BOTH, user, "a parameter type javac prints with its annotations");
    }
    match method_shown(lint.index, declaring, method, extra) {
        Some(symbol) => lint.deprecated_use(
            line,
            user,
            declaring,
            removal,
            symbol,
            class_shown(lint.index, declaring),
        ),
        None => lint.hand_back(BOTH, user, "parameter types not known"),
    }
}

fn field_use(lint: &Lint, line: usize, user: Node, declaring: &str, field: &Field) {
    if let Some(removal) = status(field.flags, &field.annotations) {
        lint.deprecated_use(
            line,
            user,
            declaring,
            removal,
            field.name.clone(),
            class_shown(lint.index, declaring),
        );
    }
}

/// Leaves the file to javac when a member that is not worked out may be a deprecated one.
fn unsure(lint: &Lint, at: Node, candidates: Option<Vec<&Method>>) {
    if candidates.is_none_or(|found| {
        found.is_empty()
            || found
                .iter()
                .any(|method| status(method.flags, &method.detail.annotations).is_some())
    }) {
        lint.hand_back(BOTH, at, "member not resolved");
    }
}

fn type_name(lint: &Lint, node: Node) {
    let Some(holder) = parent(node) else { return };
    let text = lint.file.text_of(node);
    if holder.kind() == "type_parameter"
        && holder
            .named_children(&mut holder.walk())
            .find(|part| part.kind() == "type_identifier")
            == Some(node)
    {
        return;
    }
    if text == "var" && !holder.kind().starts_with("scoped") {
        return;
    }
    let scoped = holder.kind() == "scoped_type_identifier";
    if !scoped && crate::java::types::scope::type_parameter(lint.file, node, text).is_some() {
        return;
    }
    let last = scoped && holder.named_children(&mut holder.walk()).last() == Some(node);
    let prefix = |of: Node| {
        parent(of).is_some_and(|outer| outer.kind() == "scoped_type_identifier" && outer.named_child(0) == Some(of))
    };
    let qualifier = if last { prefix(holder) } else { scoped };
    let class = if last {
        match lint.resolver.generic_type_node(holder) {
            Some(Type::Class(name, _)) => Some(name),
            _ => None,
        }
    } else {
        lint.resolver.class_name(node, text)
    };
    let line = if last { super::dot_line(node) } else { Lint::line(node) };
    match class {
        Some(class) if qualifier && lint.index.get(&class).is_none() => {}
        // javac checks the component of a record twice: for its field and for its accessor.
        Some(class) if super::raw::is_record_component(if last { holder } else { node }) => {
            (0..2).for_each(|_| class_use(lint, line, node, &class))
        }
        Some(class) => class_use(lint, line, node, &class),
        None if qualifier => {}
        None => lint.hand_back(BOTH, node, "type name not resolved"),
    }
}

/// A simple name that stands for a field.
fn identifier(lint: &Lint, node: Node) {
    let Some(holder) = parent(node) else { return };
    let named = |field: &'static str| holder.field(field) == Some(node);
    let not_a_use = matches!(
        holder.kind(),
        "method_reference"
            | "scoped_identifier"
            | "labeled_statement"
            | "break_statement"
            | "continue_statement"
            | "inferred_parameters"
            | "element_value_pair"
            | "marker_annotation"
            | "annotation"
    );
    if not_a_use
        || named("name")
        || named("key")
        || (holder.kind() == "field_access" && named("field"))
        || (holder.kind() == "lambda_expression" && named("parameters"))
    {
        return;
    }
    if let Some(Binding::Field(_, declaring, field)) = lint.resolver.binding(node, lint.file.text_of(node)) {
        if holder.kind() == "switch_label" && declaring.flags & crate::java::types::model::flag::ENUM != 0 {
            return;
        }
        field_use(lint, Lint::line(node), node, &declaring.name, field);
    }
}

/// The class of a value or of a type name a member is looked up in.
fn owner_of(lint: &Lint, object: Node) -> Option<String> {
    match lint.resolver.receiver(object)? {
        Receiver::Static(class) => Some(class),
        Receiver::Value(Type::Class(class, _)) => Some(class),
        Receiver::Value(_) => None,
    }
}

/// Whether an expression is a part of a qualified type name, `java.util` in `java.util.List.of()`.
fn in_type_name(lint: &Lint, node: Node) -> bool {
    let mut current = node;
    while let Some(holder) = parent(current)
        .filter(|holder| matches!(holder.kind(), "field_access" | "method_invocation" | "method_reference"))
    {
        if holder.field("object") != Some(current)
            && !(holder.kind() == "method_reference" && holder.named_child(0) == Some(current))
        {
            return false;
        }
        if holder.kind() != "field_access" {
            return false;
        }
        if matches!(lint.resolver.receiver(holder), Some(Receiver::Static(_))) {
            return true;
        }
        current = holder;
    }
    false
}

/// The type names in a qualifier: `Doc` and `E` in `Doc.E.A`.
fn type_chain(lint: &Lint, object: Node) {
    if !matches!(object.kind(), "identifier" | "field_access") {
        return;
    }
    let Some(Receiver::Static(class)) = lint.resolver.receiver(object) else {
        return;
    };
    let line = if object.kind() == "field_access" {
        object.field("field").map_or(Lint::line(object), super::dot_line)
    } else {
        Lint::line(object)
    };
    class_use(lint, line, object, &class);
    if let Some(inner) = object.field("object").filter(|_| object.kind() == "field_access") {
        type_chain(lint, inner);
    }
}

fn field_access(lint: &Lint, node: Node) {
    let (Some(object), Some(name)) = (node.field("object"), node.field("field")) else {
        return;
    };
    let text = lint.file.text_of(name);
    if matches!(text, "this" | "super" | "class") || matches!(lint.resolver.receiver(node), Some(Receiver::Static(_))) {
        return;
    }
    if matches!(lint.resolver.type_of(object), Some(Type::Array(_))) {
        return;
    }
    let Some(owner) = owner_of(lint, object) else {
        if !in_type_name(lint, node) {
            lint.hand_back(BOTH, node, "field owner not known");
        }
        return;
    };
    type_chain(lint, object);
    match lint.index.field(&owner, text) {
        Some((declaring, field)) => field_use(lint, super::dot_line(name), node, &declaring.name, field),
        None => lint.hand_back(BOTH, node, "field not found"),
    }
}

fn call(lint: &Lint, node: Node) {
    let Some(name) = node.field("name") else { return };
    let object = node.field("object");
    if let Some(object) = object {
        type_chain(lint, object);
    }
    let line = if object.is_some() {
        super::dot_line(name)
    } else {
        Lint::line(name)
    };
    if let Some(found) = lint.resolver.resolve_call(node) {
        method_use(lint, line, node, &found.declaring, &found.method, &[]);
        return;
    }
    let text = lint.file.text_of(name);
    let owners: Vec<String> = match object {
        Some(object) => owner_of(lint, object).into_iter().collect(),
        None => crate::java::types::scope::enclosing_types(lint.scope, node),
    };
    let candidates: Vec<&Method> = owners
        .iter()
        .flat_map(|owner| lint.index.methods(owner, text))
        .map(|(_, method)| method)
        .collect();
    unsure(lint, node, (!owners.is_empty()).then_some(candidates));
}

fn constructors<'a>(lint: &'a Lint, class: Option<String>) -> Option<Vec<&'a Method>> {
    let info = lint.index.get(&class?)?;
    Some(info.methods.iter().filter(|method| method.name == "<init>").collect())
}

fn reference(lint: &Lint, node: Node) {
    let Some(first) = node.named_child(0) else { return };
    if first.kind() == "array_type" {
        return;
    }
    type_chain(lint, first);
    let taken = lint
        .resolver
        .lambda_target(node)
        .and_then(|target| lint.resolver.function_type(&target))
        .map(|(parameters, _)| parameters);
    if let Some((_, declaring, method, _)) = taken.and_then(|taken| lint.resolver.reference_method(node, &taken)) {
        method_use(lint, Lint::line(node), node, &declaring.name, method, &[]);
        return;
    }
    let name = children(node)
        .last()
        .map(|last| lint.file.text_of(*last))
        .unwrap_or_default();
    let owner = lint.resolver.reference_owner(node).map(|(kind, _)| kind.name());
    if name == "new" {
        unsure(lint, node, constructors(lint, owner));
    } else {
        unsure(
            lint,
            node,
            owner.map(|owner| {
                lint.index
                    .methods(&owner, name)
                    .into_iter()
                    .map(|(_, method)| method)
                    .collect()
            }),
        );
    }
}

fn creation(lint: &Lint, node: Node) {
    let line = children(node)
        .into_iter()
        .find(|part| part.kind() == "new")
        .map_or(Lint::line(node), Lint::line);
    let written = node.field("type");
    if let Some(found) = lint.resolver.resolve_constructor(node) {
        let diamond = written.is_some_and(|kind| {
            kind.kind() == "generic_type"
                && lint
                    .file
                    .text_of(kind)
                    .split_whitespace()
                    .collect::<String>()
                    .ends_with("<>")
        });
        let extra: Vec<String> = if diamond {
            lint.index
                .get(&found.declaring)
                .map(|info| info.type_parameters.iter().map(|(name, _)| name.clone()).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // An anonymous class's constructor calls the same constructor again, and javac checks both calls.
        let times = if children(node).iter().any(|part| part.kind() == "class_body") {
            2
        } else {
            1
        };
        (0..times).for_each(|_| method_use(lint, line, node, &found.declaring, &found.method, &extra));
        return;
    }
    let class = written
        .and_then(|kind| lint.resolver.generic_type_node(kind))
        .map(|kind| kind.name());
    unsure(lint, node, constructors(lint, class));
}

fn delegation(lint: &Lint, node: Node) {
    let line = node.field("constructor").map_or(Lint::line(node), Lint::line);
    if let Some(found) = lint.resolver.resolve_delegation(node) {
        method_use(lint, line, node, &found.declaring, &found.method, &[]);
        return;
    }
    let own = crate::java::types::scope::enclosing_types(lint.scope, node)
        .into_iter()
        .next();
    let class = if node.field("constructor").is_some_and(|part| part.kind() == "super") {
        own.and_then(|own| lint.index.get(&own)?.superclass.clone())
    } else {
        own
    };
    unsure(lint, node, constructors(lint, class));
}

/// The annotation's type, and the elements it names: `old()` in `@Tag(old = "a")`; javac does not check the `value()`
/// that `@Tag("a")` sets without naming it.
fn annotation(lint: &Lint, node: Node) {
    let Some(name) = node.field("name") else { return };
    let written: String = lint.file.text_of(name).split_whitespace().collect();
    let Some(class) = lint.resolver.class_name(name, &written) else {
        lint.hand_back(BOTH, node, "annotation type not resolved");
        return;
    };
    let last = if name.kind() == "scoped_identifier" {
        name.field("name").unwrap_or(name)
    } else {
        name
    };
    class_use(
        lint,
        if name.kind() == "scoped_identifier" {
            super::dot_line(last)
        } else {
            Lint::line(name)
        },
        node,
        &class,
    );
    let Some(arguments) = node.field("arguments") else {
        return;
    };
    for argument in arguments
        .named_children(&mut arguments.walk())
        .filter(|part| !part.kind().ends_with("comment"))
    {
        let Some(key) = argument
            .field("key")
            .filter(|_| argument.kind() == "element_value_pair")
        else {
            continue;
        };
        let (element, at) = (lint.file.text_of(key).to_string(), key);
        let info = lint.index.get(&class);
        let found = info.and_then(|info| {
            info.methods
                .iter()
                .find(|method| method.name == element && method.parameters.is_empty())
        });
        // javac sees `@Deprecated` on an element of an annotation type of the sources only once it has entered that
        // type's own annotations, which depends on the order of the files and declarations it compiles.
        let entered_late = |method: &Method| {
            info.is_some_and(|info| info.flags & crate::java::types::model::flag::SOURCE != 0)
                && method.flags & crate::java::types::model::flag::DEPRECATED != 0
        };
        match found {
            Some(method) if entered_late(method) => lint.hand_back(
                BOTH,
                argument,
                "deprecated element of an annotation type of the sources",
            ),
            Some(method) => method_use(lint, Lint::line(at), argument, &class, method, &[]),
            None => lint.hand_back(BOTH, argument, "annotation element not found"),
        }
    }
}

/// The record class a record pattern names; the parser reads `Outer.Point(..)` as one name, so a qualified one is
/// left to javac.
fn record_pattern(lint: &Lint, node: Node) {
    let Some(name) = node.named_child(0).filter(|name| name.kind() == "identifier") else {
        return;
    };
    let text = lint.file.text_of(name);
    match lint.resolver.class_name(name, text) {
        Some(class) if !text.contains(['.', '_']) => class_use(lint, Lint::line(name), node, &class),
        _ => lint.hand_back(BOTH, node, "record pattern type not resolved"),
    }
}
