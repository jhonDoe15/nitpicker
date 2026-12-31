//! The type variables a call fills, from its receiver, its arguments and the type its context asks for.
use super::{Call, FUNCTIONS, Guard, call_arguments, unwrap};
use crate::engine::source::named_children;
use crate::java::fields::Fields;
use crate::java::javac::classes::diamond;
use crate::java::types::model::{Bindings, Method, OBJECT, Type, flag, mentions};
use crate::java::types::scope::{Resolver, enclosing_types};
use tree_sitter::Node;

mod formals;
mod functions;
pub mod solve;

/// A call whose type variables are being inferred.
struct Inference<'c, 't> {
    resolved: &'c Call,
    call: Node<'t>,
    arguments: Vec<Node<'t>>,
    /// The type variables of the receiver and of the classes around it.
    outer: Bindings,
    inferred: Bindings,
    /// Variables that an argument not understood here could still decide: these never fall back to their bound.
    pending: Vec<String>,
    /// The results of lambdas and method references are read too.
    functions: bool,
    nested: bool,
}

fn is_object(kind: &Type) -> bool {
    matches!(kind, Type::Class(name, _) if name == OBJECT)
}

/// Takes over what is not known yet.
fn add_missing(map: &mut Bindings, more: Bindings) {
    for (name, kind) in more {
        map.entry(name).or_insert(kind);
    }
}

impl<'c> Inference<'c, '_> {
    fn method(&self) -> &'c Method {
        &self.resolved.method
    }

    /// The generic type of the parameter an argument is for.
    fn formal(&self, position: usize) -> Option<&'c Type> {
        let method = self.method();
        let last = method.generic_parameters.len().checked_sub(1)?;
        match method.generic_parameters.get(position.min(last))? {
            Type::Array(element) if method.varargs && position >= last && self.arguments.len() != last + 1 => {
                Some(element)
            }
            other => Some(other),
        }
    }

    fn wait_for(&mut self, kind: &Type) {
        let variables = self.method().type_parameters.iter();
        self.pending
            .extend(variables.filter(|name| mentions(kind, name)).cloned());
    }

    /// Whether a variable is undecided or only `Object`, which an argument whose own type waits for its context can
    /// leave: the context then knows better.
    fn is_loose(&self) -> bool {
        self.inferred.len() < self.method().type_parameters.len() || self.inferred.values().any(is_object)
    }

    fn finish(mut self) -> Bindings {
        let method = self.method();
        for (name, bound) in method.type_parameters.iter().zip(&method.type_bounds) {
            if !self.pending.contains(name) {
                self.inferred.entry(name.clone()).or_insert_with(|| bound.clone());
            }
        }
        self.outer.extend(self.inferred);
        self.outer
    }
}

