//! Methods with a misspelled name, measured on test code. An abstract or interface method is not looked at.
//! - NM_LCASE_HASHCODE: `int hashcode()`. NM_LCASE_TOSTRING: `String tostring()`. NM_BAD_EQUAL:
//!   `boolean equal(Object)`. Static methods and the accessors of a record count, private methods do not. Priority 1,
//!   or 2 when `@Deprecated`.
//! - NM_METHOD_CONSTRUCTOR_CONFUSION: a `void` method without parameters named like its class, when the class file has
//!   no constructor without parameters: priority 1, or 2 with an empty body, one less when the class is `@Deprecated`.
//!   Not for a `@Deprecated` method, for one that does nothing but throw (its code takes at most 9 bytes) or in a
//!   local class, whose binary name starts with a number. With such a constructor it is priority 3, which `-medium`
//!   hides. The constructor of an inner class takes the outer object, and SpotBugs only looks past it when the class
//!   keeps the outer object in a field.
use super::super::classes::lines;
use super::super::idioms::outer_this::{keeps_outer, outer_of};
use super::super::statements::member_label;
use super::super::{Context, names, place};
use crate::engine::source::{named_children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::unwrap;
use crate::java::types::model::{Method, Type};
use tree_sitter::Node;

pub const HASH_CODE: &str = "NM_LCASE_HASHCODE";
pub const TO_STRING: &str = "NM_LCASE_TOSTRING";
pub const EQUALS: &str = "NM_BAD_EQUAL";
pub const CONSTRUCTOR: &str = "NM_METHOD_CONSTRUCTOR_CONFUSION";

/// The pattern a method falls under, how it is written, and what it should be.
fn misspelled(method: &Method) -> Option<(&'static str, &'static str, &'static str)> {
    let parameters: Vec<String> = method.parameters.iter().map(Type::name).collect();
    let parameters: Vec<&str> = parameters.iter().map(String::as_str).collect();
    match (
        method.name.as_str(),
        method.returns.name().as_str(),
        parameters.as_slice(),
    ) {
        ("hashcode", "int", []) => Some((HASH_CODE, "hashcode()", "hashCode()")),
        ("tostring", "java.lang.String", []) => Some((TO_STRING, "tostring()", "toString()")),
        ("equal", "boolean", ["java.lang.Object"]) => Some((EQUALS, "equal(Object)", "equals(Object)")),
        _ => None,
    }
}

/// The statements of a method that take code.
fn statements(member: Node) -> Vec<Node> {
    let mut body = member.child_by_field_name("body").map_or_default(named_children);
    body.retain(|part| {
        let sets = |node: &Node| node.kind() == "variable_declarator" && node.child_by_field_name("value").is_some();
        match part.kind() {
            "return_statement" | "line_comment" | "block_comment" => false,
            "local_variable_declaration" => named_children(*part).iter().any(sets),
            _ => true,
        }
    });
    body
}

/// Whether a method only throws, in at most 9 bytes: a new exception without arguments, or a plain value.
fn only_throws(statements: &[Node]) -> bool {
    let [only] = statements else { return false };
    let thrown = named_children(*only).into_iter().next().map(unwrap);
    let small = |value: Node| {
        let arguments = value.child_by_field_name("arguments").map_or_default(named_children);
        match value.kind() {
            "object_creation_expression" => arguments.is_empty(),
            "method_invocation" => {
                let own = value
                    .child_by_field_name("object")
                    .is_none_or(|object| object.kind() == "this");
                own && arguments
                    .iter()
                    .all(|argument| argument.kind() == "decimal_integer_literal")
            }
            kind => matches!(kind, "null_literal" | "identifier" | "field_access"),
        }
    };
    only.kind() == "throw_statement" && thrown.is_some_and(small)
}

/// Whether SpotBugs sees a constructor without parameters.
fn plain_constructor(context: &Context, own: &str, class: Node, members: &[Node]) -> bool {
    let declared: Vec<Node> = members
        .iter()
        .copied()
        .filter(|member| member.kind() == "constructor_declaration")
        .collect();
    let bare = |constructor: &Node| {
        let parameters = constructor.child_by_field_name("parameters");
        context.resolver.parameters(parameters).0.is_empty()
    };
    let written = declared.is_empty() || declared.iter().any(bare);
    written
        && class.kind() == "class_declaration"
        && (outer_of(context, class).is_none() || keeps_outer(context, own, class))
}

fn method_of<'i>(context: &Context<'i>, own: &str, member: Node) -> Option<&'i Method> {
    let info = context.resolver.index.get(own)?;
    let name = context.text(member.child_by_field_name("name")?);
    let parameters = context.resolver.parameters(member.child_by_field_name("parameters")).0;
    let mut methods = info.methods.iter();
    methods.find(|method| method.name == name && method.parameters == parameters)
}

