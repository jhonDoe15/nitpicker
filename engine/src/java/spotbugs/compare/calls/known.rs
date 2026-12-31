//! The type arguments SpotBugs follows with a value rather than with the variable that holds it: `List list = names()`
//! still holds strings. They come from a call, a field or a parameter declared with them, stay through a cast that
//! javac leaves out, and win over those the variable is declared with. Where values meet they stay when both agree or
//! one is `null`. A cast that javac writes, also the one around a generic result, loses them.
//!
//! Measured on SpotBugs 4.9.8 (labs in `tests/fixtures/spotbugs/unrelated_contains_raw*`).
use super::super::generics::MAPS;
use super::super::values::{Value, Walk};
use crate::java::spotbugs::Context;
use crate::java::types::expr::{Binding, Call, unwrap};
use crate::java::types::model::{OBJECT, Type};
use std::rc::Rc;
use tree_sitter::Node;

/// What is known of the type arguments of a value.
#[derive(Clone, Default, PartialEq)]
pub enum Known {
    #[default]
    Nothing,
    /// The value is `null`, or a variable was not set yet.
    Null,
    Typed(Rc<Type>),
}

impl Known {
    /// What is known where two values meet.
    pub fn met(self, other: Self) -> Self {
        match (self, other) {
            (Self::Null, other) => other,
            (one, Self::Null) => one,
            (one, other) if one == other => one,
            _ => Self::Nothing,
        }
    }

    fn of(kind: Option<Type>) -> Self {
        match kind {
            Some(Type::Class(name, arguments)) if !arguments.is_empty() => {
                Self::Typed(Rc::new(Type::Class(name, arguments)))
            }
            _ => Self::Nothing,
        }
    }
}

/// Whether type arguments name no type variable and no bare `?`.
fn settled(arguments: &[Type]) -> bool {
    !arguments
        .iter()
        .any(|argument| matches!(argument, Type::Variable(_) | Type::Wildcard))
}

fn is_object(kind: &Type) -> bool {
    matches!(kind, Type::Class(name, _) if name == OBJECT)
}

/// The type a collection hands out for a type argument.
fn handed(argument: &Type) -> Option<Type> {
    match argument {
        Type::Class(..) | Type::Array(_) => Some(argument.clone()),
        Type::Bounded(false, bound) => handed(bound),
        _ => None,
    }
}

/// Whether a variable of a type may hold type arguments the type does not name.
pub fn open(context: &Context, declared: Option<&Type>) -> bool {
    match declared {
        Some(Type::Class(name, arguments)) if arguments.is_empty() => {
            name == OBJECT
                || context
                    .resolver
                    .index
                    .get(name)
                    .is_some_and(|info| !info.type_parameters.is_empty())
        }
        _ => false,
    }
}

