//! The types javac works out for the parameters of a lambda and for the variable of an enhanced `for` with `var`: it
//! writes them into its tree at the name of the parameter, or at the `var`, and checks the classes in them there. The
//! warnings of javac before 22 for them have no file or line, so nitpicker does not see them.
use super::super::cast::generic_outer;
use super::super::{Lint, outward, status};
use super::{BOTH, class_use};
use crate::engine::source::{children, walk};
use crate::java::fields::Fields;
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use crate::java::types::project::jdk_major;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

const POSITION_FROM: u32 = 22;

pub fn lambda(lint: &Lint, lambda: Node) {
    let Some(written) = lambda.field("parameters").filter(|_| jdk_major() >= POSITION_FROM) else {
        return;
    };
    if written.kind() == "identifier" {
        return classes(
            lint,
            Written {
                from: written,
                at: written,
            },
            &|resolver| resolver.inferred_parameter(lambda, 0),
            &|kind| outer_arguments_cleared(lint, lambda, 0, kind),
        );
    }
    let listed = children(written)
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"));
    for (position, parameter) in listed.enumerate() {
        let var = || {
            parameter
                .field("type")
                .is_some_and(|kind| lint.file.text_of(kind) == "var")
        };
        if parameter.kind() == "identifier" || var() {
            let written = Written {
                from: parameter,
                at: parameter.field("name").unwrap_or(parameter),
            };
            classes(
                lint,
                written,
                &|resolver| resolver.inferred_parameter(lambda, position),
                &|kind| outer_arguments_cleared(lint, lambda, position, kind),
            );
        }
    }
}

pub fn enhanced_for(lint: &Lint, statement: Node) {
    let Some(kind) = statement
        .field("type")
        .filter(|kind| jdk_major() >= POSITION_FROM && lint.file.text_of(*kind) == "var")
    else {
        return;
    };
    let (Some(name), Some(body), Some(value)) = (
        statement.field("name"),
        statement.field("body"),
        statement.field("value"),
    ) else {
        return;
    };
    if !elements_known(lint, value) {
        return lint.hand_back(
            BOTH,
            kind,
            "a loop over a value whose type the engine may read otherwise than javac",
        );
    }
    let from = children(statement)
        .into_iter()
        .find(|part| part.kind() == "modifiers")
        .unwrap_or(kind);
    classes(
        lint,
        Written { from, at: kind },
        &|resolver| match resolver.binding(body, lint.file.text_of(name)) {
            Some(Binding::Local(element)) => element,
            _ => None,
        },
        &|_| false,
    );
}

/// Whether the type a loop goes over is written as a class with its type arguments or an array: the engine reads a type
/// variable as its first bound without the arguments, also one that a call returns, and a choice between two values as
/// one of them.
fn elements_known(lint: &Lint, value: Node) -> bool {
    let value = unwrap(value);
    let call = (value.kind() == "method_invocation")
        .then(|| lint.resolver.resolve_call(value))
        .flatten();
    if call.is_some_and(|call| {
        matches!(
            &call.method.generic_returns,
            Type::Variable(name) if call.method.type_parameters.contains(name)
        )
    }) {
        return false;
    }
    let sure = |resolver: &Resolver| {
        resolver
            .type_of(value)
            .is_some_and(|kind| kind.is_class_or_array() && !resolver.raw(&kind))
    };
    !matches!(value.kind(), "ternary_expression" | "switch_expression")
        && sure(lint.resolver)
        && sure(&lint.resolver.linting())
}

/// The engine drops the type arguments of the bound of a type variable. In `T extends List<Gone>` they hold a deprecated
/// class that javac names wherever it infers a type from a `T`, so the file is left to javac.
pub fn bounded_variable(lint: &Lint, parameter: Node) {
    if jdk_major() < POSITION_FROM {
        return;
    }
    let bounds = children(parameter)
        .into_iter()
        .filter(|part| part.kind() == "type_bound");
    for argument in bounds
        .flat_map(|bound| of_kind(bound, &["type_arguments"]))
        .flat_map(|given| of_kind(given, &["type_identifier", "scoped_type_identifier"]))
    {
        let class = lint.resolver.class_name(argument, lint.file.text_of(argument));
        if class.is_some_and(|class| deprecated(lint, &Type::class(&class))) {
            return lint.hand_back(
                BOTH,
                argument,
                "a deprecated class in the bound of a type variable, which the engine does not keep",
            );
        }
    }
}

fn of_kind<'t>(root: Node<'t>, kinds: &[&str]) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(root, |node| {
        if kinds.contains(&node.kind()) {
            found.push(node);
        }
    });
    found
}

