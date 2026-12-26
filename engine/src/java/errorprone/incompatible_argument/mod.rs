//! IncompatibleArgumentType: an argument whose type can never equal the type argument that `@CompatibleWith` names on
//! the parameter it is passed to. The name is resolved against the receiver's type arguments after capture conversion.
//! A type parameter of the method itself stands for what javac infers at the call (`inferred`). Where the engine
//! cannot infer it, or the name is a type parameter of an enclosing class of an inner class (the engine's types do
//! not carry the outer instance's type arguments), the engine hands the file back to Error Prone.
use super::Context;
use super::capture::Captures;
use super::compat::compatibility;
use super::hierarchy::super_methods;
use super::javac_print::printed;
use super::shape::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::java::types::expr::Call;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Method, Type, flag};
use tree_sitter::Node;

mod inferred;

use inferred::{Inferred, inferred};

const NAME: &str = "IncompatibleArgumentType";
const ANNOTATION: &str = "com.google.errorprone.annotations.CompatibleWith";

/// The type argument name `@CompatibleWith` gives for each parameter of a method declared in `owner`.
fn names(index: &TypeIndex, owner: &str, method: &Method) -> Vec<Option<String>> {
    (0..method.parameters.len())
        .map(|at| {
            let kept = method
                .detail
                .parameter_kept
                .get(at)?
                .iter()
                .find(|kept| kept.name == ANNOTATION)?;
            index.element_text(owner, kept.get("value")?)
        })
        .collect()
}

/// Whether `name` is a type parameter of a class that encloses `class` with an enclosing instance.
fn of_outer_instance(index: &TypeIndex, class: &str, name: &str) -> bool {
    let mut current = class.to_string();
    while let Some(info) = index.get(&current) {
        let inner = info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) == 0
            && !info.is_interface
            && info.outer_instance != Some(false);
        let Some((outer, _)) = current.rsplit_once('.') else {
            return false;
        };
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
    if node.tag() != "method_invocation" || list.is_empty() {
        return;
    }
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return;
    };
    let index = context.resolver.index;
    let (owner, required) = match required(index, &resolved) {
        Required::Names(owner, names) => (owner, names),
        Required::Nothing => return,
        Required::Unsure => return context.hand_back(NAME, node),
    };
    let Some(declaring) = index.get(&owner) else { return };
    let captures = Captures {
        context,
        node,
        captured: Default::default(),
    };
    let Some(receiver) = captures.call_receiver(&resolved) else {
        return;
    };
    let asked = Asked {
        captures: &captures,
        resolved: &resolved,
        declaring,
        receiver,
        list: &list,
    };
    let count = resolved.method.parameters.len();
    for (at, tree) in list.iter().copied().enumerate() {
        let position = if resolved.method.varargs && at + 1 >= count {
            count.saturating_sub(1)
        } else {
            at
        };
        let Some(Some(name)) = required.get(position) else {
            continue;
        };
        match asked.target(name) {
            Inferred::Known(target) => report(&captures, tree, &target),
            Inferred::Silent => {}
            Inferred::Unknown => context.hand_back(NAME, node),
        }
    }
}

/// The type parameters a method asks some of its arguments to be compatible with.
enum Required {
    /// The class that asks, and the name for each parameter.
    Names(String, Vec<Option<String>>),
    Nothing,
    Unsure,
}

/// Read from the method, or else from the first method it overrides that asks.
fn required(index: &TypeIndex, resolved: &Call) -> Required {
    let own = names(index, &resolved.declaring, &resolved.method);
    if own.iter().any(Option::is_some) {
        return Required::Names(resolved.declaring.clone(), own);
    }
    let Some(origin) = index.get(&resolved.declaring) else {
        return Required::Nothing;
    };
    for (class, method) in super_methods(index, origin, &resolved.method) {
        let found = names(index, &class.name, method);
        if found.iter().flatten().any(|name| method.type_parameters.contains(name)) {
            return Required::Unsure;
        }
        if found.iter().any(Option::is_some) {
            return Required::Names(class.name.clone(), found);
        }
    }
    Required::Nothing
}

/// A call to a method that asks for compatible arguments.
struct Asked<'a, 'c, 't> {
    captures: &'a Captures<'c, 't>,
    resolved: &'a Call,
    declaring: &'a ClassInfo,
    receiver: Type,
    list: &'a [Node<'t>],
}

impl Asked<'_, '_, '_> {
    /// The type that the type parameter `name` stands for at the call.
    fn target(&self, name: &String) -> Inferred {
        let (context, node) = (self.captures.context, self.captures.node);
        let owner = &self.declaring.name;
        if self.resolved.method.type_parameters.contains(name) {
            return inferred(context, node, &self.resolved.method, name, self.list);
        }
        let mut parameters = self.declaring.type_parameters.iter();
        if let Some(place) = parameters.position(|(parameter, _)| parameter == name) {
            return match self.captures.type_argument(&self.receiver, owner, place) {
                Some(found) => Inferred::Known(found),
                None if *owner == self.resolved.declaring => Inferred::Silent,
                None => Inferred::Unknown,
            };
        }
        if of_outer_instance(context.resolver.index, owner, name) {
            Inferred::Unknown
        } else {
            Inferred::Silent
        }
    }
}

fn report(captures: &Captures, tree: Node, target: &Type) {
    let context = captures.context;
    let Some(source) = context.resolver.printing().type_of(tree) else {
        return;
    };
    let (upper_target, upper_source) = (captures.upper(target), captures.upper(&source));
    if !captures.known(&upper_target) || !captures.known(&upper_source) {
        return;
    }
    let Some(report) = compatibility(context, &upper_target, &upper_source, &[], &[]) else {
        return;
    };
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
    context.report_fixed(NAME, captures.node, preferred(tree), &message, &[]);
}
