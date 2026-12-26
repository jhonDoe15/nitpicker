//! javac's verdict for a cast to a type that is not reifiable: unchecked unless the type of the operand decides every
//! type argument of the cast type. `Bounded` or `Wildcard` at the top of a type stands for a captured variable.
use super::super::Unchecked;
use crate::java::types::model::Bindings;
use crate::java::types::model::{ClassInfo, OBJECT, Type};
use tree_sitter::Node;

/// A chain of type variables that extend each other longer than this is not followed.
const CHAIN: usize = 8;

/// The place of a cast, whose type variables its types name.
pub struct Judge<'a, 'l, 'r> {
    pub unchecked: &'a Unchecked<'l, 'r>,
    pub at: Node<'a>,
}

impl Judge<'_, '_, '_> {
    /// Whether the cast is unchecked; nothing when the engine cannot tell.
    pub fn cast(&self, source: &Type, target: &Type) -> Option<bool> {
        match (source, target) {
            (Type::Null, _) => Some(false),
            (Type::Variable(from), Type::Variable(to)) => Some(!self.extends(from, to, 0)?),
            (Type::Variable(name), _) => self.cast(&self.bound(name)?, target),
            (Type::Bounded(false, bound), _) => self.cast(bound, target),
            (Type::Bounded(true, _) | Type::Wildcard, _) => self.cast(&Type::class(OBJECT), target),
            (Type::Class(..) | Type::Array(_), Type::Variable(_)) => Some(true),
            (Type::Array(from), Type::Array(to)) if from == to => Some(false),
            (Type::Array(from), Type::Array(to)) => self.cast(from, to),
            (Type::Class(name, given), Type::Array(_)) if given.is_empty() && self.plain(name) => Some(true),
            (Type::Class(from, given), Type::Class(to, wanted)) => self.class_cast((source, from, given), (to, wanted)),
            _ => None,
        }
    }

    fn class_cast(&self, (source, from, given): (&Type, &str, &[Type]), (to, wanted): (&str, &[Type])) -> Option<bool> {
        let index = self.unchecked.lint.index;
        if from == OBJECT {
            return Some(true);
        }
        if self.unchecked.inherits_raw(from) || self.unchecked.inherits_raw(to) {
            return None;
        }
        let (up, down) = (index.is_subtype(from, to), index.is_subtype(to, from));
        if given.is_empty() && index.generic(from) {
            return (up || down).then_some(true);
        }
        let info = index.get(to)?;
        if up {
            return self.any_open(
                info,
                wanted,
                &index
                    .declared_arguments_as(&self.unchecked.resolver.captured(source), to)?
                    .into_iter()
                    .map(Some)
                    .collect::<Vec<_>>(),
            );
        }
        if !down {
            return (self.plain(from) || !self.shares_generic(from, to)).then_some(true);
        }
        let own: Vec<Type> = info
            .type_parameters
            .iter()
            .map(|(name, _)| Type::Variable(name.clone()))
            .collect();
        let formals = index.declared_arguments_as(&Type::Class(to.to_string(), own), from)?;
        let mut found = Bindings::default();
        for (formal, argument) in formals.iter().zip(given) {
            decide(formal, argument, &mut found)?;
        }
        let decided: Vec<Option<Type>> = info
            .type_parameters
            .iter()
            .map(|(name, _)| found.get(name).cloned())
            .collect();
        self.any_open(info, wanted, &decided)
    }

    /// Whether the operand leaves one of the wanted type arguments open.
    fn any_open(&self, info: &ClassInfo, wanted: &[Type], decided: &[Option<Type>]) -> Option<bool> {
        if wanted.len() != decided.len() || wanted.len() != info.type_parameters.len() {
            return None;
        }
        let mut sure = true;
        for ((asked, given), (_, limit)) in wanted.iter().zip(decided).zip(&info.type_parameters) {
            let unlimited = *limit == Type::class(OBJECT);
            match self.holds(asked, given.as_ref(), unlimited) {
                Some(true) => {}
                Some(false) => return Some(true),
                None => sure = false,
            }
        }
        sure.then_some(false)
    }

    /// Whether every type a type argument `given` can stand for is one the `asked` argument allows.
    fn holds(&self, asked: &Type, given: Option<&Type>, unlimited: bool) -> Option<bool> {
        if *asked == Type::Wildcard || super::super::object_bound(asked) || given == Some(asked) {
            return Some(true);
        }
        let Some(given) = given else {
            return (unlimited || !matches!(asked, Type::Bounded(false, _))).then_some(false);
        };
        match (asked, given) {
            (Type::Bounded(false, limit), Type::Bounded(false, bound)) => {
                self.below(bound, limit).filter(|below| *below || unlimited)
            }
            (Type::Bounded(false, _), Type::Wildcard | Type::Bounded(true, _)) => unlimited.then_some(false),
            (Type::Bounded(false, limit), _) => self.below(given, limit),
            (Type::Bounded(true, limit), Type::Bounded(true, bound)) => self.below(limit, bound),
            (Type::Bounded(true, _), Type::Wildcard | Type::Bounded(false, _)) => Some(false),
            (Type::Bounded(true, limit), _) => self.below(limit, given),
            (_, Type::Wildcard | Type::Bounded(..)) => Some(false),
            (Type::Variable(_), _) | (_, Type::Variable(_)) => Some(false),
            _ => None,
        }
    }

    fn below(&self, from: &Type, to: &Type) -> Option<bool> {
        if from == to || *to == Type::class(OBJECT) {
            return Some(true);
        }
        match (from, to) {
            (Type::Variable(from), Type::Variable(to)) => self.extends(from, to, 0),
            (Type::Variable(name), Type::Class(..)) => self.below(&self.bound(name)?, to),
            (Type::Class(..), Type::Variable(_)) => Some(false),
            (Type::Class(from, _), Type::Class(to, wanted))
                if wanted.is_empty() && !self.unchecked.lint.index.generic(to) =>
            {
                let index = self.unchecked.lint.index;
                (index.is_subtype(from, to) || index.complete(from)).then(|| index.is_subtype(from, to))
            }
            _ => None,
        }
    }

    /// Whether a type variable is another one, or extends it.
    fn extends(&self, from: &str, to: &str, depth: usize) -> Option<bool> {
        if from == to {
            return Some(true);
        }
        let written = self
            .unchecked
            .resolver
            .written_bounds(self.at, from)
            .filter(|_| depth < CHAIN)?;
        match written.as_slice() {
            [Type::Variable(next)] => self.extends(next, to, depth + 1),
            _ => Some(false),
        }
    }

    /// The one bound of a type variable.
    fn bound(&self, name: &str) -> Option<Type> {
        let bounds = self.unchecked.resolver.upper_bounds(self.at, name)?;
        match bounds.as_slice() {
            [] => Some(Type::class(OBJECT)),
            [only] => self.unchecked.known(only).then(|| only.clone()),
            _ => None,
        }
    }

    /// A class with no generic class among its supertypes: a cast from it decides nothing about type arguments.
    fn plain(&self, class: &str) -> bool {
        class == OBJECT || (self.unchecked.lint.index.complete(class) && self.generic_family(class).is_empty())
    }

    /// Whether one generic class is a supertype of both, or may be.
    fn shares_generic(&self, one: &str, other: &str) -> bool {
        let index = self.unchecked.lint.index;
        let family = self.generic_family(other);
        !index.complete(one)
            || !index.complete(other)
            || self.generic_family(one).iter().any(|name| family.contains(name))
    }

    /// The generic classes among a class and its supertypes.
    fn generic_family(&self, class: &str) -> Vec<String> {
        let index = self.unchecked.lint.index;
        std::iter::once(class.to_string())
            .chain(index.lineage(class).iter().cloned())
            .filter(|name| index.generic(name))
            .collect()
    }
}

/// What the variables in `formal`, an argument of a supertype, stand for where that argument is `given`. Nothing when
/// the two do not fit together.
fn decide(formal: &Type, given: &Type, found: &mut Bindings) -> Option<()> {
    match (formal, given) {
        (Type::Variable(name), _) => match found.insert(name.clone(), given.clone()) {
            Some(before) if before != *given => None,
            _ => Some(()),
        },
        _ if !formal.mentions_variable() => Some(()),
        (Type::Array(formal), Type::Array(given)) => decide(formal, given, found),
        (Type::Class(name, formals), Type::Class(of, arguments)) if name == of && formals.len() == arguments.len() => {
            formals
                .iter()
                .zip(arguments)
                .try_for_each(|(formal, given)| match (formal, given) {
                    (Type::Bounded(lower, formal), Type::Bounded(other, given)) if lower == other => {
                        decide(formal, given, found)
                    }
                    (_, Type::Wildcard | Type::Bounded(..)) => None,
                    _ => decide(formal, given, found),
                })
        }
        _ => None,
    }
}
