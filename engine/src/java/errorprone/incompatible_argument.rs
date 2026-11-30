//! IncompatibleArgumentType: an argument whose type can never equal the type argument that `@CompatibleWith` names on
//! the parameter it is passed to. The name is resolved against the receiver's type arguments after capture conversion.
//! Where it names a type parameter of the method itself (needs inference) or of an enclosing class of an inner class
//! (needs the outer instance's type), the engine hands the file back to Error Prone.
use super::Context;
use super::capture::Captures;
use super::compat::compatibility;
use super::hierarchy::super_methods;
use super::javac_print::printed;
use super::shape::{arguments, preferred};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{Method, Type, flag};
use tree_sitter::Node;

const NAME: &str = "IncompatibleArgumentType";
const ANNOTATION: &str = "com.google.errorprone.annotations.CompatibleWith";

/// The type argument name `@CompatibleWith` gives for each parameter of a method declared in `owner`.
fn names(index: &TypeIndex, owner: &str, method: &Method) -> Vec<Option<String>> {
    (0..method.parameters.len())
        .map(|at| {
            let kept = method.detail.parameter_kept.get(at)?.iter().find(|kept| kept.name == ANNOTATION)?;
            index.element_text(owner, kept.get("value")?)
        })
        .collect()
}

fn mentions(kind: &Type, name: &str) -> bool {
    match kind {
        Type::Variable(found) => found == name,
        Type::Class(_, given) => given.iter().any(|part| mentions(part, name)),
        Type::Array(element) | Type::Bounded(_, element) => mentions(element, name),
        _ => false,
    }
}

/// Whether `name` is a type parameter of a class that encloses `class` with an enclosing instance.
fn of_outer_instance(index: &TypeIndex, class: &str, name: &str) -> bool {
    let mut current = class.to_string();
    while let Some(info) = index.get(&current) {
        let inner = info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) == 0 && !info.is_interface && info.outer_instance != Some(false);
        let Some((outer, _)) = current.rsplit_once('.') else { return false };
        if !inner {
            return false;
        }
        let Some(above) = index.get(outer) else { return false };
        if above.type_parameters.iter().any(|(parameter, _)| parameter == name) {
            return true;
        }
        current = outer.to_string();
    }
    false
}

pub fn incompatible_argument_type(context: &Context, node: Node) {
    let list = arguments(node);
    if node.kind() != "method_invocation" || list.is_empty() {
        return;
    }
    let Some(resolved) = context.resolver.resolve_call(node) else { return };
    let index = context.resolver.index;
    let (mut owner, mut required) = (resolved.declaring.clone(), names(index, &resolved.declaring, &resolved.method));
    if required.iter().all(Option::is_none) {
        let Some(origin) = index.get(&resolved.declaring) else { return };
        let above = super_methods(index, origin, &resolved.method).into_iter().map(|(class, method)| (class.name.clone(), names(index, &class.name, method)));
        let Some((class, found)) = above.into_iter().find(|(_, found)| found.iter().any(Option::is_some)) else { return };
        (owner, required) = (class, found);
    }
    let Some(declaring) = index.get(&owner) else { return };
    let captures = Captures { context, node, captured: Default::default() };
    let Some(receiver) = captures.call_receiver(&resolved) else { return };
    let printing = context.resolver.printing();
    let count = resolved.method.parameters.len();
    for (at, tree) in list.into_iter().enumerate() {
        let position = if resolved.method.varargs && at + 1 >= count { count.saturating_sub(1) } else { at };
        let Some(Some(name)) = required.get(position) else { continue };
        let target = if resolved.method.type_parameters.contains(name) {
            if resolved.method.generic_parameters.iter().any(|kind| mentions(kind, name)) {
                context.hand_back(NAME, node);
            }
            continue;
        } else if let Some(place) = declaring.type_parameters.iter().position(|(parameter, _)| parameter == name) {
            let Some(found) = captures.type_argument(&receiver, &owner, place) else { continue };
            found
        } else if of_outer_instance(index, &owner, name) {
            context.hand_back(NAME, node);
            continue;
        } else {
            continue;
        };
        let Some(source) = printing.type_of(tree) else { continue };
        let (upper_target, upper_source) = (captures.upper(&target), captures.upper(&source));
        if !captures.known(&upper_target) || !captures.known(&upper_source) {
            continue;
        }
        let Some(report) = compatibility(context, &upper_target, &upper_source, &[], &[]) else { continue };
        let (mut source_name, mut target_name) = (captures.pretty(&source), captures.pretty(&upper_target));
        if source_name == target_name {
            source_name = captures.shown(&source);
            target_name = captures.shown(&upper_target);
        }
        let message = format!(
            "Argument '{}' should not be passed to this method. Its type {source_name} is not compatible with the required type: {target_name}.{}",
            printed(context.file, tree),
            report.extra
        );
        context.report_fixed(NAME, node, preferred(tree), &message, &[]);
    }
}
