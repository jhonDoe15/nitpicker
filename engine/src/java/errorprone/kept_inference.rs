//! javac's inference of a generic method's type arguments where a receiver or an argument holds a wildcard, for the
//! wildcard-keeping walk. Each argument's type is captured: a wildcard argument stands for a fresh captured variable,
//! kept as the wildcard itself and told apart from others by the argument it came from. A type variable takes what its
//! equality bounds give, else the least upper bound of its lower bounds: one captured variable stays captured, two
//! different ones with the same bound give that bound. An argument whose own type is a captured variable, passed
//! for a bare type variable, gives that variable the bound instead (javac infers no captured type then: checked
//! against Error Prone 2.50.0 on `Optional.of(list.get(0))` and friends); a captured variable met inside a type
//! argument, or returned by a lambda, stays captured. Nested generic calls join the same system; implicitly typed
//! lambdas and `Type::method` references give their results. Anything else leaves the walk unsure.
use super::kept_wildcards::{Walk, has_wildcard, member_map};
use crate::engine::source::named_children;
use crate::java::types::expr::{Call, Receiver};
use crate::java::types::model::Type;
use std::collections::HashMap;
use tree_sitter::Node;

/// The bounds gathered for one inference variable; each bound with the argument it came from.
#[derive(Default)]
struct Bounds {
    equal: Vec<(Type, usize)>,
    lower: Vec<(Type, usize)>,
}

#[derive(Default)]
pub(super) struct System {
    vars: HashMap<String, Bounds>,
    fresh: u32,
    places: usize,
    failed: bool,
}

fn is_var(kind: &Type) -> bool {
    matches!(kind, Type::Variable(name) if name.contains('#'))
}

fn mentions_var(kind: &Type) -> bool {
    match kind {
        Type::Variable(name) => name.contains('#'),
        Type::Class(_, given) => given.iter().any(mentions_var),
        Type::Array(element) | Type::Bounded(_, element) => mentions_var(element),
        _ => false,
    }
}

/// Holds a capture of `?` or `? super X`: its bound is the declared one, which the kept types do not carry.
fn open_capture(kind: &Type) -> bool {
    match kind {
        Type::Wildcard | Type::Bounded(true, _) => true,
        Type::Variable(name) => name == super::kept_wildcards::CAPTURED,
        Type::Class(_, given) => given.iter().any(open_capture),
        Type::Array(element) | Type::Bounded(false, element) => open_capture(element),
        _ => false,
    }
}

fn captured(kind: &Type) -> bool {
    matches!(kind, Type::Wildcard | Type::Bounded(..))
}

/// Holds a captured variable: the same type from two arguments is two different types then.
fn wild(kind: &Type) -> bool {
    captured(kind) || has_wildcard(kind)
}

impl System {
    fn fail(&mut self) {
        self.failed = true;
    }

    fn bound(&mut self, var: &Type, kind: Type, from: usize, equal: bool) {
        let Type::Variable(name) = var else { return };
        let kind = if let Type::Primitive(_) = kind {
            kind.boxed()
        } else {
            kind
        };
        let bounds = self.vars.entry(name.clone()).or_default();
        if equal {
            bounds.equal.push((kind, from))
        } else {
            bounds.lower.push((kind, from))
        }
    }

    /// `sub` is compatible with `sup` in a method invocation. An upper bound on a variable is left out: a variable
    /// with no other bound stays unsolved, and the walk unsure.
    fn below(&mut self, walk: &Walk, sub: &Type, sup: &Type, from: usize) {
        match (sub, sup) {
            (_, Type::Bounded(false, bound)) => self.below(walk, sub, bound, from),
            (Type::Null, _) => {}
            (_, var) if is_var(var) => self.bound(var, sub.clone(), from, false),
            (var, _) if is_var(var) => {
                if mentions_var(sup) {
                    self.fail();
                }
            }
            (Type::Bounded(false, bound), _) => self.below(walk, bound, sup, from),
            (Type::Array(element), Type::Array(formal)) => self.below(walk, element, formal, from),
            (Type::Class(..), Type::Class(formal, given))
                if !given.is_empty() && (mentions_var(sup) || mentions_var(sub)) =>
            {
                let index = walk.context.resolver.index;
                match index.arguments_as(sub, formal).filter(|args| args.len() == given.len()) {
                    Some(args) => {
                        for (arg, formal) in args.iter().zip(given) {
                            self.contained(walk, arg, formal, from);
                        }
                    }
                    None => self.fail(),
                }
            }
            _ if mentions_var(sub) || mentions_var(sup) => self.fail(),
            _ => {}
        }
    }

