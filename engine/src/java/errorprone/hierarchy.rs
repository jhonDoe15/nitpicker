//! Questions about supertypes and overriding, answered the way javac orders and decides them.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Method, OBJECT, Type, flag};
use crate::java::types::scope::enclosing_type;
use std::collections::HashMap;
use tree_sitter::Node;

pub fn supers(index: &TypeIndex, name: &str) -> Vec<String> {
    let Some(info) = index.get(name) else { return Vec::new() };
    let mut list: Vec<String> = info.superclass.iter().cloned().collect();
    if info.superclass.is_none() && name != OBJECT {
        list.push(OBJECT.to_string());
    }
    list.extend(info.interfaces.iter().cloned());
    list
}

fn rank(index: &TypeIndex, name: &str, known: &mut HashMap<String, u32>) -> u32 {
    if name == OBJECT {
        return 0;
    }
    if let Some(found) = known.get(name) {
        return *found;
    }
    known.insert(name.to_string(), 1);
    let above = supers(index, name)
        .iter()
        .map(|parent| rank(index, parent, known))
        .max()
        .unwrap_or(0);
    known.insert(name.to_string(), above + 1);
    above + 1
}

/// Every supertype of a class, the class itself left out, in the order of javac's `Types.closure`: farthest from
/// `Object` first, and among types of the same rank the one whose full name sorts first.
pub fn closure(index: &TypeIndex, name: &str) -> Vec<String> {
    let mut order: Vec<String> = Vec::new();
    let mut queue: std::collections::VecDeque<String> = supers(index, name).into();
    while let Some(current) = queue.pop_front() {
        if order.contains(&current) {
            continue;
        }
        queue.extend(supers(index, &current));
        order.push(current);
    }
    let mut known = HashMap::new();
    let mut ranked: Vec<(u32, String)> = order
        .into_iter()
        .map(|parent| (rank(index, &parent, &mut known), parent))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    ranked.into_iter().map(|(_, parent)| parent).collect()
}

pub fn own_type(index: &TypeIndex, name: &str) -> Type {
    let bounds = index
        .get(name)
        .map(|info| info.type_parameters.iter().map(|(_, bound)| bound.clone()).collect());
    Type::Class(name.to_string(), bounds.unwrap_or_default())
}

/// The parameters of a method or constructor; a compact constructor has the components of its record.
pub fn formals(method: Node<'_>) -> Vec<Node<'_>> {
    let header = if method.tag() == "compact_constructor_declaration" {
        crate::engine::source::parent(method)
            .and_then(crate::engine::source::parent)
            .unwrap_or(method)
    } else {
        method
    };
    header
        .child_by_field_name("parameters")
        .map_or_default(named_children)
        .into_iter()
        .filter(|part| matches!(part.tag(), "formal_parameter" | "spread_parameter"))
        .collect()
}

/// The index entry of a method declaration, with the name of its class.
pub fn declared_method<'c>(context: &'c Context, method: Node) -> Option<(&'c ClassInfo, &'c Method)> {
    let owner = enclosing_type(context.file, context.resolver.scope, method)?;
    let info = context.resolver.index.get(&owner)?;
    let name = match method.tag() {
        "method_declaration" | "annotation_type_element_declaration" => {
            context.text(method.child_by_field_name("name")?)
        }
        _ => "<init>",
    };
    let parameters = formals(method);
    let slots = context.method_slots(&owner, info);
    let candidates: Vec<&Method> = slots
        .get(&(name.to_string(), parameters.len()))
        .map_or_else(Vec::new, |at| at.iter().map(|slot| &info.methods[*slot]).collect());
    if candidates.len() == 1 {
        return Some((info, candidates[0]));
    }
    let written: Vec<Option<String>> = parameters
        .iter()
        .map(|parameter| match parameter.tag() {
            "spread_parameter" => named_children(*parameter)
                .into_iter()
                .find_map(|part| context.resolver.type_node(part))
                .map(|element| format!("{}[]", element.erased().name())),
            _ => context
                .resolver
                .declared_type(*parameter, None)
                .map(|kind| kind.erased().name()),
        })
        .collect();
    candidates
        .into_iter()
        .find(|candidate| {
            candidate
                .parameters
                .iter()
                .zip(&written)
                .all(|(formal, own)| own.as_ref().is_none_or(|own| *own == formal.name()))
        })
        .map(|found| (info, found))
}

fn overridable_in(other: &Method, declaring: &ClassInfo, origin: &ClassInfo) -> bool {
    if other.is_private {
        return false;
    }
    if other.flags & flag::PUBLIC != 0 || declaring.is_interface {
        return true;
    }
    !origin.is_interface && (other.flags & flag::PROTECTED != 0 || declaring.package == origin.package)
}

