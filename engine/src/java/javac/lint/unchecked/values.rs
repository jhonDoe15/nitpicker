//! The values of a file the gate looks at: each must have a type the engine knows, and a value whose type holds a raw
//! type must be used where javac does no unchecked conversion or call (`uses`). Calls and creations must resolve.
use super::{Unchecked, reifiable};
use super::uses::{Use, passed, use_of};
use super::varargs::{in_scope, variables};
use crate::engine::source::parent;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::model::{Method, Type};
use tree_sitter::Node;

/// Kinds whose `identifier` children name something instead of standing for a value.
const NAMING: &[&str] = &[
    "method_invocation",
    "field_access",
    "method_reference",
    "scoped_identifier",
    "lambda_expression",
    "inferred_parameters",
    "labeled_statement",
    "break_statement",
    "continue_statement",
    "type_pattern",
    "record_pattern_component",
    "switch_label",
    "import_declaration",
    "module_import_declaration",
    "package_declaration",
    "module_declaration",
    "requires_module_directive",
    "exports_module_directive",
    "opens_module_directive",
    "uses_module_directive",
    "provides_module_directive",
    "receiver_parameter",
];

pub fn value(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let resolver = unchecked.resolver;
    match node.kind() {
        "method_invocation" => call_value(unchecked, node),
        "object_creation_expression" => created(unchecked, node),
        "explicit_constructor_invocation" => {
            let call = resolver.resolve_delegation(node);
            call.is_none_or(|call| call.raw)
                .then_some("a constructor call the engine does not resolve cleanly")
        }
        "enum_constant" if node.child_by_field_name("arguments").is_some() => resolver
            .resolve_enum_constant(node)
            .is_none()
            .then_some("an enum constant whose constructor the engine does not resolve"),
        "field_access" if !is_receiver(node) => field_value(unchecked, node),
        "identifier" if is_value(node) => result(unchecked, node),
        "class_literal" | "array_creation_expression" | "array_access" | "cast_expression" => result(unchecked, node),
        "method_reference" => reference(unchecked, node),
        _ => None,
    }
}

fn call_value(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let Some(call) = unchecked.resolver.resolve_call(node) else {
        return Some("a call the engine does not resolve");
    };
    let through = match node.child_by_field_name("object") {
        Some(object) => receiver(unchecked, object)?,
        None => false,
    };
    if let Some(why) = call.raw.then(|| passed::raw_call(unchecked, node, &call)).flatten() {
        return Some(why);
    }
    let returned =
        through || call.raw || unchecked.holds_raw(&call.method.generic_returns) || call.method.is_get_class();
    returned.then(|| result(unchecked, node)).flatten()
}

fn created(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let object = node.child_by_field_name("object");
    if let Some(object) = object {
        receiver(unchecked, object)?;
    }
    let Some(call) = unchecked.resolver.resolve_constructor(node) else {
        return Some("a constructor the engine does not resolve");
    };
    if !call.raw && !created_raw(unchecked, node) {
        return None;
    }
    if object.is_some() {
        return Some("an inner class of a raw type created through an instance");
    }
    passed::raw_call(unchecked, node, &call).or_else(|| result(unchecked, node))
}

fn field_value(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let object = node
        .child_by_field_name("object")
        .filter(|object| !matches!(object.kind(), "this" | "super"));
    if let Some(object) = object
        && receiver(unchecked, object)?
        && assigned_through_raw(unchecked, node)
    {
        return Some("an assignment to a field through a raw type");
    }
    let field = node.child_by_field_name("field");
    if field.is_some_and(|field| matches!(field.kind(), "this" | "class")) {
        return None;
    }
    result(unchecked, node)
}

/// The type of a value, which must be known; one that holds a raw type must be used where that is fine.
fn result(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let kind = match unchecked.resolver.type_of(node) {
        Some(kind) => kind,
        None if matches!(unchecked.resolver.receiver(node), Some(Receiver::Static(_))) => return None,
        None => return Some("a value whose type the engine does not know"),
    };
    if !unchecked.known(&kind) {
        return Some("a value whose type the engine does not know in full");
    }
    if unchecked.top_inherits_raw(&kind) {
        return Some("a value of a class that inherits from a raw type");
    }
    if !unchecked.holds_raw(&kind) {
        return None;
    }
    match use_of(unchecked, node, &kind) {
        Use::Fine => None,
        Use::Converted(at) => {
            for at in at {
                unchecked.lint.report(
                    super::casts::line_at(at),
                    super::UNCHECKED,
                    "unchecked conversion".to_string(),
                );
            }
            None
        }
        Use::Unsure(why) => Some(why),
    }
}

/// The object a member is used on. A class is fine; a value must be known, and is `true` when its type holds a raw type.
/// Nothing comes back, through `?`, when the member use makes the file go to javac: through a value the engine does not
/// know.
fn receiver(unchecked: &Unchecked, object: Node) -> Option<bool> {
    let object = unwrap(object);
    if matches!(object.kind(), "this" | "super") {
        return Some(false);
    }
    match unchecked.resolver.receiver(object) {
        Some(Receiver::Static(_)) => Some(false),
        Some(Receiver::Value(kind)) if unchecked.known(&kind) && !unchecked.top_inherits_raw(&kind) => {
            Some(unchecked.holds_raw(&kind))
        }
        _ => None,
    }
}

