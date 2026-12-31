//! Port of PMD's `UnnecessaryCast`: casts to what the operand already is, or becomes anyway.
use super::context::lambdas::{Function, formal_at, function, returned_from};
use super::context::place::{Kind, Place};
use super::context::relations::{Types, is_primitive, promoted, unbox};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::design::paths::other_operand;
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::lambdas::printer::pretty;
use crate::java::types::model::{Bindings, Type, mentions};

const SHIFTS: &[&str] = &["<<", ">>", ">>>"];
const PROMOTED: &[&str] = &["<=", ">=", ">", "<", "+", "-", "*", "/", "%"];
const TEXT: &str = "java.lang.String";

struct Cast<'x, 'c, 'm, 'a, 't> {
    types: &'x Types<'c, 'm, 'a, 't>,
    node: u32,
    operand: u32,
    from: Type,
    to: Type,
}

/// Whether the result of a lambda that is an argument decides a type variable of the call.
fn decides_variable(types: &Types, lambda: u32, function: &Function) -> Option<bool> {
    let ctx = types.ctx;
    let list = ctx.parent(lambda)?;
    let call = ctx.parent(list)?;
    if ctx.kid(call, "TypeArguments").is_some() {
        return Some(false);
    }
    let source = types.source(call)?;
    let resolved = types.reader.call_formals(source)?.0;
    let variables = &resolved.method.type_parameters;
    if variables.is_empty() {
        return Some(false);
    }
    let position = ctx.kids(list).iter().position(|argument| *argument == lambda)?;
    let formal = formal_at(&resolved.method, position)?;
    if !matches!(formal, Type::Class(..)) {
        return Some(false);
    }
    let given = types
        .reader
        .index
        .declared_arguments_as(formal, &function.declaring.name);
    let names = function.declaring.type_parameters.iter().map(|(name, _)| name.clone());
    let map: Bindings = names.zip(given.unwrap_or_default()).collect();
    let returned = function.method.generic_returns.substitute(&map);
    Some(variables.iter().any(|variable| mentions(&returned, variable)))
}

/// Whether a cast gives a wanted `? super` to a call of a method with a type variable bounded by another one,
/// `<S extends T> Ordering<S> reverse()`: the index does not keep such a bound.
fn is_loosely_bound(types: &Types, operand: u32, to: &Type) -> bool {
    let is_lower = |one: &Type| matches!(one, Type::Bounded(true, _));
    let wants_lower = matches!(to, Type::Class(_, given) if given.iter().any(is_lower));
    let call = types
        .source(operand)
        .filter(|_| wants_lower && types.ctx.is(operand, "MethodCall"));
    let resolved = call.and_then(|call| types.ctx.machine.resolver.resolve_call(call));
    resolved.is_some_and(|resolved| resolved.method.detail.linked_bounds)
}

impl Cast<'_, '_, '_, '_, '_> {
    /// PMD's `isCastDeterminingReturnOfLambda`, true also where it is not known.
    fn may_decide_lambda(&self) -> bool {
        let Some(lambda) = returned_from(self.types, self.node) else {
            return false;
        };
        let Some(function) = function(self.types, lambda) else {
            return true;
        };
        function.is_context_dependent()
            && match Place::of(self.types, lambda).kind {
                Kind::Cast => false,
                Kind::Invocation => decides_variable(self.types, lambda, &function).unwrap_or(true),
                _ => true,
            }
    }

    fn is_subtype(&self, from: &Type, to: &Type) -> bool {
        let at = self.types.source(self.node);
        at.is_some_and(|at| self.types.is_subtype(at, from, to))
    }

    /// PMD's `isCastDeterminingContext`.
    fn decides_place(&self, place: &Place) -> bool {
        let ctx = self.types.ctx;
        let Some(parent) = ctx.parent(self.node) else {
            return false;
        };
        let is_first = ctx.nth(parent, 0) == Some(self.node);
        if ctx.is(parent, "ConditionalExpression") {
            return !is_first;
        }
        let Some(other) = other_operand(ctx, self.node) else {
            return false;
        };
        if place.kind == Kind::Text && ctx.is_infix_with(parent, &["+"]) {
            return !ctx.type_is(other, TEXT) && !ctx.type_is(self.operand, TEXT);
        }
        if place.kind != Kind::Numeric {
            return false;
        }
        if ctx.is_infix_with(parent, SHIFTS) {
            let (own, int) = (unbox(&self.from), Type::Primitive("int"));
            return is_first && (own == int || !self.is_subtype(&own, &int));
        }
        let other = self.types.of(other);
        let with = |kind: &Type| other.as_ref().and_then(|other| promoted(kind, other));
        ctx.is_infix_with(parent, PROMOTED) && with(&self.from) != with(&self.to)
    }

    /// PMD's `castIsUnnecessaryToMatchContext`.
    fn is_made_by(&self, place: &Place) -> bool {
        let (Some(target), Some(at)) = (&place.target, self.types.source(self.node)) else {
            return false;
        };
        let boxes_after = is_primitive(target) != is_primitive(&self.to);
        place.kind != Kind::Invocation
            && self.types.converts(at, &self.from, &self.to)
            && place.accepts(self.types, self.node, &self.from)
            && (!boxes_after || self.is_subtype(&unbox(&self.from), &unbox(target)))
    }

    fn is_unnecessary(&self) -> bool {
        let place = Place::of(self.types, self.node);
        if matches!(
            self.types.ctx.name(self.operand),
            "LambdaExpression" | "MethodReference"
        ) {
            return !matches!(place.kind, Kind::Missing | Kind::Invocation) && place.target.as_ref() == Some(&self.to);
        }
        if self.may_decide_lambda() {
            return false;
        }
        let is_captured = matches!(&self.from, Type::Class(_, given) if given.iter().any(Type::is_wildcard));
        if self.from == self.to && !is_captured {
            return true;
        }
        if place.kind == Kind::Missing {
            let loses_arguments = self.types.is_raw(&self.to) && !self.types.is_raw(&self.from);
            return self.from != Type::Null && self.is_subtype(&self.from, &self.to) && !loses_arguments;
        }
        !self.decides_place(&place) && self.is_made_by(&place)
    }
}

fn read<'x, 'c, 'm, 'a, 't>(types: &'x Types<'c, 'm, 'a, 't>, node: u32) -> Option<Cast<'x, 'c, 'm, 'a, 't>> {
    let ctx = types.ctx;
    let (written, operand) = (ctx.nth(node, 0)?, ctx.nth(node, 1)?);
    let to = types.written(written)?;
    let from = if matches!(ctx.name(operand), "LambdaExpression" | "MethodReference") {
        to.clone()
    } else {
        types.of(operand)?
    };
    let is_known = |kind: &Type| !types.is_unresolved(kind);
    (is_known(&from) && is_known(&to) && !is_loosely_bound(types, operand, &to)).then_some(Cast {
        types,
        node,
        operand,
        from,
        to,
    })
}

pub fn unnecessary_cast(ctx: &Ctx, out: &mut Vec<Hit>) {
    let types = std::cell::OnceCell::new();
    for node in ctx.all_of(&["CastExpression"]) {
        let types = types.get_or_init(|| Types::new(ctx));
        let Some(cast) = read(types, node) else { continue };
        if cast.is_unnecessary() {
            let written = ctx.nth(node, 0).map(|written| pretty(ctx, written));
            out.push(hit_with(node, &[&written.unwrap_or_default()]));
        }
    }
}
