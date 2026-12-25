//! NonCanonicalType: a member type written through a subclass of the class that declares it.
use super::Context;
use super::fixes::Fix;
use super::shape::qualify_type;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::parent;
use crate::java::types::model::flag;
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

/// The part of a name from its first component that starts with an uppercase letter.
fn from_class(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    (0..bytes.len().saturating_sub(1))
        .find(|at| bytes[*at] == b'.' && bytes[at + 1].is_ascii_uppercase())
        .map(|at| &name[at + 1..])
}

fn description(canonical: &str, written: &str) -> String {
    let (canonical, written) = match (from_class(canonical), from_class(written)) {
        (Some(left), Some(right)) if left != right => (left, right),
        _ => (canonical, written),
    };
    format!("The type `{canonical}` was referred to by the non-canonical name `{written}`. This may be misleading.")
}

fn static_class(context: &Context, name: &str) -> bool {
    let index = context.resolver.index;
    let Some(info) = index.get(name) else { return false };
    let in_interface = name
        .rsplit_once('.')
        .and_then(|(owner, _)| index.get(owner))
        .is_some_and(|owner| owner.is_interface);
    info.flags & (flag::STATIC | flag::ENUM | flag::RECORD | flag::ANNOTATION) != 0 || info.is_interface || in_interface
}

/// Visibility.PROTECTED: the usage stands inside a subclass, looking outward only until a static class.
fn protected_visible(context: &Context, name: &str, owner: Option<&str>, receiver: Option<&str>, at: Node) -> bool {
    let index = context.resolver.index;
    let enclosing = enclosing_types(context.resolver.scope, at);
    if static_class(context, name) {
        let Some(owner) = owner else { return false };
        for encl in &enclosing {
            if static_class(context, encl) {
                break;
            }
            if index.is_subtype(encl, owner) {
                return true;
            }
        }
        return false;
    }
    let Some(receiver) = receiver else { return false };
    for encl in &enclosing {
        if static_class(context, encl) {
            break;
        }
        if index.is_subtype(receiver, encl) {
            return true;
        }
    }
    false
}

fn visible(context: &Context, class: &str, at: Node, receiver: Option<&str>) -> bool {
    let index = context.resolver.index;
    let scope = context.resolver.scope;
    let usage_outer = enclosing_types(scope, at).last().cloned();
    let mut current = Some(class.to_string());
    while let Some(name) = current {
        let Some(info) = index.get(&name) else { return false };
        let outer = name
            .rsplit_once('.')
            .map(|(owner, _)| owner.to_string())
            .filter(|owner| index.get(owner).is_some());
        let inside_interface = outer
            .as_ref()
            .and_then(|owner| index.get(owner))
            .is_some_and(|owner| owner.is_interface);
        if info.flags & flag::PUBLIC == 0 && !inside_interface {
            if info.flags & flag::PRIVATE != 0 {
                let mut top = name.clone();
                while let Some((owner, _)) = top.rsplit_once('.').filter(|(owner, _)| index.get(owner).is_some()) {
                    top = owner.to_string();
                }
                if usage_outer.as_ref() != Some(&top) {
                    return false;
                }
            } else if info.package != scope.package
                && (info.flags & flag::PROTECTED == 0
                    || !protected_visible(context, &name, outer.as_deref(), receiver, at))
            {
                return false;
            }
        }
        current = outer;
    }
    true
}

/// `a.new B(s) {}`: javac gives the anonymous class's qualified creation a synthetic type tree `A.B`, where `A` is the
/// type of `a`, at the position of `B`. The check sees that tree, and it is seen twice, as the creation's type and as the
/// anonymous class's supertype.
/// `a.new Inner() { ... }`: javac rewrites the class name of an anonymous class with an outer instance as a member of
/// the static type of `a`, which is a non-canonical name when `Inner` is declared in a supertype of that type.
fn qualified_anonymous(context: &Context, node: Node) {
    let Some(creation) = parent(node).filter(|holder| {
        holder.kind() == "object_creation_expression"
            && holder
                .child_by_field_name("type")
                .is_some_and(|ty| ty.id() == node.id())
    }) else {
        return;
    };
    let parts = crate::engine::source::children(creation);
    if !parts.iter().any(|part| part.kind() == "class_body") {
        return;
    }
    let Some(receiver) = parts.first().filter(|part| part.kind() != "new") else {
        return;
    };
    let Some(crate::java::types::model::Type::Class(owner, _)) = context.resolver.type_of(*receiver) else {
        return;
    };
    let name = context.text(node);
    if context.resolver.scope.package.is_empty() {
        unnamed_package(context, node, &owner, name);
        return;
    }
    let index = context.resolver.index;
    let Some(declaring) = std::iter::once(owner.clone())
        .chain(super::hierarchy::closure(index, &owner))
        .find(|class| index.has(&format!("{class}.{name}")))
    else {
        return;
    };
    let canonical = format!("{declaring}.{name}");
    let hidden = hides_owner(context, *receiver, &owner);
    let written = if hidden {
        name.to_string()
    } else {
        format!("{owner}.{name}")
    };
    if canonical == written || canonical.contains('$') || !visible(context, &canonical, node, Some(&owner)) {
        return;
    }
    let replacement = qualify_type(context, node, &canonical);
    let fix = Fix::replace(node.start_byte(), node.end_byte(), replacement);
    let message = if hidden {
        let shown = from_class(&canonical).unwrap_or(&canonical);
        format!("The type `{shown}` was referred to by the non-canonical name `{written}`. This may be misleading.")
    } else {
        description(&canonical, &written)
    };
    for _ in 0..2 {
        context.report_fixed(
            "NonCanonicalType",
            node,
            node.start_byte(),
            &message,
            std::slice::from_ref(&fix),
        );
    }
}

