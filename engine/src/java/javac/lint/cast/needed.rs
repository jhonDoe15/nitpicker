//! Casts to a raw type that javac calls redundant although the code does not compile without them. The operand has the
//! raw type only while the cast is there: the branches of a `?:` or `switch` are checked one by one against the type
//! the place wants, and a call whose result javac infers can fit more than one overload. Only a cast the engine can
//! show to be needed counts: for any other, javac's answer stands.
use crate::engine::source::{children, parent};
use crate::java::javac::classes::diamond;
use crate::java::types::expr::{Call, call_arguments, switch_values, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// Where a cast stands: the type its place wants, and the call it is an argument of.
struct Place<'t> {
    wanted: Option<Type>,
    call: Option<(Node<'t>, Call, usize)>,
}

pub fn needed(resolver: &Resolver, cast: Node, value: Node, target: &Type) -> bool {
    let raw = matches!(target, Type::Class(name, given) if given.is_empty() && resolver.index.generic(name));
    if !raw {
        return false;
    }
    match value.kind() {
        "ternary_expression" | "switch_expression" => {
            let mut values = Vec::new();
            branches(value, &mut values);
            joined(resolver, value, target) == Joined::Raw && {
                let place = place(resolver, cast);
                values.iter().any(|branch| {
                    standalone(resolver, *branch)
                        && resolver
                            .type_of(*branch)
                            .is_some_and(|kind| place.refuses(resolver, &kind))
                })
            }
        }
        "method_invocation" => inferred_bound(resolver, value).is_some_and(|bound| {
            let place = place(resolver, cast);
            place.ambiguous(resolver, &bound) || place.passes_on(resolver)
        }),
        _ => false,
    }
}

/// What the values of a `?:` or `switch` make together, seen from the raw type a cast names.
#[derive(Clone, Copy, PartialEq)]
enum Joined {
    /// The raw type.
    Raw,
    /// A type below it, or `null`.
    Below,
    Other,
}

/// javac takes the first of two types of the same class, and the wider one of two others.
fn joined(resolver: &Resolver, value: Node, target: &Type) -> Joined {
    let parts: Vec<Node> = inner(value);
    if parts.is_empty() {
        return match resolver.type_of(value) {
            Some(kind) if kind == *target => Joined::Raw,
            Some(Type::Null) => Joined::Below,
            Some(kind @ Type::Class(..))
                if kind.name() != target.name() && resolver.index.is_subtype(&kind.name(), &target.name()) =>
            {
                Joined::Below
            }
            _ => Joined::Other,
        };
    }
    let mut all = parts
        .into_iter()
        .map(|part| (joined(resolver, unwrap(part), target), resolver.type_of(part)));
    let Some((first, _)) = all.next() else {
        return Joined::Other;
    };
    all.fold(first, |before, (next, kind)| match (before, next) {
        (Joined::Raw, Joined::Other) if kind.is_none_or(|kind| kind.name() != target.name()) => Joined::Other,
        (Joined::Raw, _) | (Joined::Below, Joined::Raw) => Joined::Raw,
        (Joined::Below, Joined::Below) => Joined::Below,
        _ => Joined::Other,
    })
}

/// The values a `?:` or `switch` chooses from; none for another expression.
fn inner<'t>(value: Node<'t>) -> Vec<Node<'t>> {
    match value.kind() {
        "ternary_expression" => ["consequence", "alternative"]
            .iter()
            .filter_map(|field| value.child_by_field_name(field))
            .collect(),
        "switch_expression" => switch_values(value),
        _ => Vec::new(),
    }
}

fn branches<'t>(value: Node<'t>, into: &mut Vec<Node<'t>>) {
    let parts = inner(value);
    if parts.is_empty() {
        into.push(value);
    }
    parts.into_iter().for_each(|part| branches(unwrap(part), into));
}