    /// The type argument `arg` is contained by the formal type argument `formal`. A wildcard in `arg` is a captured
    /// variable: `? extends B` one below `B`, `? super B` one above `B`.
    fn contained(&mut self, walk: &Walk, arg: &Type, formal: &Type, from: usize) {
        match (arg, formal) {
            (_, Type::Wildcard) => {}
            (Type::Bounded(false, given), Type::Bounded(false, bound)) => {
                if is_var(bound) {
                    self.bound(bound, arg.clone(), from, false)
                } else {
                    self.below(walk, given, bound, from)
                }
            }
            (Type::Bounded(true, given), Type::Bounded(true, bound)) => self.below(walk, bound, given, from),
            (plain, Type::Bounded(false, bound)) if !captured(plain) => self.below(walk, plain, bound, from),
            (plain, Type::Bounded(true, bound)) if !captured(plain) => self.below(walk, bound, plain, from),
            (_, Type::Bounded(..)) => {
                if mentions_var(formal) {
                    self.fail();
                }
            }
            _ => self.equal(arg, formal, from),
        }
    }

    fn equal(&mut self, one: &Type, other: &Type, from: usize) {
        match (one, other) {
            (_, var) if is_var(var) => self.bound(var, one.clone(), from, true),
            (var, _) if is_var(var) => self.bound(var, other.clone(), from, true),
            (Type::Class(a, given), Type::Class(b, formal)) if a == b && given.len() == formal.len() => {
                for (arg, formal) in given.iter().zip(formal) {
                    self.equal(arg, formal, from);
                }
            }
            (Type::Bounded(a, given), Type::Bounded(b, formal)) if a == b => self.equal(given, formal, from),
            (Type::Array(given), Type::Array(formal)) => self.equal(given, formal, from),
            _ if mentions_var(one) || mentions_var(other) => self.fail(),
            _ => {}
        }
    }

    /// The variables with a proper answer, each worked out once the variables its bounds name have theirs.
    fn solve(&mut self, walk: &Walk) -> HashMap<String, Type> {
        let mut solved: HashMap<String, Type> = HashMap::new();
        loop {
            let mut progress = false;
            for (name, bounds) in &self.vars {
                if solved.contains_key(name) {
                    continue;
                }
                let proper = |list: &Vec<(Type, usize)>| -> Option<Vec<(Type, usize)>> {
                    list.iter()
                        .map(|(kind, from)| {
                            Some((kind.substitute(&solved), *from)).filter(|(kind, _)| !mentions_var(kind))
                        })
                        .collect()
                };
                let (Some(equal), Some(lower)) = (proper(&bounds.equal), proper(&bounds.lower)) else {
                    continue;
                };
                let answer = if equal.is_empty() {
                    least_upper(walk, &lower)
                } else {
                    same(&equal)
                };
                match answer {
                    Some(answer) => {
                        solved.insert(name.clone(), answer);
                        progress = true;
                    }
                    None if !equal.is_empty() || !lower.is_empty() => self.failed = true,
                    None => {}
                }
            }
            if !progress || self.failed {
                return solved;
            }
        }
    }
}

/// The one type all equality bounds name; two captured variables are the same only when they come from the same place.
fn same(bounds: &[(Type, usize)]) -> Option<Type> {
    let (first, from) = bounds.first()?;
    bounds
        .iter()
        .all(|(kind, other)| kind == first && (other == from || !wild(kind)))
        .then(|| first.clone())
}

