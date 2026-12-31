//! What javac's parser refuses although it has the shape of Java. Such a file is an error of the original, so it must
//! not be answered here.
use super::{Case, Method, Node, NodeKind, TypeKind, Variable, flattened};

fn is_statement_expression(node: &Node) -> bool {
    matches!(
        node.kind,
        NodeKind::Assign(..) | NodeKind::Postfix(..) | NodeKind::Unary("++" | "--", _) | NodeKind::Call { .. }
    ) || matches!(node.kind, NodeKind::New { .. })
}

fn is_target(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Parenthesized(inner) => is_target(inner),
        kind => matches!(
            kind,
            NodeKind::Identifier(_) | NodeKind::Select(..) | NodeKind::Index(..)
        ),
    }
}

/// Whether no type may have a name.
fn is_restricted(name: &str) -> bool {
    matches!(name, "var" | "yield" | "record" | "sealed" | "permits")
}

/// Whether a type is a name, with or without arguments and annotations.
fn is_class_type(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Identifier(_) | NodeKind::Select(..) | NodeKind::Generic(..) => true,
        NodeKind::Annotated(_, of) => is_class_type(of),
        _ => false,
    }
}

fn is_void(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Primitive(name) => *name == "void",
        NodeKind::Array(of) | NodeKind::Annotated(_, of) => is_void(of),
        _ => false,
    }
}

fn is_unnamed(node: &Node) -> bool {
    matches!(
        &node.kind,
        NodeKind::Variable(Variable {
            name: "",
            receiver: None,
            ..
        })
    )
}

/// Whether a variable is declared with `var`.
fn is_inferred(node: &Node) -> bool {
    matches!(&node.kind, NodeKind::Variable(Variable { of_type: None, .. }))
}

/// Whether a field has a type and a name.
fn is_field_or_other(node: &Node) -> bool {
    !is_unnamed(node) && !is_inferred(node)
}

fn is_receiver(node: &Node) -> bool {
    matches!(&node.kind, NodeKind::Variable(Variable { receiver: Some(_), .. }))
}

fn is_var(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Identifier("var"))
}

fn is_plain_name(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Identifier(name) => !matches!(*name, "this" | "super"),
        NodeKind::Select(on, name) => !matches!(*name, "this" | "super" | "class") && is_plain_name(on),
        _ => false,
    }
}

/// Whether a node may stand before `.class`.
fn is_plain_type(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Primitive(_) => true,
        NodeKind::Array(of) => is_plain_type(of),
        _ => is_plain_name(node),
    }
}

fn is_resource(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Variable(variable) => variable.value.is_some(),
        kind => matches!(kind, NodeKind::Identifier(_) | NodeKind::Select(..)),
    }
}

/// Whether a type or a body may declare a method: its constructors have its name, and only a record leaves out their
/// parameters.
fn is_method_of(owner: &Node, method: &Method) -> bool {
    let (kind, name) = match &owner.kind {
        NodeKind::Type(declared) => (Some(declared.kind), declared.name),
        _ => (None, ""),
    };
    let is_plain_return = method
        .returns
        .as_ref()
        .is_none_or(|returns| !is_void(returns) || matches!(returns.kind, NodeKind::Primitive(_)));
    let has_constructors = !matches!(kind, Some(TypeKind::Interface | TypeKind::Annotation));
    let is_known = method.returns.is_some() || has_constructors && method.name == name;
    is_plain_return
        && is_known
        && (!method.is_compact || kind == Some(TypeKind::Record))
        && method.parameters.iter().all(is_field_or_other)
        && !method.returns.as_deref().is_some_and(is_var)
        && method.throws.iter().all(is_class_type)
}

/// Whether only patterns come before the `when` of a case.
fn is_case(case: &Case) -> bool {
    let is_pattern = |label: &Node| matches!(label.kind, NodeKind::Binding(_) | NodeKind::RecordPattern(..));
    let is_guarded = !case.labels.is_empty() && case.labels.iter().all(is_pattern);
    case.guard.is_none() || is_guarded
}

/// Whether something is selected on a node, as only that is said of `super`.
fn is_owner(node: &Node, parent: &Node) -> bool {
    match &parent.kind {
        NodeKind::Select(on, _) | NodeKind::Reference { on, .. } | NodeKind::Call { on: Some(on), .. } => {
            std::ptr::eq(&**on, node)
        }
        _ => false,
    }
}

/// Whether a node may stand in its parent.
fn is_allowed(node: &Node, parent: &Node) -> bool {
    match &node.kind {
        NodeKind::Assign(_, target, _) => is_target(target),
        NodeKind::TypeParameter { name, .. } => !is_restricted(name),
        NodeKind::Expression(expression) => is_statement_expression(expression),
        NodeKind::For { update, .. } => update.iter().all(is_statement_expression),
        NodeKind::Try {
            resources,
            catches,
            finally,
            ..
        } => {
            let is_complete = !resources.is_empty() || !catches.is_empty() || finally.is_some();
            is_complete && resources.iter().all(is_resource)
        }
        NodeKind::Lambda { parameters, .. } => !parameters.iter().any(is_receiver),
        NodeKind::Generic(_, arguments) if arguments.is_empty() => {
            matches!(&parent.kind, NodeKind::New { of_type, .. } if std::ptr::eq(&**of_type, node))
        }
        NodeKind::Generic(_, arguments) => !arguments.iter().any(is_var),
        NodeKind::Select(on, "class") => is_plain_type(on),
        NodeKind::Select(on, "this") => is_plain_name(on),
        NodeKind::Select(on, "super") => is_plain_name(on) && is_owner(node, parent),
        NodeKind::Identifier("super") => is_owner(node, parent),
        NodeKind::Call { on: Some(on), name, .. } => {
            *name != "this" && !(*name == "super" && matches!(on.kind, NodeKind::Identifier("super")))
        }
        NodeKind::Cast(of_type, _) => !is_var(of_type),
        NodeKind::Select(_, "*") => matches!(parent.kind, NodeKind::Import(_)),
        NodeKind::Primitive("void") => {
            matches!(parent.kind, NodeKind::Method(_) | NodeKind::Select(_, "class"))
        }
        NodeKind::Switch(_, cases) => {
            let is_ruled = |case: &Case| case.is_rule == cases[0].is_rule;
            cases.iter().all(|case| is_ruled(case) && is_case(case))
        }
        NodeKind::Binding(Variable { of_type: None, .. }) => matches!(parent.kind, NodeKind::RecordPattern(..)),
        NodeKind::Method(method) => is_method_of(parent, method),
        NodeKind::Type(declared) => {
            !is_restricted(declared.name)
                && declared.components.iter().all(is_field_or_other)
                && declared.members.iter().all(is_field_or_other)
        }
        NodeKind::New { body: Some(body), .. } => body.iter().all(is_field_or_other),
        _ => true,
    }
}

/// Whether every node of a file stands where the original reads it.
pub fn is_valid(root: &Node) -> bool {
    let nodes = flattened(root);
    nodes.iter().all(|(node, parent)| is_allowed(node, nodes[*parent].0))
}