/// Whether a value has its type whatever its place wants.
fn standalone(resolver: &Resolver, value: Node) -> bool {
    match value.kind() {
        "object_creation_expression" => !diamond(resolver.file, value),
        "method_invocation" => resolver
            .resolve_call(value)
            .is_some_and(|call| call.method.type_parameters.is_empty()),
        "lambda_expression" | "method_reference" => false,
        _ => true,
    }
}

/// The bound of the type variable a call returns, when only the place of the call tells what it stands for.
fn inferred_bound(resolver: &Resolver, value: Node) -> Option<Type> {
    if value.kind() != "method_invocation" {
        return None;
    }
    let call = resolver.resolve_call(value)?;
    let Type::Variable(name) = &call.method.generic_returns else {
        return None;
    };
    let at = call.method.type_parameters.iter().position(|own| own == name)?;
    let decided = call
        .method
        .generic_parameters
        .iter()
        .any(|formal| mentions(formal, name));
    if decided {
        None
    } else {
        call.method.type_bounds.get(at).cloned()
    }
}

/// Whether a value is a generic call that takes a call whose result only its place decides: javac infers both together,
/// `requireNonNull(load())`.
pub fn around_inferred(resolver: &Resolver, value: Node) -> bool {
    infers(resolver, value)
        && call_arguments(value).into_iter().map(unwrap).any(|given| {
            (infers(resolver, given) && inferred_bound(resolver, given).is_some()) || around_inferred(resolver, given)
        })
}

/// Whether javac infers type arguments for a value: a generic call without written ones, or a `new` with a diamond.
fn infers(resolver: &Resolver, value: Node) -> bool {
    match value.kind() {
        "method_invocation" => {
            value.child_by_field_name("type_arguments").is_none()
                && resolver
                    .resolve_call(value)
                    .is_some_and(|call| !call.method.type_parameters.is_empty())
        }
        "object_creation_expression" => diamond(resolver.file, value),
        _ => false,
    }
}

fn mentions(kind: &Type, variable: &str) -> bool {
    kind.contains(&|part| matches!(part, Type::Variable(name) if name == variable))
}

