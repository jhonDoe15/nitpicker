//! Varargs whose element type is not reifiable. A declaration without `@SafeVarargs` gets `Possible heap pollution
//! from parameterized vararg type X`, at the line of its first parameter (javac's `params.head`), or of the record for
//! a record's components. A call in variable-arity form of such a method gets `unchecked generic array creation for
//! varargs parameter of type X[]` with the element type the call gives it, when the engine can tell that type.
use super::{Unchecked, reifiable, safe_varargs};
use crate::engine::source::{children, named_children, parent};
use crate::java::errorprone::nodes::class_position;
use crate::java::types::expr::Call;
use crate::java::types::model::{Method, Type};
use std::collections::HashSet;
use tree_sitter::Node;

const SAFE_VARARGS: &str = "java.lang.SafeVarargs";

pub fn declarations(unchecked: &Unchecked) {
    let mut found = Vec::new();
    crate::engine::source::walk(unchecked.lint.file.tree.root_node(), |node| {
        if matches!(node.kind(), "method_declaration" | "constructor_declaration" | "record_declaration") {
            found.push(node);
        }
    });
    for declaration in found {
        let Some(parameters) = declaration.child_by_field_name("parameters") else { continue };
        let listed: Vec<Node> = named_children(parameters).into_iter().filter(|part| !part.kind().ends_with("comment")).collect();
        let Some(spread) = listed.last().filter(|last| last.kind() == "spread_parameter") else { continue };
        let Some(element) = spread_type(*spread).and_then(|kind| unchecked.resolver.generic_type_node(kind)) else {
            unchecked.hand_back(*spread, "a varargs element type the engine cannot read");
            continue;
        };
        if !unchecked.known(&element) {
            unchecked.hand_back(*spread, "a varargs element type the engine does not know");
            continue;
        }
        if reifiable(&element) || safe_varargs(unchecked.lint, declaration) {
            continue;
        }
        let line = if declaration.kind() == "record_declaration" {
            if declares_canonical(declaration) {
                unchecked.hand_back(declaration, "a record with varargs and its own canonical constructor");
                continue;
            }
            declaration.descendant_for_byte_range(class_position(declaration), class_position(declaration)).map_or(0, |at| at.start_position().row) + 1
        } else {
            listed.first().and_then(|first| parameter_name(*first)).map_or_else(|| spread.start_position().row, |name| name.start_position().row) + 1
        };
        let shown = super::super::shown::type_shown(unchecked.lint.index, &element);
        unchecked.lint.report(line, super::UNCHECKED, format!("Possible heap pollution from parameterized vararg type {shown}"));
    }
}

/// The written element type of `T... name`.
fn spread_type(spread: Node) -> Option<Node> {
    named_children(spread).into_iter().find(|part| !matches!(part.kind(), "modifiers" | "variable_declarator" | "marker_annotation" | "annotation") && !part.kind().ends_with("comment"))
}

fn parameter_name(parameter: Node) -> Option<Node> {
    match parameter.kind() {
        "spread_parameter" => named_children(parameter).into_iter().find(|part| part.kind() == "variable_declarator").and_then(|declarator| declarator.child_by_field_name("name")),
        "formal_parameter" => parameter.child_by_field_name("name"),
        _ => None,
    }
}

fn declares_canonical(record: Node) -> bool {
    let Some(body) = record.child_by_field_name("body") else { return false };
    children(body).iter().any(|member| matches!(member.kind(), "compact_constructor_declaration" | "constructor_declaration"))
}

pub fn calls(unchecked: &Unchecked) {
    let mut found = Vec::new();
    crate::engine::source::walk(unchecked.lint.file.tree.root_node(), |node| {
        if matches!(node.kind(), "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" | "enum_constant" | "method_reference") {
            found.push(node);
        }
    });
    for call in found {
        let resolver = unchecked.resolver;
        let resolved = match call.kind() {
            "method_invocation" => resolver.resolve_call(call),
            "object_creation_expression" => resolver.resolve_constructor(call),
            "explicit_constructor_invocation" => resolver.resolve_delegation(call),
            "enum_constant" if call.child_by_field_name("arguments").is_some() => resolver.resolve_enum_constant(call),
            "method_reference" => referenced(unchecked, call),
            _ => None,
        };
        let Some(resolved) = resolved else { continue };
        let method = &resolved.method;
        let Some(Type::Array(element)) = method.generic_parameters.last().filter(|_| method.varargs) else { continue };
        if method.detail.annotations.iter().any(|name| name == SAFE_VARARGS) || (reifiable(element) && !element.mentions_variable()) {
            continue;
        }
        if !matches!(call.kind(), "method_invocation" | "object_creation_expression") || resolved.raw {
            unchecked.hand_back(call, "a call of a varargs method whose element type the engine does not work out here");
            continue;
        }
        let Some(element) = written_element(unchecked, &resolved, element) else {
            unchecked.hand_back(call, "a varargs element type with type arguments, whose wildcard bounds the engine can lose");
            continue;
        };
        match given(unchecked, call, &resolved, &element) {
            Some(Some(kind)) if !reifiable(&kind) => {
                let shown = super::super::shown::type_shown(unchecked.lint.index, &kind);
                let line = super::casts::line_at(call);
                unchecked.lint.report(line, super::UNCHECKED, format!("unchecked generic array creation for varargs parameter of type {shown}[]"));
            }
            Some(_) => {}
            None => unchecked.hand_back(call, "a varargs element type the engine cannot work out for this call"),
        }
    }
}

