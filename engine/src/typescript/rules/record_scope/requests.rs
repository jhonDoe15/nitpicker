//! `request-values.mts`: whether a value comes from the request, following the compiler's symbols from the
//! value's root identifier through variables and destructuring to a request parameter.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::text_of;
use crate::typescript::rules::queries::js_patterns::{Folded, js_pattern};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::sync::LazyLock;

const COERCIONS: [&str; 4] = ["String", "Number", "parseInt", "Boolean"];
const WRAPPERS: [u32; 4] = [
    k::PARENTHESIZED_EXPRESSION,
    k::NON_NULL_EXPRESSION,
    k::AS_EXPRESSION,
    k::AWAIT_EXPRESSION,
];
const MAX_DEPTH: usize = 4;

static REQUEST_NAME: LazyLock<Regex> =
    LazyLock::new(|| js_pattern("^(?:command|dto|input|body|params|req|request|payload)$", true));
static REQUEST_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        r"(?:Command|Dto|DTO|Input|Request|Body|Params|Payload)(?:<[^>]*>)?(?:\[\])?$",
        false,
    )
});
static REQUEST_DECORATORS: LazyLock<Regex> =
    LazyLock::new(|| js_pattern(r"^@(?:Param|Body|Query|Req|Request)\b", false));

pub fn is_request_name(name: &str) -> bool {
    REQUEST_NAME.is_match(&Folded::of(name).text)
}

fn coerced_argument(expression: &At) -> Option<At> {
    let callee = expression
        .child("expression")
        .filter(|callee| expression.is(k::CALL_EXPRESSION) && callee.is(k::IDENTIFIER))?;
    let name = callee.text()?;
    if COERCIONS.contains(&name.as_str()) {
        expression.listed("arguments").into_iter().next()
    } else {
        None
    }
}

/// `innermostExpression` with the coercion calls.
fn without_wrappers(expression: &At) -> At {
    let mut current = expression.clone();
    loop {
        let wrapped = if WRAPPERS.contains(&current.kind()) {
            current.child("expression")
        } else {
            None
        };
        match wrapped.or_else(|| coerced_argument(&current)) {
            Some(next) => current = next,
            None => return current,
        }
    }
}

fn root_identifier(expression: &At) -> Option<At> {
    let mut current = without_wrappers(expression);
    while current.is(k::PROPERTY_ACCESS_EXPRESSION) || current.is(k::ELEMENT_ACCESS_EXPRESSION) {
        let Some(inner) = current.child("expression") else {
            break;
        };
        current = without_wrappers(&inner);
    }
    current.is(k::IDENTIFIER).then_some(current)
}

pub fn decorators_of(node: &At) -> Vec<At> {
    node.listed("modifiers")
        .into_iter()
        .filter(|modifier| modifier.is(k::DECORATOR))
        .collect()
}

fn is_request_parameter(parameter: &At) -> bool {
    let decorated = decorators_of(parameter)
        .iter()
        .any(|decorator| REQUEST_DECORATORS.is_match(text_of(decorator)));
    let named = parameter
        .child("name")
        .filter(|name| name.is(k::IDENTIFIER))
        .and_then(|name| name.text())
        .is_some_and(|name| is_request_name(&name));
    let typed = parameter
        .child("type")
        .is_some_and(|written| REQUEST_TYPE.is_match(text_of(&written)));
    decorated || named || typed
}

/// `symbol.valueDeclaration` of the root identifier, as `getSymbolAtLocation` or, for a shorthand property, the
/// value symbol of the shorthand.
fn declaration_of(types: &mut Types, expression: &At) -> Option<At> {
    let root = root_identifier(expression)?;
    let shorthand = root
        .parent()
        .filter(|parent| parent.is(k::SHORTHAND_PROPERTY_ASSIGNMENT));
    let symbol = match shorthand {
        Some(parent) => types.shorthand_value_symbol(&parent.handle()),
        None => {
            let found = types.session.symbol_at(&root.handle());
            types.answered(found.map(Some)).flatten()
        }
    };
    let declaration = symbol?.value_declaration.clone()?;
    At::of(types, &declaration)
}

enum Next {
    Verdict(bool),
    Declaration(Option<At>),
}

fn next_declaration(types: &mut Types, declaration: &At) -> Next {
    if declaration.is(k::PARAMETER) {
        return Next::Verdict(is_request_parameter(declaration));
    }
    if declaration.is(k::BINDING_ELEMENT) {
        let names = [declaration.child("name"), declaration.child("propertyName")];
        let named = names
            .iter()
            .flatten()
            .any(|name| name.is(k::IDENTIFIER) && name.text().is_some_and(|text| is_request_name(&text)));
        return if named {
            Next::Verdict(true)
        } else {
            Next::Declaration(declaration.parent().and_then(|pattern| pattern.parent()))
        };
    }
    match declaration
        .child("initializer")
        .filter(|_| declaration.is(k::VARIABLE_DECLARATION))
    {
        Some(initializer) => Next::Declaration(declaration_of(types, &initializer)),
        None => Next::Verdict(false),
    }
}

/// `isFromRequest`.
pub fn is_from_request(types: &mut Types, expression: &At) -> bool {
    let mut declaration = declaration_of(types, expression);
    let mut depth = 0;
    loop {
        let Some(current) = declaration.filter(|_| depth <= MAX_DEPTH) else {
            return false;
        };
        match next_declaration(types, &current) {
            Next::Verdict(verdict) => return verdict,
            Next::Declaration(next) => declaration = next,
        }
        depth += 1;
    }
}