impl<'a> Walk<'_, 'a> {
    /// What is known of the value of an expression stored in a variable of a type.
    pub fn known(&self, node: Node<'a>, value: &Value, target: Option<&Type>) -> Known {
        let node = unwrap(node);
        if self.recast(node, target) {
            return Known::Nothing;
        }
        self.known_of(node, value.1.as_ref())
    }

    fn known_of(&self, node: Node<'a>, kind: Option<&Type>) -> Known {
        let part = |name: &str| node.child_by_field_name(name).map(unwrap);
        match node.kind() {
            "null_literal" => Known::Null,
            "ternary_expression" => match (part("consequence"), part("alternative")) {
                (Some(one), Some(other)) => self.known_of(one, None).met(self.known_of(other, None)),
                _ => Known::Nothing,
            },
            _ if self.held_as(node) == Known::Null => Known::Null,
            _ => Known::of(self.given(node, kind)),
        }
    }

    /// What is known of the value a local holds.
    fn held_as(&self, node: Node<'a>) -> Known {
        let name = self.context.text(node);
        if node.kind() != "identifier" || matches!(self.context.resolver.binding(node, name), Some(Binding::Field(..)))
        {
            return Known::Nothing;
        }
        let local = self.env.locals.iter().rev().find(|local| &*local.name == name);
        local.map_or_default(|local| local.known.clone())
    }

    /// The type a local holds with type arguments, when they say more than those it is declared with.
    pub fn followed(&self, node: Node<'a>, declared: Option<&Type>) -> Option<Type> {
        let Known::Typed(kind) = self.held_as(node) else {
            return None;
        };
        let Type::Class(_, arguments) = &*kind else { return None };
        let bare = !matches!(declared, Some(Type::Class(_, written)) if !written.is_empty());
        (bare || settled(arguments)).then(|| (*kind).clone())
    }

    /// Whether javac casts the result of a generic method where it is used: anywhere but as an `Object`.
    fn recast(&self, node: Node<'a>, target: Option<&Type>) -> bool {
        if node.kind() != "method_invocation" {
            return false;
        }
        let erased = self
            .context
            .resolver
            .resolve_call(node)
            .is_some_and(|found| is_object(&found.method.returns.erased()));
        erased && !target.is_some_and(|target| is_object(&target.erased()))
    }

    /// Whether javac leaves a cast out: the value is one of that type already.
    pub fn same_value(&self, cast: Node<'a>, inner: Node<'a>) -> bool {
        if self.recast(inner, None) {
            return false;
        }
        let (Some(Type::Class(from, _)), Some(Type::Class(to, _))) = (self.kind_of(inner), self.kind_of(cast)) else {
            return false;
        };
        from == to || self.context.resolver.index.is_subtype(&from, &to)
    }

    /// What `next` of an `Iterator`, `get` of a map, `getKey` and `getValue` of an entry give, from the type arguments
    /// of what they are called on. Nothing where a method is called on the result, since javac casts it first.
    pub fn taken(&self, node: Node<'a>, found: &Call) -> Option<Type> {
        let object = node.child_by_field_name("object")?;
        let receiver = found.receiver.name();
        let place = match (found.method.name.as_str(), found.method.parameters.len()) {
            ("get", 1) if MAPS.contains(&receiver.as_str()) => 1,
            ("getKey", 0) if receiver == "java.util.Map.Entry" => 0,
            ("getValue", 0) if receiver == "java.util.Map.Entry" => 1,
            ("next", 0) if receiver == "java.util.Iterator" => 0,
            _ => return None,
        };
        let outer = std::iter::successors(crate::engine::source::parent(node), |outer| {
            crate::engine::source::parent(*outer)
        })
        .find(|outer| outer.kind() != "parenthesized_expression");
        let called = outer.is_some_and(|outer| {
            outer
                .child_by_field_name("object")
                .is_some_and(|object| unwrap(object).id() == node.id())
        });
        if called {
            return None;
        }
        let Some(Type::Class(_, arguments)) = self.given(object, Some(&found.receiver)) else {
            return None;
        };
        handed(arguments.get(place)?)
    }

    /// The value a loop over a collection or an array gives its variable, and what is known of it.
    pub fn each(&mut self, over: Option<(Node<'a>, &Value)>, declared: Option<&Type>) -> (Value, Known) {
        let element = over.and_then(|(node, value)| self.element(node, value, declared));
        match element {
            Some(kind) => (self.plain(Some(kind.erased())), Known::of(Some(kind))),
            None => (self.plain(declared.cloned()), Known::Nothing),
        }
    }

    fn element(&self, node: Node<'a>, value: &Value, declared: Option<&Type>) -> Option<Type> {
        if let Some(Type::Array(element)) = &value.1 {
            let reference =
                declared.is_some_and(|kind| !matches!(kind, Type::Primitive(_)));
            return reference.then(|| (**element).clone()).filter(Type::is_class_or_array);
        }
        if !declared.is_some_and(is_object) || self.kind_of(node)?.name() == "java.lang.Iterable" {
            return None;
        }
        match self.given(node, value.1.as_ref())? {
            Type::Class(_, arguments) => match arguments.as_slice() {
                [only] => handed(only),
                _ => None,
            },
            _ => None,
        }
    }
}