/// A declaration without a written type: where its modifiers start, and where the engine reports.
struct Written<'t> {
    from: Node<'t>,
    at: Node<'t>,
}

/// Reports the deprecated classes of a type javac writes at `at`. It writes none for a type variable, a captured one
/// included, where the engine works with its bound: a type that differs once wildcards are kept is left to javac.
fn classes(
    lint: &Lint,
    Written { from, at }: Written,
    inferred: &dyn Fn(&Resolver) -> Option<Type>,
    cleared: &dyn Fn(&Type) -> bool,
) {
    let Some(kind) = inferred(lint.resolver) else {
        return lint.hand_back(BOTH, at, "a variable whose inferred type the engine does not know");
    };
    if inside_generic(lint, &kind) && !cleared(&kind) {
        return lint.hand_back(
            BOTH,
            at,
            "an inferred type inside a generic class, whose type arguments the engine does not keep",
        );
    }
    if !deprecated(lint, &kind) {
        return;
    }
    if Lint::line(from) != Lint::line(at) {
        return lint.hand_back(
            BOTH,
            at,
            "a declaration over several lines, whose line javac takes from one of its parts",
        );
    }
    if inferred(&lint.resolver.linting()).as_ref() != Some(&kind) {
        return lint.hand_back(
            BOTH,
            at,
            "an inferred type with a deprecated class and a wildcard or a type variable",
        );
    }
    named(&kind, &mut |class| {
        outward(class)
            .filter(|class| lint.index.get(class).is_some())
            .for_each(|class| class_use(lint, Lint::line(at), at, class));
    });
}

fn deprecated(lint: &Lint, kind: &Type) -> bool {
    let mut found = false;
    named(kind, &mut |class| {
        found |= outward(class).any(|class| {
            lint.index
                .get(class)
                .is_some_and(|info| status(info.flags, &info.class_annotations).is_some())
        });
    });
    found
}

/// Whether a class of a type is an inner class of a generic one, as `Entry` in `Table<Row>.Entry`.
fn inside_generic(lint: &Lint, kind: &Type) -> bool {
    let mut found = false;
    named(kind, &mut |class| found |= generic_outer(lint, &Type::class(class)));
    found
}

/// Whether the outer type arguments of a lambda parameter are known to hold no deprecated class: the lambda is an
/// argument of a method of a class file that writes the type which the functional interface hands to this parameter, and
/// none of what the method writes on a class around a member class is deprecated or a type variable.
fn outer_arguments_cleared(lint: &Lint, lambda: Node, position: usize, kind: &Type) -> bool {
    let Some(list) = lambda.parent().filter(|list| list.kind() == "argument_list") else {
        return false;
    };
    let Some(call) = list
        .parent()
        .filter(|call| call.kind() == "method_invocation")
        .and_then(|call| lint.resolver.resolve_call(call))
    else {
        return false;
    };
    let formal = call.method.generic_parameters.get(call_arguments_before(list, lambda));
    let written = match formal {
        Some(Type::Class(interface, arguments)) => handed(lint, interface, position)
            .and_then(|at| arguments.get(at))
            .is_some_and(|argument| match argument {
                Type::Bounded(_, bound) => **bound == *kind,
                other => other == kind,
            }),
        _ => false,
    };
    written
        && !call.method.varargs
        && call.method.detail.outer_arguments.as_ref().is_some_and(|dropped| {
            dropped
                .iter()
                .all(|argument| !argument.mentions_variable() && !deprecated(lint, argument))
        })
}

/// Which type argument of a functional interface is the type of a parameter of its function: known only where the
/// interface extends nothing and declares that parameter as one of its own type variables.
fn handed(lint: &Lint, interface: &str, position: usize) -> Option<usize> {
    let info = lint.index.get(interface).filter(|info| info.interfaces.is_empty())?;
    let mut abstracts = info.methods.iter().filter(|method| method.is_abstract);
    let function = abstracts.next().filter(|_| abstracts.next().is_none())?;
    let Some(Type::Variable(name)) = function.generic_parameters.get(position) else {
        return None;
    };
    info.type_parameters
        .iter()
        .position(|(own, _)| own == name && !function.type_parameters.contains(name))
}

fn call_arguments_before(list: Node, argument: Node) -> usize {
    children(list)
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
        .take_while(|part| part.id() != argument.id())
        .count()
}

fn named(kind: &Type, visit: &mut dyn FnMut(&str)) {
    match kind {
        Type::Class(name, arguments) => {
            visit(name);
            for argument in arguments {
                named(argument, visit);
            }
        }
        Type::Array(part) | Type::Bounded(_, part) => named(part, visit),
        _ => {}
    }
}
