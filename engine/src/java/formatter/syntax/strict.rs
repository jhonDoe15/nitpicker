//! What javac's parser refuses although it has the shape of Java. Such a file is an error of the original, so it must
//! not be answered here.
use super::{Case, Method, Node, NodeKind, TypeDeclaration, TypeKind, Variable, flattened};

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
        && (method.default.is_none() || method.body.is_none())
        && (!method.is_compact || kind == Some(TypeKind::Record))
        && method.parameters.iter().all(is_field_or_other)
        && !method.returns.as_deref().is_some_and(is_var)
        && method.throws.iter().all(is_class_type)
}

/// Whether a guard has no lambda with parameters outside of the arguments of a call: javac takes its arrow for the one
/// of the case.
fn is_guard(guard: &Node) -> bool {
    let nodes = flattened(guard);
    let is_loose = |mut at: usize| {
        while at > 0 {
            let (node, parent) = nodes[at];
            let of = nodes[parent].0;
            if matches!(of.kind, NodeKind::Call { .. } | NodeKind::New { .. }) && !is_owner(node, of) {
                return false;
            }
            at = parent;
        }
        true
    };
    !nodes.iter().enumerate().any(|(at, (node, _))| {
        matches!(&node.kind, NodeKind::Lambda { parameters, .. } if !parameters.is_empty()) && is_loose(at)
    })
}

/// Whether only patterns come before the `when` of a case.
fn is_case(case: &Case) -> bool {
    let is_pattern = |label: &Node| matches!(label.kind, NodeKind::Binding(_) | NodeKind::RecordPattern(..));
    let is_guarded = !case.labels.is_empty() && case.labels.iter().all(is_pattern);
    let has_call = |label: &Node| {
        flattened(label)
            .iter()
            .any(|(node, _)| matches!(node.kind, NodeKind::Call { .. }))
    };
    case.guard.as_deref().is_none_or(|guard| is_guarded && is_guard(guard)) && !case.labels.iter().any(has_call)
}

/// Whether a type may have a member: a field of an interface has a value, and a file has no block of code.
fn is_member_of(kind: TypeKind, member: &Node) -> bool {
    let is_known = match (&member.kind, kind) {
        (NodeKind::Variable(field), TypeKind::Interface | TypeKind::Annotation) => field.value.is_some(),
        (NodeKind::Variable(field), TypeKind::Implicit) => {
            let is_array = |of_type: &Node| matches!(of_type.kind, NodeKind::Array(_));
            !field.of_type.as_deref().is_some_and(is_array)
        }
        (NodeKind::Method(method), TypeKind::Implicit) => {
            let first = method.type_parameters.first();
            let is_before = |annotation: &Node| first.is_none_or(|first| annotation.start < first.start);
            method.modifiers.annotations.iter().all(is_before)
        }
        (NodeKind::Block { .. }, TypeKind::Implicit) => false,
        _ => true,
    };
    is_known && is_field_or_other(member)
}

/// Whether each field of a file without a class is declared on its own.
fn is_one_by_one(declared: &TypeDeclaration) -> bool {
    let is_shared = |pair: &[Node]| {
        pair[0].start == pair[1].start && pair.iter().all(|member| matches!(member.kind, NodeKind::Variable(_)))
    };
    declared.kind != TypeKind::Implicit || !declared.members.windows(2).any(is_shared)
}

/// Whether a file has nothing before a record or a module that makes it start in another way than the original reads:
/// a semicolon before all types is followed by one with a keyword, and a module stands alone.
fn is_plainly_started(types: &[Node], has_module: bool) -> bool {
    let is_type = |node: &&Node| !matches!(node.kind, NodeKind::Empty);
    let first = types.iter().find(is_type);
    let is_record = |node: &Node| matches!(&node.kind, NodeKind::Type(declared) if declared.kind == TypeKind::Record);
    let starts_with_sign = types.first().is_some_and(|node| !is_type(&node));
    !(has_module && !types.is_empty()) && !(starts_with_sign && first.is_none_or(is_record))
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
        NodeKind::Reference { on, .. } => !flattened(on)
            .iter()
            .any(|(node, _)| matches!(node.kind, NodeKind::Annotated(..))),
        NodeKind::Call { on: None, name, .. } => *name != "yield",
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
                && is_one_by_one(declared)
                && declared.components.iter().all(is_field_or_other)
                && declared
                    .members
                    .iter()
                    .all(|member| is_member_of(declared.kind, member))
        }
        NodeKind::New { body: Some(body), .. } => body.iter().all(is_field_or_other),
        NodeKind::File { types, module, .. } => is_plainly_started(types, module.is_some()),
        _ => true,
    }
}

/// Whether every node of a file stands where the original reads it.
pub fn is_valid(root: &Node) -> bool {
    let nodes = flattened(root);
    nodes.iter().all(|(node, parent)| is_allowed(node, nodes[*parent].0))
}