/// javac's lub of the lower bounds: one type stays itself; otherwise each captured variable stands for its bound, and
/// the result is the one class every bound is a subtype of, when that class has no type arguments.
fn least_upper(walk: &Walk, bounds: &[(Type, usize)]) -> Option<Type> {
    let mut distinct: Vec<&(Type, usize)> = Vec::new();
    for bound in bounds {
        let seen = distinct
            .iter()
            .any(|(kind, from)| *kind == bound.0 && (*from == bound.1 || !wild(kind)));
        let twice = distinct
            .iter()
            .any(|(kind, from)| *from == bound.1 && captured(kind) && captured(&bound.0) && *kind != bound.0);
        if twice {
            return None;
        }
        if !seen {
            distinct.push(bound);
        }
    }
    if let [(only, _)] = distinct.as_slice() {
        return Some(only.clone());
    }
    if let Some(generic) = same_class(walk, &distinct) {
        return generic;
    }
    let uppers: Option<Vec<Type>> = distinct
        .iter()
        .map(|(kind, _)| match kind {
            Type::Bounded(false, bound) => Some(bound.as_ref().clone()),
            Type::Wildcard | Type::Bounded(true, _) => None,
            other => Some(other.clone()),
        })
        .collect();
    let uppers = uppers?;
    if uppers.iter().any(|kind| has_wildcard(kind) || kind.mentions_variable()) {
        return None;
    }
    if uppers.iter().all(|kind| *kind == uppers[0]) {
        return Some(uppers[0].clone());
    }
    let index = walk.context.resolver.index;
    let plain = |kind: &Type| matches!(kind, Type::Class(name, given) if given.is_empty() && !index.generic(name));
    if !uppers.iter().all(plain) {
        return None;
    }
    uppers
        .iter()
        .find(|top| uppers.iter().all(|kind| index.is_subtype(&kind.name(), &top.name())))
        .cloned()
}

/// The values a lambda's block body returns, leaving out those of lambdas and classes inside it.
fn returns_of<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    for child in named_children(node) {
        match child.kind() {
            "lambda_expression" | "class_body" => {}
            "return_statement" => found.extend(child.named_child(0).filter(|value| !value.kind().ends_with("comment"))),
            _ => returns_of(child, found),
        }
    }
}

/// lub of parameterizations of one class: each type argument the same in all stays, others become `? extends` their
/// lub. `None` when the types are not all of one generic class; `Some(None)` when the lub is not one the walk keeps.
fn same_class(walk: &Walk, bounds: &[&(Type, usize)]) -> Option<Option<Type>> {
    let Some((Type::Class(name, first), _)) = bounds.first() else {
        return None;
    };
    let all = bounds
        .iter()
        .all(|(kind, _)| matches!(kind, Type::Class(other, given) if other == name && given.len() == first.len()));
    if !all || first.is_empty() {
        return None;
    }
    let mut arguments = Vec::new();
    for at in 0..first.len() {
        let column: Vec<(Type, usize)> = bounds
            .iter()
            .map(|(kind, from)| match kind {
                Type::Class(_, given) => (given[at].clone(), *from),
                _ => (Type::Null, *from),
            })
            .collect();
        if column.iter().all(|(kind, _)| *kind == column[0].0 && !wild(kind)) {
            arguments.push(column[0].0.clone());
            continue;
        }
        match least_upper(walk, &column) {
            Some(top) if !wild(&top) => arguments.push(Type::Bounded(false, Box::new(top))),
            _ => return Some(None),
        }
    }
    Some(Some(Type::Class(name.clone(), arguments)))
}

fn implicit_lambda(argument: Node) -> bool {
    argument.kind() == "lambda_expression"
        && argument
            .child_by_field_name("parameters")
            .is_some_and(|list| list.kind() == "identifier" || list.kind() == "inferred_parameters")
}