/// The element type as the declaration writes it. One without type arguments is the engine's own; one with them is
/// read from its declaration in this file, since a bounded wildcard in it (`List<? extends Number>...`) can be lost.
fn written_element(unchecked: &Unchecked, resolved: &Call, element: &Type) -> Option<Type> {
    if !has_arguments(element) {
        return Some(element.clone());
    }
    let method = &resolved.method;
    let class = resolved.declaring.rsplit(['.', '$']).next().unwrap_or_default();
    let (kind, name) = if method.name == "<init>" { ("constructor_declaration", class) } else { ("method_declaration", method.name.as_str()) };
    let file = unchecked.lint.file;
    let mut found = Vec::new();
    crate::engine::source::walk(file.tree.root_node(), |node| {
        let named = node.kind() == kind && node.child_by_field_name("name").is_some_and(|written| file.text_of(written) == name);
        let owner = crate::engine::source::ancestor(node, crate::java::types::scope::TYPE_DECLARATIONS).and_then(|owner| owner.child_by_field_name("name"));
        if named && owner.is_some_and(|owner| file.text_of(owner) == class) {
            found.push(node);
        }
    });
    let spreads: Vec<Node> = found
        .into_iter()
        .filter_map(|declaration| {
            let listed: Vec<Node> = named_children(declaration.child_by_field_name("parameters")?).into_iter().filter(|part| !part.kind().ends_with("comment")).collect();
            (listed.len() == method.parameters.len()).then(|| listed.last().copied()).flatten().filter(|last| last.kind() == "spread_parameter")
        })
        .collect();
    let [spread] = spreads.as_slice() else { return None };
    spread_type(*spread).and_then(|written| unchecked.resolver.generic_type_node(written))
}

fn has_arguments(kind: &Type) -> bool {
    match kind {
        Type::Class(_, arguments) => !arguments.is_empty(),
        Type::Array(element) | Type::Bounded(_, element) => has_arguments(element),
        _ => false,
    }
}

/// The method a method reference names, as a call on its owner.
fn referenced(unchecked: &Unchecked, reference: Node) -> Option<Call> {
    let resolver = unchecked.resolver;
    let (parameters, _) = resolver.function_type(&resolver.lambda_target(reference)?)?;
    let (receiver, info, method, _) = resolver.reference_method(reference, &parameters)?;
    Some(Call { raw: false, receiver, declaring: info.name.clone(), method: method.clone() })
}

fn arguments<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    call.child_by_field_name("arguments").map(|list| named_children(list).into_iter().filter(|part| !part.kind().ends_with("comment")).collect()).unwrap_or_default()
}

/// The element type the call gives the varargs array; nothing inside when the call passes an array of its own; nothing
/// at all when the engine cannot tell.
fn given(unchecked: &Unchecked, call: Node, resolved: &Call, element: &Type) -> Option<Option<Type>> {
    let resolver = unchecked.resolver;
    let method = &resolved.method;
    let passed = arguments(call);
    let fixed = method.generic_parameters.len() - 1;
    if passed.len() == method.generic_parameters.len() {
        match resolver.type_of(*passed.last()?)? {
            Type::Array(_) | Type::Null => return Some(None),
            _ => {}
        }
    }
    if mentions_any(element, &method.type_parameters) {
        return inferred(unchecked, call, method, element, &passed[fixed.min(passed.len())..]).map(Some);
    }
    if element.mentions_variable() && !own_receiver(call) {
        return None;
    }
    let map = unchecked.lint.index.member_map(&resolved.receiver, &resolved.declaring);
    let kind = element.substitute(&map);
    let scope = in_scope(unchecked, call);
    (unchecked.known(&kind) && variables(&kind).iter().all(|name| scope.contains(name))).then_some(Some(kind))
}

/// A call on the class's own instance: `m(..)` or `this.m(..)`, whose class type variables stay themselves. Through
/// any other receiver the engine can lose a bounded wildcard of the receiver's type, which javac would capture.
fn own_receiver(call: Node) -> bool {
    call.kind() == "method_invocation" && call.child_by_field_name("object").is_none_or(|object| object.kind() == "this")
}

/// A bare type variable of the method, inferred from varargs arguments that all have one class type without type
/// arguments (a type with them could have lost a bounded wildcard), in a call
/// whose result the context cannot pull another way.
fn inferred(unchecked: &Unchecked, call: Node, method: &Method, element: &Type, passed: &[Node]) -> Option<Type> {
    let Type::Variable(name) = element else { return None };
    if call.child_by_field_name("type_arguments").is_some() || passed.is_empty() {
        return None;
    }
    let pulled = mentions_any(&method.generic_returns, std::slice::from_ref(name)) && parent(call).is_none_or(|holder| holder.kind() != "expression_statement");
    let others = method.generic_parameters[..method.generic_parameters.len() - 1].iter().any(|kind| mentions_any(kind, std::slice::from_ref(name)));
    if pulled || others {
        return None;
    }
    let mut kinds = passed.iter().map(|argument| unchecked.resolver.type_of(*argument).map(Type::boxed));
    let first = kinds.next()??;
    let same = kinds.all(|kind| kind.as_ref() == Some(&first));
    (same && matches!(&first, Type::Class(_, arguments) if arguments.is_empty()) && unchecked.known(&first)).then_some(first)
}

