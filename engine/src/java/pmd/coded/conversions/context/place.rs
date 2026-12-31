//! PMD's `ExprContext`: which conversions the place of an expression makes, and to which type.
use super::lambdas::{formal_at, function, returned_from, wanted_result};
use super::relations::{Types, is_numeric, is_primitive, promoted, unbox};
use crate::java::pmd::coded::design::paths::other_operand;
use crate::java::types::model::{OBJECT, Type};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Invocation,
    Assignment,
    Cast,
    Numeric,
    Text,
    Ternary,
    Boolean,
    Missing,
}

pub struct Place {
    pub kind: Kind,
    pub target: Option<Type>,
}

const MISSING: Place = Place {
    kind: Kind::Missing,
    target: None,
};

fn assignment(target: Option<Type>) -> Place {
    match target {
        Some(_) => Place {
            kind: Kind::Assignment,
            target,
        },
        None => MISSING,
    }
}

fn truth() -> Place {
    Place {
        kind: Kind::Boolean,
        target: Some(Type::Primitive("boolean")),
    }
}

fn number(target: Option<Type>) -> Place {
    match target {
        Some(_) if target.as_ref().is_some_and(is_numeric) => Place {
            kind: Kind::Numeric,
            target,
        },
        _ => MISSING,
    }
}

fn text() -> Place {
    Place {
        kind: Kind::Text,
        target: Some(Type::class("java.lang.String")),
    }
}

/// The type of the parameter an argument is for, where the argument decides a type variable in it.
fn parameter(types: &Types, list: u32, argument: u32) -> Option<Type> {
    let ctx = types.ctx;
    let call = types.source(ctx.parent(list)?)?;
    let position = ctx.kids(list).iter().position(|kid| *kid == argument)?;
    let (resolved, _) = types.reader.call_formals(call)?;
    let method = &resolved.method;
    let Type::Variable(name) = formal_at(method, position)? else {
        return None;
    };
    let is_own = !resolved.raw && method.type_parameters.contains(name);
    is_own
        .then(|| types.reader.call_map(&resolved, call, true).remove(name))
        .flatten()
}

/// The type a `?:` has of its own, whatever its place wants: both branches are primitive or boxes.
fn own_type(types: &Types, conditional: u32) -> Option<Type> {
    let one = branch_type(types, types.ctx.nth(conditional, 1)?)?;
    let other = branch_type(types, types.ctx.nth(conditional, 2)?)?;
    if !is_primitive(&unbox(&one)) || !is_primitive(&unbox(&other)) {
        return None;
    }
    if one == other {
        return Some(one);
    }
    if unbox(&one) == unbox(&other) {
        return Some(unbox(&one));
    }
    match (&one, &other) {
        (Type::Primitive(_), Type::Primitive(_)) => promoted(&one, &other),
        // PMD promotes only primitive types and takes what a box has in common with another number.
        _ if is_numeric(&unbox(&one)) && is_numeric(&unbox(&other)) => Some(Type::class("java.lang.Number")),
        _ => Some(Type::class(OBJECT)),
    }
}

fn branch_type(types: &Types, branch: u32) -> Option<Type> {
    if types.ctx.is(branch, "ConditionalExpression") {
        own_type(types, branch)
    } else {
        types.of(branch)
    }
}

/// Whether PMD gives a `?:` a type of its own, instead of passing on to its branches what the place wants. It looks
/// past the branches, results of a `switch` and lambda bodies around it. The types in a lambda are settled with those
/// of the call around it, which leaves numbers there without the mark, and marks others that are not arguments
/// themselves.
fn stands_alone(types: &Types, conditional: u32, around: &Place, has_own: bool) -> bool {
    let ctx = types.ctx;
    let (mut at, mut in_lambda) = (conditional, false);
    let has_no_target = around.target.is_none();
    while let Some(parent) = ctx.parent(at) {
        let is_result = ctx.nth(parent, 0) != Some(at);
        let outer = match ctx.name(parent) {
            "ConditionalExpression" | "SwitchExpression" if is_result => Some(parent),
            "SwitchArrowBranch" => Some(parent),
            "YieldStatement" => ctx.enclosing(parent, &["SwitchExpression"]),
            "LambdaExpression" => {
                in_lambda = true;
                Some(parent)
            }
            "ArgumentList" => return !has_own && at != conditional || !in_lambda && has_no_target,
            "ReturnStatement" if returned_from(types, at).is_some() => return false,
            "ReturnStatement" | "ArrayInitializer" | "VariableDeclarator" | "AssignmentExpression" => {
                return !in_lambda && (has_own || has_no_target);
            }
            _ => None,
        };
        let Some(outer) = outer else { break };
        at = outer;
    }
    !(in_lambda && has_own)
}