impl Place<'_> {
    /// Whether the place does not take a type, by the type arguments it has as the class the place wants.
    fn refuses(&self, resolver: &Resolver, kind: &Type) -> bool {
        let Some(Type::Class(name, wanted)) = &self.wanted else {
            return false;
        };
        if matches!(kind, Type::Class(own, given) if given.is_empty() && resolver.index.generic(own)) {
            return false;
        }
        let given = resolver.index.declared_arguments_as(kind, name).unwrap_or_default();
        given.len() == wanted.len()
            && given
                .iter()
                .zip(wanted)
                .any(|(given, wanted)| self.outside(resolver, given, wanted))
    }

    /// Whether a type argument is not one the wanted argument allows.
    fn outside(&self, resolver: &Resolver, given: &Type, wanted: &Type) -> bool {
        let known = |kind: &Type| matches!(kind, Type::Class(name, _) if resolver.index.complete(name));
        let below = |one: &Type, other: &Type| resolver.index.is_subtype(&one.name(), &other.name());
        if !known(given) {
            return false;
        }
        match wanted {
            Type::Class(name, _) => known(wanted) && *name != given.name(),
            Type::Bounded(false, bound) => known(bound) && !below(given, bound),
            Type::Bounded(true, bound) => known(bound) && !below(bound, given),
            Type::Variable(name) => self.call.as_ref().is_some_and(|(outer, call, _)| {
                if outer.kind() == "object_creation_expression" && !diamond(resolver.file, *outer) {
                    return false;
                }
                let bound = call
                    .method
                    .type_parameters
                    .iter()
                    .position(|own| own == name)
                    .and_then(|at| call.method.type_bounds.get(at));
                bound.is_some_and(|bound| known(bound) && !below(given, bound))
            }),
            _ => false,
        }
    }

    /// Whether the call takes one argument and has two overloads for a value of any type below the bound, neither of
    /// which is the narrower one.
    fn ambiguous(&self, resolver: &Resolver, bound: &Type) -> bool {
        let Some((_, call, _)) = self
            .call
            .as_ref()
            .filter(|(_, call, _)| call.method.parameters.len() == 1)
        else {
            return false;
        };
        let Some(class) = resolver.index.get(&call.declaring) else {
            return false;
        };
        let related = |one: &Type, other: &Type| {
            resolver.index.is_subtype(&one.name(), &other.name())
                || resolver.index.is_subtype(&other.name(), &one.name())
        };
        let interface = |kind: &Type| resolver.index.get(&kind.name()).is_some_and(|info| info.is_interface);
        let formals: Vec<&Type> = class
            .methods
            .iter()
            .filter(|method| {
                method.name == call.method.name && !method.is_private && !method.varargs && method.parameters.len() == 1
            })
            .filter(|method| matches!(method.generic_parameters.first(), Some(Type::Class(..))))
            .map(|method| &method.parameters[0])
            .filter(|formal| related(formal, bound) || interface(formal) || interface(bound))
            .collect();
        formals.iter().any(|one| {
            formals
                .iter()
                .all(|other| one == other || !resolver.index.is_subtype(&one.name(), &other.name()))
                && formals.iter().any(|other| !related(one, other))
        })
    }

    /// Whether the cast is the one argument of a call that returns the type of that argument to a place that wants type
    /// arguments: javac then infers both calls together, and the bound of the inner one has none.
    fn passes_on(&self, resolver: &Resolver) -> bool {
        let Some((outer, call, 0)) = &self.call else {
            return false;
        };
        let returned =
            matches!(&call.method.generic_returns, Type::Variable(name) if call.method.type_parameters.contains(name));
        returned
            && call.method.generic_parameters.as_slice() == [call.method.generic_returns.clone()]
            && matches!(place(resolver, *outer).wanted, Some(Type::Class(_, given)) if !given.is_empty())
    }
}

fn place<'t>(resolver: &Resolver, cast: Node<'t>) -> Place<'t> {
    let nowhere = Place {
        wanted: None,
        call: None,
    };
    let mut inner = cast;
    let Some(mut holder) = parent(cast) else { return nowhere };
    while holder.kind() == "parenthesized_expression"
        || (holder.kind() == "ternary_expression" && holder.child_by_field_name("condition") != Some(inner))
    {
        inner = holder;
        let Some(around) = parent(holder) else { return nowhere };
        holder = around;
    }
    let wanted = match holder.kind() {
        "variable_declarator" if inferred(resolver, holder) => None,
        "variable_declarator" => {
            parent(holder).and_then(|declaration| resolver.generic_declared_type(declaration, Some(holder)))
        }
        "assignment_expression" | "return_statement" => resolver.target(inner, true),
        "argument_list" => return argument(resolver, holder, inner).unwrap_or(nowhere),
        _ => None,
    };
    Place { wanted, call: None }
}

fn inferred(resolver: &Resolver, declarator: Node) -> bool {
    let written = parent(declarator).and_then(|declaration| declaration.child_by_field_name("type"));
    written.is_some_and(|written| resolver.inferred_local(resolver.file.text_of(written)))
}

/// The place of an argument, with the parameter it goes to as the method declares it.
fn argument<'t>(resolver: &Resolver, list: Node<'t>, argument: Node) -> Option<Place<'t>> {
    let outer = parent(list)?;
    let position = call_arguments(outer).iter().position(|given| *given == argument)?;
    let call = match outer.kind() {
        "method_invocation" => resolver.resolve_call(outer)?,
        "object_creation_expression" if !children(outer).iter().any(|part| part.kind() == "class_body") => {
            resolver.resolve_constructor(outer)?
        }
        _ => return None,
    };
    let wanted = call.method.generic_parameters.get(position).cloned();
    Some(Place {
        wanted,
        call: Some((outer, call, position)),
    })
}
