//! The parameter type a `null` argument meets, where the source of this file writes it: a method of a class around
//! the call (the class's type variables are the same at the call), or a constructor of a class of this file, whose
//! type variables stand for the type arguments `new` writes (a raw `new` erases them).
use super::unsafe_wildcard_targets::{Target, Targets};
use crate::engine::source::{children, named_children, walk};
use crate::java::types::model::Bindings;
use crate::java::types::model::Type;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

fn declaration_of<'t>(targets: &Targets<'t>, class: &str) -> Option<Node<'t>> {
    let scope = targets.context.resolver.scope;
    let mut found = None;
    walk(targets.context.file.tree.root_node(), |node| {
        if found.is_none()
            && TYPE_DECLARATIONS.contains(&node.kind())
            && scope.names.get(&node.id()).is_some_and(|name| name == class)
        {
            found = Some(node);
        }
    });
    found
}

/// The written parameters of a method or constructor: each node and whether it is the variable arity one.
fn parameters(member: Node) -> Vec<(Node, bool)> {
    let list = member.child_by_field_name("parameters").map_or_default(named_children);
    list.into_iter()
        .filter_map(|part| match part.kind() {
            "formal_parameter" => Some((part, false)),
            "spread_parameter" => Some((part, true)),
            _ => None,
        })
        .collect()
}

fn written_type(targets: &Targets, parameter: Node, spread: bool) -> Option<Type> {
    if !spread {
        return targets.printing.generic_declared_type(parameter, None);
    }
    let element = named_children(parameter)
        .into_iter()
        .find(|part| !matches!(part.kind(), "modifiers" | "variable_declarator"))?;
    Some(Type::Array(Box::new(targets.printing.generic_type_node(element)?)))
}

/// The parameter at `position` (the last one for the arguments past it) of the one member of the class that the
/// resolver's choice can be, with the class's type variables replaced by `arguments`.
pub fn parameter<'t>(
    targets: &Targets<'t>,
    class: &str,
    name: &str,
    arguments: Option<Vec<Type>>,
    position: usize,
    call: Node<'t>,
) -> Target<'t> {
    let index = targets.context.resolver.index;
    let resolver = targets.context.resolver;
    let outer = class.rsplit_once('.').and_then(|(outer, _)| index.get(outer));
    if outer.is_some_and(|outer| !outer.type_parameters.is_empty()) {
        return Target::Unknown;
    }
    let Some(declaration) = declaration_of(targets, class) else {
        return Target::Unknown;
    };
    let chosen = if name == "<init>" {
        resolver.resolve_constructor(call)
    } else {
        resolver.resolve_call(call)
    };
    let Some(chosen) = chosen else { return Target::Unknown };
    let (count, varargs) = (chosen.method.parameters.len(), chosen.method.varargs);
    let mut members = members_like(targets, declaration, name, (count, varargs));
    let canonical = declaration.kind() == "record_declaration" && members.is_empty() && name == "<init>";
    if canonical {
        members.push(declaration);
    }
    let [member] = members[..] else {
        return Target::Unknown;
    };
    let is_generic = member.child_by_field_name("type_parameters").is_some()
        || children(member).iter().any(|part| part.kind() == "type_parameters");
    if is_generic && !canonical {
        return Target::Unknown;
    }
    let written = parameters(member);
    let Some((parameter, spread)) = written.get(position.min(written.len().saturating_sub(1))).copied() else {
        return Target::Unknown;
    };
    let Some(mut kind) = written_type(targets, parameter, spread) else {
        return Target::Unknown;
    };
    if let Some(arguments) = arguments {
        let names = type_parameter_names(targets, declaration);
        if arguments.is_empty() && !names.is_empty() {
            kind = kind.erased();
        } else if arguments.len() == names.len() {
            let map: Bindings = names.into_iter().zip(arguments).collect();
            kind = kind.substitute(&map);
        } else {
            return Target::Unknown;
        }
    }
    Target::Known(kind, super::unsafe_wildcard_targets::heads(parameter))
}

/// The class's own methods of the name, or its constructors, with this many parameters.
fn members_like<'t>(
    targets: &Targets<'t>,
    declaration: Node<'t>,
    name: &str,
    (count, varargs): (usize, bool),
) -> Vec<Node<'t>> {
    let is_named = |member: &Node<'t>| {
        if name == "<init>" {
            return member.kind() == "constructor_declaration";
        }
        let written = member.child_by_field_name("name");
        member.kind() == "method_declaration"
            && written.is_some_and(|written| targets.context.file.text_of(written) == name)
    };
    let mut members = declaration.child_by_field_name("body").map_or_default(children);
    members.retain(|member| {
        is_named(member) && {
            let written = parameters(*member);
            written.len() == count && written.last().is_some_and(|last| last.1) == varargs
        }
    });
    members
}

fn type_parameter_names<'t>(targets: &Targets<'t>, declaration: Node<'t>) -> Vec<String> {
    let parameters = declaration
        .child_by_field_name("type_parameters")
        .map_or_default(named_children);
    let is_name = |part: &Node| matches!(part.kind(), "type_identifier" | "identifier");
    let names = parameters
        .into_iter()
        .filter_map(|parameter| children(parameter).into_iter().find(is_name));
    names
        .map(|name| targets.context.file.text_of(name).to_string())
        .collect()
}

/// A type with no type arguments anywhere, so no `? super` argument: the index keeps a wildcard's bound in place of
/// the wildcard, so only a type without arguments is sure to have none. A wildcard stands for its capture, which has
/// no type arguments either.
fn plain(kind: &Type) -> bool {
    match kind {
        Type::Class(_, arguments) => arguments.is_empty(),
        Type::Array(element) => plain(element),
        Type::Primitive(_) | Type::Wildcard => true,
        _ => false,
    }
}

/// Whether the parameter a `null` argument meets, in the method or constructor the call resolves to wherever it is
/// declared, cannot hold a `? super` argument: its type, with the declaring class's own type variables replaced by
/// the receiver's type arguments, has no type arguments at all. Error Prone reports a `null` argument only for a
/// parameter type with such an argument, so no row can come from it.
pub fn without_lower_bound(targets: &Targets, call: Node, position: usize) -> bool {
    let resolver = targets.context.resolver;
    let outer = call.kind() != "method_invocation"
        && children(call)
            .first()
            .is_some_and(|first| !matches!(first.kind(), "new" | "this" | "super"));
    let resolved = match call.kind() {
        "method_invocation" => resolver.resolve_call(call),
        "object_creation_expression" if !outer => resolver.resolve_constructor(call),
        "explicit_constructor_invocation" if !outer => resolver.resolve_delegation(call),
        _ => None,
    };
    let Some(resolved) = resolved.filter(|resolved| !resolved.raw) else {
        return false;
    };
    let formals = &resolved.method.generic_parameters;
    let Some(formal) = formals.get(position.min(formals.len().saturating_sub(1))) else {
        return false;
    };
    if plain(formal) {
        return true;
    }
    let index = resolver.index;
    let Some(info) = index.get(&resolved.declaring) else {
        return false;
    };
    let Some(given) = index
        .arguments_as(&resolved.receiver, &resolved.declaring)
        .filter(|given| given.len() == info.type_parameters.len())
    else {
        return false;
    };
    let method = &resolved.method.type_parameters;
    let map: Bindings = info
        .type_parameters
        .iter()
        .map(|(name, _)| name.clone())
        .zip(given)
        .filter(|(name, _)| !method.contains(name))
        .collect();
    plain(&formal.substitute(&map))
}
