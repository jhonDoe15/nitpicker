//! PMD's `TypeOps.areRelated`: whether two types have a supertype in common besides `Object`.
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::types::model::{Bindings, ClassInfo, OBJECT, Type};
use crate::java::types::scope::Resolver;
use std::collections::{HashMap, HashSet};

/// The types of receivers and results, where a `?` in the type of a receiver is a type of its own in the result of
/// its calls: `isTrue()` on an `AbstractBooleanAssert<?>` gives a type that no other call gives.
pub struct Shapes<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    known: HashMap<u32, Option<Type>>,
    /// What each captured `?` extends.
    bounds: HashMap<String, Vec<Type>>,
    /// Types with `? extends X` kept.
    bounded: Resolver<'a>,
}

fn mentions_capture(kind: &Type) -> bool {
    match kind {
        Type::Variable(name) => name.contains('#'),
        Type::Class(_, arguments) => arguments.iter().any(mentions_capture),
        Type::Array(element) | Type::Bounded(_, element) => mentions_capture(element),
        _ => false,
    }
}

impl<'c, 'm, 'a, 't> Shapes<'c, 'm, 'a, 't> {
    pub fn new(ctx: &'c Ctx<'m, 'a, 't>) -> Self {
        let (known, bounds) = Default::default();
        let bounded = ctx.machine.resolver.linting();
        Shapes {
            ctx,
            known,
            bounds,
            bounded,
        }
    }

    pub fn are_related(&mut self, one: u32, other: u32) -> bool {
        let (Some(first), Some(second)) = (self.of(one), self.of(other)) else {
            return true;
        };
        if first == second {
            return true;
        }
        let above = self.supertypes(&first);
        let shared: HashSet<String> = self.supertypes(&second).intersection(&above).cloned().collect();
        shared.len() != 1 || !shared.contains(OBJECT)
    }

    fn supertypes(&self, kind: &Type) -> HashSet<String> {
        let index = self.ctx.machine.resolver.index;
        match kind {
            Type::Variable(name) => match self.bounds.get(name) {
                Some(bounds) => {
                    let above = bounds.iter().flat_map(|bound| self.supertypes(bound));
                    above.chain([name.clone(), OBJECT.to_string()]).collect()
                }
                None => HashSet::from([name.clone(), OBJECT.to_string()]),
            },
            Type::Class(name, _) => {
                let arguments = |above: &str| index.arguments_as(kind, above).unwrap_or_default();
                let written = |above: &String| match arguments(above).as_slice() {
                    [] => above.clone(),
                    given => format!("{above}{given:?}"),
                };
                let lineage = index.lineage(name);
                lineage.iter().map(written).chain([OBJECT.to_string()]).collect()
            }
            other => HashSet::from([format!("{other:?}")]),
        }
    }

    fn of(&mut self, expression: u32) -> Option<Type> {
        if let Some(known) = self.known.get(&expression) {
            return known.clone();
        }
        let found = self.captured_result(expression).or_else(|| self.read(expression));
        self.known.insert(expression, found.clone());
        found
    }

    /// The result of a call, when it names a captured `?` of the receiver.
    fn captured_result(&mut self, expression: u32) -> Option<Type> {
        let ctx = self.ctx;
        let source = ctx.tree.nodes[expression as usize].source?;
        let qualifier = ctx.qualifier(expression).filter(|_| ctx.is(expression, "MethodCall"))?;
        let receivers = self.receivers(qualifier);
        let mut receivers = receivers
            .iter()
            .filter(|receiver| mentions_capture(receiver))
            .peekable();
        receivers.peek()?;
        let resolver = ctx.machine.resolver;
        let call = resolver.resolve_call_surely(source)?;
        let given = receivers.find_map(|receiver| resolver.index.arguments_as(receiver, &call.declaring))?;
        let declaring = resolver.index.get(&call.declaring)?;
        let names = declaring.type_parameters.iter().map(|(name, _)| name.clone());
        let result = call.method.generic_returns.substitute(&names.zip(given).collect());
        mentions_capture(&result).then_some(result)
    }

    /// The type of an expression. PMD captures the type of a variable where it is read, but not that of a call.
    fn read(&mut self, expression: u32) -> Option<Type> {
        let ctx = self.ctx;
        let kind = ctx.type_of(expression)?;
        let Type::Class(name, given) = &kind else {
            return Some(kind);
        };
        if !given.is_empty()
            && let Some(source) = ctx.tree.nodes[expression as usize].source
            && let Some(Type::Class(kept, with_bounds)) = self.bounded.type_of(source)
            && kept == *name
            && with_bounds.iter().any(|argument| matches!(argument, Type::Bounded(..)))
        {
            return Some(self.at_reading(expression, Type::Class(kept, with_bounds)));
        }
        Some(self.at_reading(expression, kind))
    }

    fn at_reading(&mut self, expression: u32, kind: Type) -> Type {
        if matches!(self.ctx.name(expression), "VariableAccess" | "FieldAccess") {
            self.capture(&expression.to_string(), kind)
        } else {
            kind
        }
    }

    /// The classes of a receiver with each `?` captured.
    fn receivers(&mut self, qualifier: u32) -> Vec<Type> {
        let kinds = match self.of(qualifier) {
            Some(Type::Variable(name)) => self.bounds.get(&name).cloned().unwrap_or_default(),
            Some(kind) => vec![kind],
            None => Vec::new(),
        };
        let kinds = kinds.into_iter().enumerate();
        kinds
            .map(|(at, kind)| self.capture(&format!("{qualifier}.{at}"), kind))
            .collect()
    }

    fn capture(&mut self, place: &str, kind: Type) -> Type {
        let Type::Class(name, given) = kind else { return kind };
        let info = self.ctx.machine.resolver.index.get(&name);
        let Some(info) =
            info.filter(|info| given.len() == info.type_parameters.len() && given.iter().any(Type::is_wildcard))
        else {
            return Type::Class(name, given);
        };
        let variable = |position: usize| Type::Variable(format!("{place}#{position}"));
        let captured = given.iter().enumerate();
        let captured = captured.map(|(at, given)| {
            if given.is_wildcard() {
                variable(at)
            } else {
                given.clone()
            }
        });
        let captured: Vec<Type> = captured.collect();
        let names = info.type_parameters.iter().map(|(name, _)| name.clone());
        let map: Bindings = names.zip(captured.iter().cloned()).collect();
        for (position, argument) in given.iter().enumerate().filter(|(_, given)| given.is_wildcard()) {
            let upper = match argument {
                Type::Bounded(false, bound) => Some((**bound).clone()),
                _ => None,
            };
            let own = variable(position);
            let declared = declared_bound(info, position).substitute(&map);
            let bounds = upper.into_iter().chain([declared]).filter(|bound| *bound != own);
            self.bounds.insert(own.name(), bounds.collect());
        }
        Type::Class(name, captured)
    }
}

fn declared_bound(info: &ClassInfo, position: usize) -> &Type {
    let written = info.written_bounds.get(position);
    let written = written.or_else(|| info.declared_bounds.get(position));
    written.unwrap_or(&info.type_parameters[position].1)
}
