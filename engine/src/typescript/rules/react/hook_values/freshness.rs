//! Whether every return of a function builds its value, or the wanted part of it, anew on each call.
use super::resolve::{Module, named};
use super::returns::{self, Collected};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKind};

const MAX_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    Whole,
    Key(String),
    Index(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Object,
    Array,
    Function,
}

impl Kind {
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Object => "object",
            Kind::Array => "array",
            Kind::Function => "function",
        }
    }

    pub fn stabiliser(self) -> &'static str {
        match self {
            Kind::Function => "useCallback",
            Kind::Object | Kind::Array => "useMemo",
        }
    }
}

struct Scope<'s, 'b, 'a> {
    module: Module<'b, 'a>,
    found: &'s Collected<'b, 'a>,
}

pub fn returned(module: Module, function: returns::Callable, want: &Want, depth: usize) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    let found = returns::of(function)?;
    let scope = Scope { module, found: &found };
    let mut kinds = found.returns.iter().map(|each| value(&scope, (*each)?, want, depth));
    let first = kinds.next()??;
    kinds.all(|kind| kind.is_some()).then_some(first)
}

fn property(scope: &Scope, object: &ObjectExpression, key: &str, depth: usize) -> Option<Kind> {
    for each in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(found) = each else {
            return None;
        };
        if found.computed {
            return None;
        }
        if found.key.static_name().is_some_and(|name| name == key) {
            let kept = found.kind == PropertyKind::Init;
            return kept
                .then(|| value(scope, &found.value, &Want::Whole, depth + 1))
                .flatten();
        }
    }
    None
}

/// The initial value of the body's own `const` of this name, when nothing else in the function has the name.
fn constant<'b, 'a>(scope: &Scope<'_, 'b, 'a>, name: &str) -> Option<&'b Expression<'a>> {
    let only = scope.found.bindings(name) == 1;
    scope
        .found
        .constants
        .iter()
        .find(|each| only && each.id.get_binding_identifier().is_some_and(|id| id.name == name))?
        .init
        .as_ref()
}

fn value(scope: &Scope, expression: &Expression, want: &Want, depth: usize) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    match expression.get_inner_expression() {
        Expression::ObjectExpression(object) => match want {
            Want::Whole => Some(Kind::Object),
            Want::Key(key) => property(scope, object, key, depth),
            Want::Index(_) => None,
        },
        Expression::ArrayExpression(array) => match want {
            Want::Whole => Some(Kind::Array),
            Want::Index(index) => {
                let before = array.elements.get(..=*index)?;
                if before.iter().any(oxc_ast::ast::ArrayExpressionElement::is_spread) {
                    return None;
                }
                value(scope, before.last()?.as_expression()?, &Want::Whole, depth + 1)
            }
            Want::Key(_) => None,
        },
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            (*want == Want::Whole).then_some(Kind::Function)
        }
        Expression::Identifier(identifier) => {
            let init = constant(scope, identifier.name.as_str())?;
            value(scope, init, want, depth + 1)
        }
        Expression::ConditionalExpression(either) => {
            let first = value(scope, &either.consequent, want, depth + 1)?;
            value(scope, &either.alternate, want, depth + 1).map(|_| first)
        }
        Expression::CallExpression(call) => {
            let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
                return None;
            };
            let name = callee.name.as_str();
            (scope.found.bindings(name) == 0)
                .then(|| named(scope.module, name, want, depth + 1))
                .flatten()
        }
        _ => None,
    }
}