pub fn sub_signature(
    index: &TypeIndex,
    origin: &ClassInfo,
    method: &Method,
    declaring: &ClassInfo,
    other: &Method,
) -> bool {
    if method.parameters.len() != other.parameters.len() {
        return false;
    }
    if method.parameters == other.parameters {
        return true;
    }
    let map = index.member_map(&own_type(index, &origin.name), &declaring.name);
    let seen: Vec<Type> = other
        .generic_parameters
        .iter()
        .map(|formal| formal.substitute(&map))
        .collect();
    if seen == method.generic_parameters || seen.iter().map(Type::erased).eq(method.parameters.iter().cloned()) {
        return true;
    }
    let outer = outer_variables(index, &origin.name, &declaring.name);
    let is_nested = !outer.is_empty();
    let mut around = map;
    around.extend(outer);
    is_nested
        && other
            .generic_parameters
            .iter()
            .map(|formal| formal.substitute(&around).erased())
            .eq(method.parameters.iter().cloned())
}

/// The type variables of the classes around `declaring`, as the classes around `origin` fill them in.
fn outer_variables(index: &TypeIndex, origin: &str, declaring: &str) -> Vec<(String, Type)> {
    let mut found = Vec::new();
    for outer in outer_names(declaring) {
        let Some(info) = index.get(outer).filter(|info| !info.type_parameters.is_empty()) else {
            continue;
        };
        let mut around = outer_names(origin);
        if let Some(inner) = around.find(|inner| index.has(inner) && index.is_subtype(inner, outer)) {
            let given = index.member_map(&own_type(index, inner), outer);
            let names = info.type_parameters.iter().map(|(name, _)| name);
            found.extend(names.filter_map(|name| Some((name.clone(), given.get(name)?.clone()))));
        }
    }
    found
}

fn outer_names(class: &str) -> impl Iterator<Item = &str> {
    class.rmatch_indices('.').map(|(end, _)| &class[..end])
}

/// Every method in the supertypes that the method overrides, in the order of `ASTHelpers.streamSuperMethods`.
pub fn super_methods<'c>(
    index: &'c TypeIndex,
    origin: &ClassInfo,
    method: &Method,
) -> Vec<(&'c ClassInfo, &'c Method)> {
    if !method.is_instance_method() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for parent in closure(index, &origin.name) {
        let Some(declaring) = index.get(&parent) else { continue };
        found.extend(
            declaring
                .methods
                .iter()
                .find(|other| {
                    other.name == method.name
                        && !other.is_static
                        && overridable_in(other, declaring, origin)
                        && sub_signature(index, origin, method, declaring, other)
                })
                .map(|other| (declaring, other)),
        );
    }
    found
}

/// The first method in the supertypes that the method overrides.
pub fn super_method<'c>(
    context: &'c Context,
    origin: &ClassInfo,
    method: &Method,
) -> Option<(&'c ClassInfo, &'c Method)> {
    super_methods(context.resolver.index, origin, method).into_iter().next()
}

/// Whether a method declaration overrides something. An anonymous class written with `<>` takes its type arguments
/// from the place it stands in, so there a parameter that is a type variable above fits any type. A method whose
/// class is not known counts as overriding.
pub fn overrides(context: &Context, method: Node) -> bool {
    let Some((origin, declared)) = declared_method(context, method) else {
        return true;
    };
    let index = context.resolver.index;
    if !super_methods(index, origin, declared).is_empty() {
        return true;
    }
    let creation = crate::engine::source::parent(method)
        .and_then(crate::engine::source::parent)
        .filter(|owner| owner.kind() == "object_creation_expression");
    let diamond = creation
        .and_then(|owner| owner.child_by_field_name("type"))
        .is_some_and(|written| context.text(written).ends_with("<>"));
    let alike = |other: &Method| {
        other.name == declared.name
            && other.parameters.len() == declared.parameters.len()
            && !other.is_static
            && !other.is_private
            && other
                .generic_parameters
                .iter()
                .zip(&other.parameters)
                .zip(&declared.parameters)
                .all(|((generic, erased), own)| generic.mentions_variable() || erased == own)
    };
    diamond
        && closure(index, &origin.name)
            .iter()
            .filter_map(|class| index.get(class))
            .any(|class| class.methods.iter().any(alike))
}

pub fn simple_name(class: &str) -> &str {
    let last = class.rsplit('.').next().unwrap_or(class);
    if last.starts_with(|first: char| first.is_ascii_digit()) {
        last.trim_start_matches(|digit: char| digit.is_ascii_digit())
    } else {
        last
    }
}

pub fn annotation_names<'f>(context: &'f Context, declaration: Node) -> Vec<&'f str> {
    crate::java::helpers::modifiers(declaration)
        .map_or_default(children)
        .into_iter()
        .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
        .filter_map(|annotation| annotation.child_by_field_name("name"))
        .map(|name| context.text(name))
        .collect()
}

pub fn has_annotation(context: &Context, declaration: Node, simple: &str) -> bool {
    annotation_names(context, declaration)
        .iter()
        .any(|name| name.rsplit('.').next() == Some(simple))
}