pub fn check(context: &Context, own: &str, class: Node, members: &[Node]) {
    if matches!(class.kind(), "interface_declaration" | "annotation_type_declaration") {
        return;
    }
    let binary = names::binary(context, own);
    let info = context.resolver.index.get(own);
    let local = parent(class).is_some_and(|holder| holder.kind() == "block");
    let simple = class.child_by_field_name("name").map(|name| context.text(name));
    for member in members
        .iter()
        .copied()
        .filter(|member| member.kind() == "method_declaration")
    {
        if has_modifier(member, "abstract") {
            continue;
        }
        let name = member.child_by_field_name("name").map(|name| context.text(name));
        let suspect = matches!(name, Some("hashcode" | "tostring" | "equal")) || (name.is_some() && name == simple);
        let Some(method) = method_of(context, own, member).filter(|_| suspect) else {
            continue;
        };
        let old = |annotations: &[String]| annotations.iter().any(|name| name == "java.lang.Deprecated");
        let deprecated = old(&method.detail.annotations);
        let Some(label) = member_label(context, own, class, member) else {
            continue;
        };
        let line = lines::method_start(context, member).unwrap_or(0);
        if let Some((rule, written, meant)) = misspelled(method).filter(|_| !method.is_private) {
            let message = format!("Class {binary} defines {written}; should it be {meant}?");
            let arguments = vec![binary.clone()];
            context.report_listed(
                rule,
                member,
                line,
                message,
                place::function(&label),
                1 + u8::from(deprecated),
                arguments,
            );
        }
        let constructing = name == simple && method.parameters.is_empty() && method.returns.name() == "void";
        let code = statements(member);
        let looked_at = constructing && !local && !deprecated && !only_throws(&code);
        if looked_at && !plain_constructor(context, own, class, members) {
            let priority =
                1 + u8::from(info.is_some_and(|info| old(&info.class_annotations))) + u8::from(code.is_empty());
            if priority < 3 {
                let message = format!("{label} was probably intended to be a constructor");
                let place = place::function(&label);
                context.report_listed(CONSTRUCTOR, member, line, message, place, priority, vec![label]);
            }
        }
    }
    record_accessors(context, own, class, &binary);
}

/// The accessors javac writes for components named like a misspelled method.
fn record_accessors(context: &Context, own: &str, class: Node, binary: &str) {
    let Some(components) = class
        .child_by_field_name("parameters")
        .filter(|_| class.kind() == "record_declaration")
    else {
        return;
    };
    let Some(info) = context.resolver.index.get(own) else {
        return;
    };
    for component in named_children(components) {
        let name = component.child_by_field_name("name").map(|name| context.text(name));
        let accessor = info
            .methods
            .iter()
            .find(|method| Some(method.name.as_str()) == name && method.parameters.is_empty());
        if let Some((rule, written, meant)) = accessor.and_then(misspelled) {
            let message = format!("Class {binary} defines {written}; should it be {meant}?");
            let place = place::function(&format!("{binary}.{written}"));
            let line = context.line(class);
            context.report_listed(rule, component, line, message, place, 1, vec![binary.to_string()]);
        }
    }
}