/// A receiver typed by a type variable or a local class: javac's tree names the class without an owner.
fn hides_owner(context: &Context, receiver: Node, owner: &str) -> bool {
    let local = owner
        .split('.')
        .any(|part| part.starts_with(|first: char| first.is_ascii_digit()));
    local
        || declared_type(context, receiver).is_some_and(|kind| {
            crate::java::types::scope::type_parameter(context.file, receiver, context.text(kind)).is_some()
        })
}

/// The written type of the parameter or local variable an identifier names.
fn declared_type<'t>(context: &Context<'t>, receiver: Node<'t>) -> Option<Node<'t>> {
    if receiver.kind() != "identifier" {
        return None;
    }
    let name = context.text(receiver);
    let named = |declaration: Node| {
        let declarators = crate::java::helpers::declarators(declaration);
        let own = declaration
            .child_by_field_name("name")
            .is_some_and(|written| context.text(written) == name);
        own || declarators.iter().any(|declarator| {
            declarator
                .child_by_field_name("name")
                .is_some_and(|written| context.text(written) == name)
        })
    };
    let mut at = receiver;
    while let Some(up) = parent(at) {
        let candidates = match up.kind() {
            "method_declaration" | "constructor_declaration" | "lambda_expression" => up
                .child_by_field_name("parameters")
                .map_or_default(crate::engine::source::named_children),
            "block" | "constructor_body" => crate::engine::source::named_children(up)
                .into_iter()
                .filter(|part| part.kind() == "local_variable_declaration" && part.start_byte() < receiver.start_byte())
                .collect(),
            "class_body" => return None,
            _ => Vec::new(),
        };
        if let Some(found) = candidates
            .into_iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "local_variable_declaration"))
            .find(|part| named(*part))
        {
            return found.child_by_field_name("type");
        }
        at = up;
    }
    None
}

/// In the unnamed package Error Prone reports every `a.new Inner() {}`, naming the type of `a` as the written owner,
/// showing the canonical name without its first part, and suggesting the canonical name.
fn unnamed_package(context: &Context, node: Node, owner: &str, name: &str) {
    let index = context.resolver.index;
    let Some(declaring) = std::iter::once(owner.to_string())
        .chain(super::hierarchy::closure(index, owner))
        .find(|class| index.has(&format!("{class}.{name}")))
    else {
        return;
    };
    let canonical = format!("{declaring}.{name}");
    let fix = Fix::replace(
        node.start_byte(),
        node.end_byte(),
        qualify_type(context, node, &canonical),
    );
    let shown = canonical.split_once('.').map_or(canonical.as_str(), |(_, rest)| rest);
    let message = format!(
        "The type `{shown}` was referred to by the non-canonical name `{owner}.{name}`. This may be misleading."
    );
    for _ in 0..2 {
        context.report_fixed(
            "NonCanonicalType",
            node,
            node.start_byte(),
            &message,
            std::slice::from_ref(&fix),
        );
    }
}

pub fn non_canonical_type(context: &Context, node: Node) {
    if node.tag() == "type_identifier" {
        qualified_anonymous(context, node);
        return;
    }
    if node.tag() != "scoped_type_identifier"
        || parent(node).is_some_and(|holder| matches!(holder.tag(), "scoped_type_identifier" | "class_literal"))
    {
        return;
    }
    let text = context.text(node);
    if text.contains(['<', '@', ' ']) {
        return;
    }
    let components: Vec<&str> = text.split('.').collect();
    let resolver = context.resolver;
    let Some((count, first)) = (1..components.len()).find_map(|count| {
        resolver
            .class_name(node, &components[..count].join("."))
            .map(|found| (count, found))
    }) else {
        return;
    };
    let Some(canonical) = resolver.class_name(node, text) else {
        return;
    };
    if canonical.contains('$') {
        return;
    }
    let written = format!("{first}.{}", components[count..].join("."));
    if canonical == written
        || !visible(
            context,
            &canonical,
            node,
            resolver
                .class_name(node, &components[..components.len() - 1].join("."))
                .as_deref(),
        )
    {
        return;
    }
    let replacement = qualify_type(context, node, &canonical);
    let fix = Fix::replace(node.start_byte(), node.end_byte(), replacement);
    let dot = crate::engine::source::children(node)
        .into_iter()
        .rev()
        .find(|part| part.kind() == ".")
        .map_or(node.start_byte(), |dot| dot.start_byte());
    let anonymous = parent(node).is_some_and(|holder| {
        holder.kind() == "object_creation_expression"
            && holder
                .child_by_field_name("type")
                .is_some_and(|ty| ty.id() == node.id())
            && crate::engine::source::children(holder)
                .iter()
                .any(|part| part.kind() == "class_body")
    });
    for _ in 0..if anonymous { 2 } else { 1 } {
        context.report_fixed(
            "NonCanonicalType",
            node,
            dot,
            &description(&canonical, &written),
            std::slice::from_ref(&fix),
        );
    }
}