fn mentions_any(kind: &Type, names: &[String]) -> bool {
    variables(kind).iter().any(|name| names.contains(name))
}

fn variables(kind: &Type) -> Vec<String> {
    match kind {
        Type::Variable(name) => vec![name.clone()],
        Type::Class(_, arguments) => arguments.iter().flat_map(variables).collect(),
        Type::Array(element) | Type::Bounded(_, element) => variables(element),
        _ => Vec::new(),
    }
}

/// The type variables declared around a node, by the methods and classes it sits in.
pub(super) fn in_scope(unchecked: &Unchecked, node: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut current = parent(node);
    while let Some(at) = current {
        if let Some(parameters) = at.child_by_field_name("type_parameters") {
            for parameter in named_children(parameters).into_iter().filter(|part| part.kind() == "type_parameter") {
                if let Some(name) = named_children(parameter).into_iter().find(|part| part.kind() == "type_identifier") {
                    names.insert(unchecked.lint.file.text_of(name).to_string());
                }
            }
        }
        current = parent(at);
    }
    names
}

/// Constructor calls javac makes without a node for them: `super()` of a class whose constructors write no call, the
/// constructor of an enum constant without arguments, and the constructor of an anonymous class (which javac also
/// declares, with a varargs warning of its own). Where the constructor called can be a varargs one whose element is
/// not reifiable, the file goes to javac.
pub fn implicit(unchecked: &Unchecked) {
    let mut found = Vec::new();
    crate::engine::source::walk(unchecked.lint.file.tree.root_node(), |node| {
        if matches!(node.kind(), "class_declaration" | "enum_declaration" | "object_creation_expression") {
            found.push(node);
        }
    });
    for node in found {
        let why = match node.kind() {
            "class_declaration" => implicit_super(unchecked, node),
            "enum_declaration" => bare_constants(node),
            _ if children(node).iter().any(|part| part.kind() == "class_body") => {
                node.child_by_field_name("type").and_then(|written| varargs_constructors(unchecked, written)).map(|_| "an anonymous class of a class with a varargs constructor")
            }
            _ => None,
        };
        if let Some(why) = why {
            unchecked.hand_back(node, why);
        }
    }
}

/// Some reason when the class named by `written` has, or may have, a varargs constructor whose element is not
/// reifiable.
fn varargs_constructors(unchecked: &Unchecked, written: Node) -> Option<&'static str> {
    let Some(Type::Class(name, _)) = unchecked.resolver.generic_type_node(written) else { return Some("a class the engine does not know") };
    let Some(info) = unchecked.lint.index.get(&name) else { return Some("a class the engine does not know") };
    let unsafe_varargs = |method: &Method| method.varargs && matches!(method.generic_parameters.last(), Some(Type::Array(element)) if !reifiable(element) || element.mentions_variable());
    info.methods.iter().any(|method| method.name == "<init>" && unsafe_varargs(method)).then_some("a varargs constructor")
}

fn implicit_super(unchecked: &Unchecked, class: Node) -> Option<&'static str> {
    let written = named_children(class.child_by_field_name("superclass")?).into_iter().find(|part| !part.kind().ends_with("comment"))?;
    varargs_constructors(unchecked, written)?;
    let body = class.child_by_field_name("body")?;
    let constructors: Vec<Node> = children(body).into_iter().filter(|member| member.kind() == "constructor_declaration").collect();
    let writes_call = |constructor: &Node| {
        constructor.child_by_field_name("body").and_then(|block| named_children(block).into_iter().find(|part| !part.kind().ends_with("comment"))).is_some_and(|first| first.kind() == "explicit_constructor_invocation")
    };
    (constructors.is_empty() || !constructors.iter().all(writes_call)).then_some("an implicit super() of a class with a varargs constructor")
}

fn bare_constants(enumeration: Node) -> Option<&'static str> {
    let body = enumeration.child_by_field_name("body")?;
    let members = children(body).into_iter().find(|part| part.kind() == "enum_body_declarations")?;
    let varargs = children(members).into_iter().any(|member| {
        member.kind() == "constructor_declaration"
            && member.child_by_field_name("parameters").is_some_and(|listed| named_children(listed).into_iter().any(|part| part.kind() == "spread_parameter"))
    });
    let bare = children(body).into_iter().any(|constant| constant.kind() == "enum_constant" && (constant.child_by_field_name("arguments").is_none() || constant.child_by_field_name("body").is_some()));
    (varargs && bare).then_some("an enum constant that calls a varargs constructor without written arguments, or with a body")
}