impl Resolver<'_> {
    pub(super) fn fill_map(&self, resolved: &Call, call: Node, functions: bool, nested: bool) -> Bindings {
        let method = &resolved.method;
        let mut outer = self.member_map(&resolved.receiver, &resolved.declaring);
        let around = self.outer_map(call, &resolved.declaring).into_iter();
        outer.extend(around.filter(|(name, _)| !method.type_parameters.contains(name)));
        if method.type_parameters.is_empty() {
            return outer;
        }
        outer.retain(|name, _| !method.type_parameters.contains(name));
        let mut inference = Inference {
            resolved,
            call,
            arguments: call_arguments(call).into_iter().map(unwrap).collect(),
            outer,
            inferred: self.given_types(method, call),
            pending: Vec::new(),
            functions,
            nested,
        };
        self.infer_from_values(&mut inference);
        self.infer_from_functions(&mut inference);
        if inference.is_loose() && self.claim(call) {
            self.infer_from_context(&mut inference);
            self.busy.borrow_mut().remove(&call.id());
        }
        let mut filled = inference.finish();
        self.chain_self_type(resolved, call, &mut filled);
        filled
    }

    /// `<T extends B> T` in a class `C<B extends C<B>>`, called on a `C<?>` and only to call on what it returns: `T` is
    /// then some `C<?>`. The index reads that bound as `Object`, and any other receiver or use can tell javac more.
    fn chain_self_type(&self, resolved: &Call, call: Node, filled: &mut Bindings) {
        let method = &resolved.method;
        let Type::Variable(name) = &method.generic_returns else {
            return;
        };
        let chained = call
            .parent()
            .is_some_and(|holder| holder.kind() == "method_invocation" && holder.field("object") == Some(call));
        let own_class = matches!(&method.returns, Type::Class(erased, _) if *erased == resolved.declaring);
        if method.detail.linked_bounds
            && chained
            && own_class
            && filled.get(name).is_some_and(is_object)
            && self.self_typed(&resolved.declaring)
            && self.written_wild(call, &resolved.declaring)
        {
            filled.insert(name.clone(), resolved.receiver.clone());
        }
    }

    /// Whether the class has one type parameter, and its only bound is the class itself.
    fn self_typed(&self, class: &str) -> bool {
        self.index.get(class).is_some_and(
            |info| matches!(info.type_parameters.as_slice(), [(_, Type::Class(bound, _))] if bound == class),
        )
    }

    /// Whether the chain a call is made on starts at a method declared to return `C<?>`, and only goes on through
    /// members of `C` that return the same type. A `?` filled in from a bound tells javac more than the engine keeps.
    fn written_wild(&self, call: Node, class: &str) -> bool {
        let mut object = call.field("object");
        while let Some(inner) = object.filter(|inner| inner.kind() == "method_invocation") {
            let Some(made) = self.resolve_call(inner) else {
                return false;
            };
            match &made.method.generic_returns {
                Type::Class(name, given) => return name == class && given.as_slice() == [Type::Wildcard],
                Type::Variable(_) if made.declaring == class => object = inner.field("object"),
                _ => return false,
            }
        }
        false
    }

    fn given_types(&self, method: &Method, call: Node) -> Bindings {
        let given = call.field("type_arguments").map_or_default(named_children);
        let named = method.type_parameters.iter().zip(given);
        named
            .filter_map(|(name, written)| Some((name.clone(), self.type_node(written)?)))
            .collect()
    }

    /// Reads the arguments that are not lambdas or method references.
    fn infer_from_values(&self, inference: &mut Inference) {
        let variables = &inference.method().type_parameters;
        let mut open = Bindings::default();
        for (position, argument) in inference.arguments.clone().into_iter().enumerate() {
            let Some(pattern) = inference.formal(position) else {
                continue;
            };
            if FUNCTIONS.contains(&argument.kind()) {
                continue;
            }
            let Some(actual) = self.argument_type(inference, argument) else {
                inference.wait_for(pattern);
                continue;
            };
            // A captured wildcard gives its upper bound, never the bound of a `? super`.
            let actual = self.plain(actual);
            let is_last = position + 1 == inference.arguments.len();
            let pattern = match pattern {
                Type::Array(element) if inference.method().varargs && is_last && !matches!(actual, Type::Array(_)) => {
                    element
                }
                other => other,
            };
            let is_open = argument.kind() == "object_creation_expression" && diamond(self.file, argument);
            let pattern = pattern.substitute(&inference.outer);
            let into = if is_open { &mut open } else { &mut inference.inferred };
            self.unify(&pattern, &actual, variables, into);
        }
        add_missing(&mut inference.inferred, open);
    }

    fn argument_type(&self, inference: &Inference, argument: Node) -> Option<Type> {
        if self.is_busy(argument) {
            return None;
        }
        // A compiler-made constructor can name the anonymous class of an argument.
        let is_constructor = inference.method().name == "<init>";
        let anonymous = is_constructor.then(|| self.anonymous_class(argument)).flatten();
        anonymous.or_else(|| {
            if inference.nested {
                self.settled(argument, Guard::Mapped(inference.call.id()))
            } else {
                self.type_of(argument)
            }
        })
    }

    /// Reads the type the context of the call asks for.
    fn infer_from_context(&self, inference: &mut Inference) -> Option<()> {
        let wanted = self.target(inference.call, true)?;
        let method = inference.method();
        let made = self.made_type(inference, &wanted);
        let mut wider = Bindings::default();
        self.unify(&made, &wanted, &method.type_parameters, &mut wider);
        for (name, kind) in wider {
            let place = method.type_parameters.iter().position(|known| *known == name);
            let bound = place.and_then(|at| method.type_bounds.get(at));
            let is_better = |known: &Type| is_object(known) && matches!(kind, Type::Class(..));
            if bound.is_none_or(|bound| self.assignable(&kind, bound, true))
                && inference.inferred.get(&name).is_none_or(is_better)
            {
                inference.inferred.insert(name, kind);
            }
        }
        Some(())
    }

    /// The type the call gives, seen as the class that is wanted.
    fn made_type(&self, inference: &Inference, wanted: &Type) -> Type {
        let made = match self.index.get(&inference.resolved.declaring) {
            Some(info) if inference.method().name == "<init>" => {
                let own = info.type_parameters.iter();
                let own = own.map(|(name, _)| Type::Variable(name.clone())).collect();
                Type::Class(info.name.clone(), own)
            }
            _ => inference.method().generic_returns.substitute(&inference.outer),
        };
        let seen = match (&made, wanted) {
            (Type::Class(from, _), Type::Class(to, _)) if from != to => {
                let parts = self.index.arguments_as(&made, to);
                parts.map(|parts| Type::Class(to.clone(), parts))
            }
            _ => None,
        };
        seen.unwrap_or(made)
    }

    /// What the type parameters of the classes around an inner class stand for at a place in the file: a class
    /// there that extends the outer class sees the inner class with the type arguments it gives to the outer one,
    /// `Base<String>.Inner` for `Inner` written in a class that extends `Base<String>`.
    fn outer_map(&self, at: Node, declaring: &str) -> Bindings {
        let mut map = Bindings::default();
        let mut hidden: Vec<String> = Vec::new();
        let mut inner = declaring;
        while let Some((outer, _)) = inner.rsplit_once('.') {
            let Some(info) = self.index.get(inner) else { break };
            if info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0 {
                break;
            }
            hidden.extend(info.type_parameters.iter().map(|(name, _)| name.clone()));
            let mut around = self.map_around(at, outer);
            around.retain(|name, kind| !hidden.contains(name) && !kind.mentions_variable());
            add_missing(&mut map, around);
            inner = outer;
        }
        map
    }

    /// The type variables of `outer` in the class around `at` that extends it.
    fn map_around(&self, at: Node, outer: &str) -> Bindings {
        if !self.index.generic(outer) {
            return Bindings::default();
        }
        enclosing_types(self.scope, at)
            .into_iter()
            .find(|own| own != outer && self.index.is_subtype(own, outer))
            .map_or_default(|own| self.member_map(&self.own_type(&own), outer))
    }
}