impl Place {
    /// PMD's `acceptsType`.
    pub fn accepts(&self, types: &Types, at: u32, kind: &Type) -> bool {
        let (Some(target), Some(at)) = (&self.target, types.source(at)) else {
            return true;
        };
        if self.kind == Kind::Cast {
            types.casts(at, kind, target)
        } else {
            types.converts(at, kind, target)
        }
    }

    pub fn of(types: &Types, expression: u32) -> Place {
        let ctx = types.ctx;
        let Some(parent) = ctx.parent(expression) else {
            return MISSING;
        };
        let is_first = ctx.nth(parent, 0) == Some(expression);
        let expected = || {
            types
                .source(expression)
                .and_then(|source| types.reader.expected(source))
        };
        match ctx.name(parent) {
            "ArgumentList" => Place {
                kind: Kind::Invocation,
                target: parameter(types, parent, expression).or_else(expected),
            },
            "SwitchArrowBranch" => ctx.parent(parent).map_or(MISSING, |switch| Self::of_arm(types, switch)),
            "YieldStatement" => {
                let switch = ctx.enclosing(parent, &["SwitchExpression"]);
                switch.map_or(MISSING, |switch| Self::of(types, switch))
            }
            "ConditionalExpression" if is_first => truth(),
            "ConditionalExpression" => Self::of_branch(types, parent),
            "CastExpression" => Place {
                kind: Kind::Cast,
                target: ctx.nth(parent, 0).and_then(|written| types.written(written)),
            },
            "AssignmentExpression" if !is_first => {
                assignment(ctx.nth(parent, 0).and_then(|written_to| types.of(written_to)))
            }
            "ReturnStatement" => match returned_from(types, expression) {
                Some(lambda) => assignment(wanted_result(types, lambda)),
                None => assignment(expected()),
            },
            "ArrayInitializer" | "VariableDeclarator" => assignment(expected()),
            "LambdaExpression" => match function(types, parent) {
                Some(function) if !function.is_context_dependent() => assignment(function.returned),
                _ => MISSING,
            },
            _ => Self::converted(types, expression, parent),
        }
    }

    fn of_arm(types: &Types, switch: u32) -> Place {
        if types.ctx.is(switch, "SwitchExpression") {
            Self::of(types, switch)
        } else {
            MISSING
        }
    }

    fn of_branch(types: &Types, conditional: u32) -> Place {
        let around = Self::of(types, conditional);
        let own = own_type(types, conditional);
        if !stands_alone(types, conditional, &around, own.is_some()) {
            return around;
        }
        Place {
            kind: Kind::Ternary,
            target: own.or_else(|| types.of(conditional)),
        }
    }

    /// The places that convert a value but do not decide the type of a call.
    fn converted(types: &Types, expression: u32, parent: u32) -> Place {
        let ctx = types.ctx;
        let is_first = ctx.nth(parent, 0) == Some(expression);
        match ctx.name(parent) {
            "ArrayAccess" if !is_first => number(Some(Type::Primitive("int"))),
            "AssertStatement" if !is_first => text(),
            "AssertStatement" | "IfStatement" | "WhileStatement" | "DoStatement" | "ForStatement" => truth(),
            "InfixExpression" => Self::operand(types, expression, parent),
            "UnaryExpression" => match ctx.text(parent, "Operator").as_str() {
                "+" | "-" | "~" => number(types.of(parent)),
                "!" => truth(),
                _ => MISSING,
            },
            "SwitchStatement" | "SwitchExpression" if is_first => number(types.of(expression).map(|kind| unbox(&kind))),
            _ => MISSING,
        }
    }

    fn operand(types: &Types, expression: u32, infix: u32) -> Place {
        let ctx = types.ctx;
        let own = types.of(expression);
        let other = other_operand(ctx, expression).and_then(|other| types.of(other));
        let whole = || types.of(infix);
        let shared = || promoted(own.as_ref()?, other.as_ref()?);
        match ctx.text(infix, "Operator").as_str() {
            "||" | "&&" => truth(),
            "|" | "^" | "&" => match whole() {
                Some(Type::Primitive("boolean")) => truth(),
                kind => number(kind),
            },
            "<<" | ">>" | ">>>" if ctx.nth(infix, 1) == Some(expression) => number(Some(Type::Primitive("int"))),
            "<<" | ">>" | ">>>" => number(own.map(|kind| unbox(&kind))),
            "==" | "!=" => {
                let has = |test: fn(&Type) -> bool| [&own, &other].into_iter().flatten().any(test);
                if has(is_numeric) {
                    number(shared())
                } else if has(|kind| *kind == Type::Primitive("boolean")) {
                    truth()
                } else {
                    MISSING
                }
            }
            "+" if whole().is_some_and(|kind| kind == Type::class("java.lang.String")) => text(),
            "+" | "-" | "*" | "/" | "%" => number(whole()),
            "<=" | ">=" | ">" | "<" => number(shared()),
            _ => MISSING,
        }
    }
}