/// `new ArrayList(..)`: a generic class created without type arguments or a diamond.
pub fn created_raw(unchecked: &Unchecked, creation: Node) -> bool {
    let lint = unchecked.lint;
    creation.child_by_field_name("type").is_some_and(|written| {
        matches!(written.kind(), "type_identifier" | "scoped_type_identifier")
            && super::super::raw::raw_name(lint.index, unchecked.resolver, lint.file, written).is_some()
    })
}

fn assigned_through_raw(unchecked: &Unchecked, access: Node) -> bool {
    let target = parent(access).filter(|holder| {
        holder.kind() == "assignment_expression" && holder.child_by_field_name("left") == Some(access)
    });
    let Some(object) = access.child_by_field_name("object") else {
        return false;
    };
    let Some(Type::Class(owner, _)) = unchecked.resolver.type_of(object) else {
        return true;
    };
    let Some(name) = access
        .child_by_field_name("field")
        .map(|field| unchecked.lint.file.text_of(field))
    else {
        return true;
    };
    target.is_some()
        && unchecked
            .lint
            .index
            .field(&owner, name)
            .is_none_or(|(_, field)| field.generic != field.kind)
}

/// A method reference brings in a raw type only through its qualifier or a method of that name whose signature holds
/// one; its target type and its lambda-like parameters are checked where their values are used.
fn reference(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let lint = unchecked.lint;
    let qualifier = node.named_child(0)?;
    let inferred = inferred_qualifier(unchecked, node, qualifier);
    let settled = inferred.is_some();
    let owner = if inferred.is_some() {
        inferred
    } else if matches!(
        qualifier.kind(),
        "type_identifier" | "scoped_type_identifier" | "generic_type" | "array_type"
    ) {
        if super::super::raw::raw_name(lint.index, unchecked.resolver, lint.file, qualifier).is_some() {
            return Some("a method reference through a raw type");
        }
        unchecked.resolver.generic_type_node(qualifier)
    } else {
        match unchecked.resolver.receiver(unwrap(qualifier)) {
            Some(Receiver::Value(kind)) => Some(kind),
            Some(Receiver::Static(class)) => Some(Type::class(&class)),
            None => None,
        }
    };
    let trusted = |owner: &Type| settled || unchecked.clean(owner);
    let Some(owner) = owner.filter(trusted) else {
        return Some("a method reference on a type the engine does not know, or that holds a raw type");
    };
    let name = super::super::raw::references::referenced_name(node).map_or("new", |name| lint.file.text_of(name));
    let name = if name == "new" { "<init>" } else { name };
    match &owner {
        Type::Array(_) => None,
        Type::Class(class, _) => lint
            .index
            .methods(class, name)
            .iter()
            .any(|(_, method)| raw_signature(unchecked, method) || settled && generic_varargs(method))
            .then_some("a method reference to a method whose signature holds a raw type"),
        _ => Some("a method reference on a type the engine does not place"),
    }
}

/// The class of a qualifier written without type arguments whose arguments javac infers with no raw type involved:
/// every parameter of the function type is known and holds none.
fn inferred_qualifier(unchecked: &Unchecked, reference: Node, qualifier: Node) -> Option<Type> {
    let lint = unchecked.lint;
    if !matches!(qualifier.kind(), "identifier" | "type_identifier" | "scoped_identifier" | "field_access") {
        return None;
    }
    super::super::raw::raw_name(lint.index, unchecked.resolver, lint.file, qualifier)?;
    let text: String = lint.file.text_of(qualifier).split_whitespace().collect();
    let first = text.split('.').next().unwrap_or_default();
    if unchecked.resolver.binding(qualifier, first).is_some() {
        return None;
    }
    let class = unchecked.resolver.class_name(qualifier, &text)?;
    let resolver = unchecked.resolver;
    let (parameters, _) = resolver.function_type(&resolver.lambda_target(reference)?)?;
    let scope = in_scope(unchecked, reference);
    let clean = parameters.iter().all(|kind| {
        unchecked.clean(kind)
            && variables(kind).iter().all(|name| scope.contains(name))
    });
    let plain = !unchecked.inherits_raw(&class) && !super::super::raw::references::raw_around(resolver, reference);
    (clean && plain).then(|| Type::class(&class))
}

/// A varargs method whose element type is not reifiable, which javac warns about where it is called.
fn generic_varargs(method: &Method) -> bool {
    let element = method.generic_parameters.last().filter(|_| method.varargs);
    matches!(element, Some(Type::Array(element)) if !reifiable(element) || element.mentions_variable())
}

fn raw_signature(unchecked: &Unchecked, method: &Method) -> bool {
    method
        .generic_parameters
        .iter()
        .chain(std::iter::once(&method.generic_returns))
        .any(|kind| unchecked.holds_raw(kind))
}

/// The object of a member access, which the access itself looks at.
pub fn is_receiver(node: Node) -> bool {
    parent(node).is_some_and(|holder| {
        matches!(holder.kind(), "method_invocation" | "field_access" | "method_reference")
            && holder.child_by_field_name("object").or_else(|| holder.named_child(0)) == Some(node)
    })
}

/// An identifier that stands for a value: not a declared name, a label, a member name or a qualifier.
fn is_value(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    if holder.kind() == "lambda_expression" && holder.child_by_field_name("body") == Some(node) {
        return true;
    }
    if NAMING.contains(&holder.kind()) {
        return false;
    }
    ["name", "key", "label"]
        .iter()
        .all(|field| holder.child_by_field_name(field) != Some(node))
}