impl<'t> Walk<'_, 't> {
    /// The method's type variables javac infers at this call, keyed by their declared names; those the engine cannot
    /// work out are missing. With `bodies` off, lambdas give nothing: what their parameters take comes from the rest.
    pub(super) fn solve_call(
        &self,
        call: Node,
        resolved: &Call,
        receiver: Option<&Type>,
        bodies: bool,
    ) -> Option<HashMap<String, Type>> {
        let mut system = System::default();
        let (renamed, _) = self.gather(call, resolved, receiver, &mut system, bodies)?;
        let solved = system.solve(self);
        if system.failed {
            return self.doubt_map();
        }
        Some(
            renamed
                .into_iter()
                .filter_map(|(name, var)| Some((name, solved.get(&var)?.clone())))
                .collect(),
        )
    }

    fn doubt_map(&self) -> Option<HashMap<String, Type>> {
        self.unsure.set(true);
        None
    }

    /// Adds a call's bounds to the system; gives its type variables' fresh names and its result type in them.
    fn gather(
        &self,
        call: Node,
        resolved: &Call,
        receiver: Option<&Type>,
        system: &mut System,
        bodies: bool,
    ) -> Option<(Vec<(String, String)>, Type)> {
        let context = self.context;
        let method = &resolved.method;
        let declaring = context.resolver.index.get(&resolved.declaring)?;
        if receiver.is_some_and(open_capture) {
            return self.doubt_gather();
        }
        system.fresh += 1;
        let renamed: Vec<(String, String)> = method
            .type_parameters
            .iter()
            .map(|name| (name.clone(), format!("{name}#{}", system.fresh)))
            .collect();
        let fresh: HashMap<String, Type> = renamed
            .iter()
            .map(|(name, var)| (name.clone(), Type::Variable(var.clone())))
            .collect();
        let map = receiver
            .map(|receiver| member_map(context, receiver, &resolved.declaring))
            .unwrap_or_default();
        let place = |kind: &Type| kind.substitute(&fresh).substitute(&map);
        let mut formals: Vec<Type> = declaring
            .bounded_formals(&method.name, &method.parameters)
            .unwrap_or(&method.generic_parameters)
            .iter()
            .map(place)
            .collect();
        let returns = place(
            declaring
                .bounded_member(&method.name, Some(&method.parameters))
                .unwrap_or(&method.generic_returns),
        );
        let arguments = call
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        if method.varargs && self.spread(&arguments, formals.len())? {
            let Some(Type::Array(element)) = formals.pop() else {
                return self.doubt_gather();
            };
            formals.resize(arguments.len(), *element);
        }
        if arguments.len() != formals.len() {
            return self.doubt_gather();
        }
        if let Some(list) = call.child_by_field_name("type_arguments") {
            let written: Option<Vec<Type>> = named_children(list)
                .into_iter()
                .map(|kind| context.resolver.wildcards().type_node(kind))
                .collect();
            match written.filter(|written| written.len() == renamed.len()) {
                Some(written) => {
                    for ((_, var), kind) in renamed.iter().zip(written) {
                        system.bound(&Type::Variable(var.clone()), kind, 0, true);
                    }
                }
                None => return self.doubt_gather(),
            }
        }
        let mut later = Vec::new();
        for (argument, formal) in arguments.iter().zip(&formals) {
            system.places += 1;
            let from = system.places;
            match crate::java::types::expr::unwrap(*argument).kind() {
                "lambda_expression" | "method_reference" => {
                    later.push((crate::java::types::expr::unwrap(*argument), formal, from))
                }
                "ternary_expression" | "switch_expression" => return self.doubt_gather(),
                _ => {
                    let given = match self.nested(*argument) {
                        Some(nested) => {
                            let receiver = self
                                .receiver_of(*argument, nested.method.is_static, &nested.declaring)
                                .ok()?;
                            self.gather(*argument, &nested, receiver.as_ref(), system, bodies)?.1
                        }
                        None => match self.kept_argument(*argument)? {
                            Type::Bounded(false, bound) if is_var(formal) => *bound,
                            given => given,
                        },
                    };
                    system.below(self, &given, formal, from);
                }
            }
        }
        if bodies {
            for (argument, formal, from) in later {
                let solved = system.solve(self);
                let formal = formal.substitute(&solved);
                if let Some(result) = self.function_result(argument, &formal)? {
                    let given = self.body_type(argument, &formal)?;
                    system.below(self, &given, &result, from);
                }
            }
        }
        Some((renamed, returns))
    }

    /// Whether a varargs method takes its trailing arguments one by one: javac passes the last argument as the array
    /// itself only when there is one argument per parameter and that one is an array or `null`.
    fn spread(&self, arguments: &[Node], count: usize) -> Option<bool> {
        let Some(last) = arguments.last().filter(|_| arguments.len() == count) else {
            return Some(true);
        };
        if matches!(
            crate::java::types::expr::unwrap(*last).kind(),
            "lambda_expression" | "method_reference"
        ) {
            return Some(true);
        }
        match self.kept_argument(*last)? {
            Type::Array(_) | Type::Null => Some(false),
            Type::Class(..) | Type::Primitive(_) | Type::Bounded(false, _) => Some(true),
            _ => {
                self.unsure.set(true);
                None
            }
        }
    }

    fn doubt_gather(&self) -> Option<(Vec<(String, String)>, Type)> {
        self.unsure.set(true);
        None
    }

    /// The kept type of an argument or a returned value; unsure for a capture of `?` or `? super`, whose inference
    /// the walk does not model.
    fn kept_argument(&self, argument: Node) -> Option<Type> {
        let kept = self.kept(argument).filter(|kind| !open_capture(kind));
        if kept.is_none() {
            self.unsure.set(true);
        }
        kept
    }

    /// A generic call as an argument whose result names its own type variables: its inference joins the outer one.
    pub(super) fn nested(&self, argument: Node) -> Option<Call> {
        let argument = crate::java::types::expr::unwrap(argument);
        if argument.kind() != "method_invocation" || argument.child_by_field_name("type_arguments").is_some() {
            return None;
        }
        let resolved = self.context.resolver.resolve_call(argument)?;
        let method = &resolved.method;
        method
            .type_parameters
            .iter()
            .any(|name| super::kept_wildcards::mentions(&method.generic_returns, name))
            .then_some(resolved)
    }

    /// The result type a lambda or method reference has to fit, when it still names an inference variable; `Some(None)`
    /// when it names none.
    fn function_result(&self, argument: Node, formal: &Type) -> Option<Option<Type>> {
        let index = self.context.resolver.index;
        let Some((functional, function)) = index.functional_method(&formal.name()) else {
            return self.doubt_gather().map(|_| None);
        };
        let result = function
            .generic_returns
            .substitute(&member_map(self.context, formal, &functional.name));
        if !mentions_var(&result) {
            return Some(None);
        }
        let parameters = function
            .generic_parameters
            .iter()
            .map(|kind| kind.substitute(&member_map(self.context, formal, &functional.name)));
        if parameters.into_iter().any(|kind| mentions_var(&kind))
            || (argument.kind() == "lambda_expression" && !implicit_lambda(argument))
        {
            return self.doubt_gather().map(|_| None);
        }
        Some(Some(result))
    }

    /// What an expression lambda's body or a `Type::method` reference gives back.
    fn body_type(&self, argument: Node, formal: &Type) -> Option<Type> {
        let context = self.context;
        if argument.kind() == "lambda_expression" {
            let body = argument.child_by_field_name("body")?;
            if body.kind() != "block" {
                return self.kept_argument(body);
            }
            let mut found = Vec::new();
            returns_of(body, &mut found);
            let given: Option<Vec<Type>> = found.into_iter().map(|value| self.kept_argument(value)).collect();
            return match given?.as_slice() {
                [one] => Some(one.clone()),
                _ => self.doubt(),
            };
        }
        let object = argument.named_child(0)?;
        let name = argument
            .named_child(1)
            .map(|name| context.text(name))
            .filter(|name| *name != "new");
        let (Some(Receiver::Static(owner)), Some(name)) = (context.resolver.receiver(object), name) else {
            return self.doubt();
        };
        let index = context.resolver.index;
        let (functional, function) = index.functional_method(&formal.name())?;
        let first = function
            .generic_parameters
            .first()?
            .substitute(&member_map(context, formal, &functional.name));
        let candidates = index.methods(&owner, name);
        let statics = candidates.iter().any(|(_, method)| method.is_static);
        let found = candidates
            .iter()
            .find(|(_, method)| !method.is_static && method.parameters.is_empty());
        let (Some((declaring, method)), false, 1) = (found, statics, function.generic_parameters.len()) else {
            return self.doubt();
        };
        if !method.type_parameters.is_empty() || mentions_var(&first) {
            return self.doubt();
        }
        if open_capture(&first) && !matches!(&first, Type::Bounded(true, bound) if !open_capture(bound)) {
            return self.doubt();
        }
        let receiver = match first {
            Type::Bounded(_, bound) => *bound,
            Type::Class(..) => first,
            _ => return self.doubt(),
        };
        let declared = declaring
            .bounded_member(&method.name, Some(&method.parameters))
            .unwrap_or(&method.generic_returns);
        Some(declared.substitute(&member_map(context, &receiver, &declaring.name)))
    }

    /// A conditional standing alone, as a receiver: javac's lub of the two branches. Type arguments that differ become
    /// `? extends` their lub, captured variables standing for their bounds.
    pub(super) fn conditional(&self, conditional: Node) -> Option<Type> {
        let one = self.kept(conditional.child_by_field_name("consequence")?)?;
        let other = self.kept(conditional.child_by_field_name("alternative")?)?;
        match (&one, &other) {
            _ if one == other && !wild(&one) => Some(one),
            (Type::Null, Type::Class(..)) => Some(other),
            (Type::Class(..), Type::Null) => Some(one),
            (Type::Class(..), Type::Class(..)) => match same_class(self, &[&(one.clone(), 0), &(other.clone(), 1)]) {
                Some(Some(top)) => Some(top),
                _ => self.doubt(),
            },
            _ => self.doubt(),
        }
    }
}
