//! The types javac works out for the parameters of a lambda and for the variable of an enhanced `for` with `var`: it
//! writes them into its tree at the name of the parameter, or at the `var`, and checks the classes in them there. The
//! warnings of javac before 22 for them have no file or line, so nitpicker does not see them.
use super::super::{Lint, status};
use super::{BOTH, class_use};
use crate::engine::source::children;
use crate::java::fields::Fields;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use crate::java::types::project::jdk_major;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

const POSITION_FROM: u32 = 22;

pub fn lambda(lint: &Lint, lambda: Node) {
    let Some(written) = lambda.field("parameters").filter(|_| jdk_major() >= POSITION_FROM) else { return };
    if written.kind() == "identifier" {
        return classes(lint, written, &|resolver| resolver.inferred_parameter(lambda, 0));
    }
    let listed = children(written).into_iter().filter(|part| part.is_named() && !part.kind().ends_with("comment"));
    for (position, parameter) in listed.enumerate() {
        let var = || parameter.field("type").is_some_and(|kind| lint.file.text_of(kind) == "var");
        if parameter.kind() == "identifier" || var() {
            classes(lint, parameter.field("name").unwrap_or(parameter), &|resolver| resolver.inferred_parameter(lambda, position));
        }
    }
}

pub fn enhanced_for(lint: &Lint, statement: Node) {
    let Some(kind) = statement.field("type").filter(|kind| jdk_major() >= POSITION_FROM && lint.file.text_of(*kind) == "var") else { return };
    let (Some(name), Some(body)) = (statement.field("name"), statement.field("body")) else { return };
    classes(lint, kind, &|resolver| match resolver.binding(body, lint.file.text_of(name)) {
        Some(Binding::Local(element)) => element,
        _ => None,
    });
}

/// Reports the deprecated classes of a type javac writes at `at`. It writes none for a type variable, a captured one
/// included, where the engine works with its bound: a type that differs once wildcards are kept is left to javac.
fn classes(lint: &Lint, at: Node, inferred: &dyn Fn(&Resolver) -> Option<Type>) {
    let Some(kind) = inferred(lint.resolver) else { return lint.hand_back(BOTH, at, "a variable whose inferred type the engine does not know") };
    if !deprecated(lint, &kind) {
        return;
    }
    if inferred(&lint.resolver.linting()).as_ref() != Some(&kind) {
        return lint.hand_back(BOTH, at, "an inferred type with a deprecated class and a wildcard or a type variable");
    }
    named(&kind, &mut |class| {
        outward(class).filter(|class| lint.index.get(class).is_some()).for_each(|class| class_use(lint, Lint::line(at), at, class));
    });
}

fn deprecated(lint: &Lint, kind: &Type) -> bool {
    let mut found = false;
    named(kind, &mut |class| found |= outward(class).any(|class| lint.index.get(class).is_some_and(|info| status(info.flags, &info.class_annotations).is_some())));
    found
}

/// A class and the names around it.
fn outward(class: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(class), |name| name.rsplit_once('.').map(|(outer, _)| outer))
}

fn named(kind: &Type, visit: &mut dyn FnMut(&str)) {
    match kind {
        Type::Class(name, arguments) => {
            visit(name);
            arguments.iter().for_each(|argument| named(argument, visit));
        }
        Type::Array(part) | Type::Bounded(_, part) => named(part, visit),
        _ => {}
    }
}
