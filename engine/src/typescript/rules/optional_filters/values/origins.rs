//! `value-origins.mts`: where a filter's value comes from. A value the caller or the request gives may be missing
//! on purpose, one the code chose to leave out is meant to be, and any other one is missing by accident.
use super::paths::{declaration_of, is_undefined, owner_of, root_of, wrapped};
use crate::typescript::rules::effects::views::{At, is_constant_declaration};
use crate::typescript::rules::program_index::nodes::{callee_name, descendants, member_name};
use crate::typescript::rules::queries::js_patterns::{Folded, js_pattern};
use crate::typescript::rules::record_scope::ownership::enclosing_function;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::tables::{kind as k, type_flags};
use regex::Regex;
use std::sync::LazyLock;

static IDENTITY: LazyLock<Regex> =
    LazyLock::new(|| js_pattern("session|auth(?:$|[^o]|o[^r])|viewer|principal|user", true));
static SCOPING: LazyLock<Regex> = LazyLock::new(|| js_pattern("scope|filter", true));
pub const ARRAY_FILTER: &str = "filter";
const READERS: [&str; 21] = [
    "Boolean",
    "Number",
    "String",
    "cookies",
    "get",
    "getAll",
    "header",
    "headers",
    "json",
    "opts",
    "param",
    "parse",
    "parseAsync",
    "parseInt",
    "query",
    "safeParse",
    "safeParseAsync",
    "valid",
    "validate",
    "validateAsync",
    "validateSync",
];
const FALLBACKS: [u32; 2] = [k::QUESTION_QUESTION_TOKEN, k::BAR_BAR_TOKEN];
const MAX_DEPTH: usize = 12;
/// Added for a call's arguments, so that a constant that names itself in them ends the walk soon.
const ARGUMENT_DEPTH: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Chosen,
    Input,
    Local,
}

/// `identity`: the value says who is signed in.
#[derive(Clone, Copy)]
pub struct Origin {
    pub kind: Kind,
    pub identity: bool,
}

#[derive(Clone, Copy)]
struct Trace {
    identity: bool,
    read: bool,
    /// The value went through a `?? undefined`, which says that a missing one was not planned.
    replaced: bool,
    depth: usize,
}

fn matches(pattern: &Regex, text: &str) -> bool {
    pattern.is_match(&Folded::of(text).text)
}

/// `includesUndefined` of the node's type.
pub fn may_be_undefined(types: &mut Types, node: &At) -> bool {
    let Some(kind) = types.type_at_handle(&node.handle()) else {
        return false;
    };
    kind.flags & type_flags::UNION != 0
        && types
            .parts(&kind)
            .iter()
            .any(|part| part.flags & type_flags::UNDEFINED != 0)
}

fn is_input(types: &mut Types, node: &At, trace: Trace) -> bool {
    let inner = Trace {
        identity: false,
        read: false,
        depth: trace.depth + ARGUMENT_DEPTH,
        ..trace
    };
    followed(types, node, inner).kind == Kind::Input
}

fn is_read_from_input(types: &mut Types, node: &At, trace: Trace) -> bool {
    let member = node
        .child("expression")
        .filter(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION));
    let Some(member) = member else {
        return node
            .listed("arguments")
            .iter()
            .any(|argument| is_input(types, argument, trace));
    };
    let awaited = node.parent().is_some_and(|parent| parent.is(k::AWAIT_EXPRESSION));
    let receiver = member
        .child("expression")
        .filter(|receiver| !(awaited || root_of(receiver).is(k::THIS_KEYWORD)));
    receiver.is_some_and(|receiver| is_input(types, &receiver, trace))
}

fn call_origin(types: &mut Types, node: &At, trace: Trace) -> Origin {
    let text = callee_name(node).unwrap_or_default();
    if matches(&SCOPING, &text) && text != ARRAY_FILTER && !trace.replaced {
        return Origin {
            kind: Kind::Chosen,
            identity: false,
        };
    }
    if READERS.contains(&text.as_str()) {
        return Origin {
            kind: Kind::Input,
            identity: trace.identity,
        };
    }
    if matches(&IDENTITY, &text) {
        return Origin {
            kind: Kind::Local,
            identity: true,
        };
    }
    let kind = if is_read_from_input(types, node, trace) {
        Kind::Input
    } else {
        Kind::Local
    };
    Origin {
        kind,
        identity: trace.identity,
    }
}

/// A variable that the code sets to `undefined` somewhere after its declaration.
fn is_cleared_later(owner: &At) -> bool {
    let Some(name) = owner
        .child("name")
        .and_then(|name| name.identifier())
        .filter(|_| !is_constant_declaration(owner))
    else {
        return false;
    };
    let Some(around) = enclosing_function(owner).or_else(|| owner.chain().last()) else {
        return false;
    };
    descendants(&around).iter().any(|node| {
        let assigns = node.is(k::BINARY_EXPRESSION)
            && node
                .child("operatorToken")
                .is_some_and(|token| token.is(k::EQUALS_TOKEN));
        assigns
            && node.child("left").and_then(|left| left.identifier()).as_ref() == Some(&name)
            && node.child("right").is_some_and(|right| is_undefined(&right))
    })
}

fn name_origin(types: &mut Types, name: &At, trace: Trace) -> Origin {
    let identity = trace.identity || (trace.read && matches(&IDENTITY, &name.text().unwrap_or_default()));
    let origin = |kind| Origin { kind, identity };
    let Some(declaration) = declaration_of(types, name) else {
        return origin(Kind::Local);
    };
    let owner = owner_of(&declaration);
    if owner.is(k::PARAMETER) {
        return origin(Kind::Input);
    }
    if !owner.is(k::VARIABLE_DECLARATION) {
        return origin(Kind::Local);
    }
    if is_cleared_later(&owner) {
        return origin(Kind::Chosen);
    }
    let around = owner
        .parent()
        .and_then(|list| list.parent())
        .filter(|around| around.is(k::FOR_OF_STATEMENT));
    let source = around.map_or_else(|| owner.child("initializer"), |around| around.child("expression"));
    match source {
        None => origin(if is_declaration_file(&owner.path) {
            Kind::Local
        } else {
            Kind::Chosen
        }),
        Some(source) => followed(
            types,
            &source,
            Trace {
                identity,
                read: trace.read || !owner.same(&declaration),
                ..trace
            },
        ),
    }
}

/// Where the branches that can be `undefined` come from.
fn branch_origin(types: &mut Types, node: &At, trace: Trace) -> Origin {
    let branches: Vec<At> = [node.child("whenTrue"), node.child("whenFalse")]
        .into_iter()
        .flatten()
        .collect();
    let chosen = Origin {
        kind: Kind::Chosen,
        identity: trace.identity,
    };
    if branches.iter().any(is_undefined) {
        return chosen;
    }
    let mut origins = Vec::new();
    for branch in &branches {
        if may_be_undefined(types, branch) {
            origins.push(followed(types, branch, trace));
        }
    }
    if origins.iter().any(|origin| origin.kind == Kind::Chosen) {
        return chosen;
    }
    let local = Origin {
        kind: Kind::Local,
        identity: origins.iter().any(|origin| origin.identity),
    };
    origins
        .into_iter()
        .find(|origin| origin.kind == Kind::Input)
        .unwrap_or(local)
}

fn has_operator(node: &At, operators: &[u32]) -> bool {
    node.is(k::BINARY_EXPRESSION)
        && node
            .child("operatorToken")
            .is_some_and(|token| operators.contains(&token.kind()))
}

/// The expression a wrapper or the left side of a fallback stands for.
fn passed_on(node: &At) -> Option<At> {
    if node.is(k::AWAIT_EXPRESSION) {
        return node.child("expression");
    }
    if has_operator(node, &FALLBACKS) {
        node.child("left")
    } else {
        wrapped(node)
    }
}

fn followed(types: &mut Types, node: &At, trace: Trace) -> Origin {
    let origin = |kind| Origin {
        kind,
        identity: trace.identity,
    };
    if trace.depth > MAX_DEPTH || is_undefined(node) || has_operator(node, &[k::AMPERSAND_AMPERSAND_TOKEN]) {
        return origin(Kind::Chosen);
    }
    let replaces = has_operator(node, &FALLBACKS) && node.child("right").is_some_and(|right| is_undefined(&right));
    let next = Trace {
        replaced: trace.replaced || replaces,
        depth: trace.depth + 1,
        ..trace
    };
    if let Some(inner) = passed_on(node) {
        return followed(types, &inner, next);
    }
    match node.kind() {
        k::CONDITIONAL_EXPRESSION => branch_origin(types, node, next),
        k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION => {
            let named = member_name(node).is_some_and(|name| matches(&IDENTITY, &name));
            let Some(object) = node.child("expression") else {
                return origin(Kind::Local);
            };
            followed(
                types,
                &object,
                Trace {
                    identity: trace.identity || (trace.read && named),
                    read: true,
                    ..next
                },
            )
        }
        k::CALL_EXPRESSION => call_origin(types, node, next),
        k::IDENTIFIER => name_origin(types, node, next),
        k::THIS_KEYWORD => origin(Kind::Input),
        _ => origin(Kind::Local),
    }
}

/// `originOf`.
pub fn origin_of(types: &mut Types, value: &At) -> Origin {
    followed(
        types,
        value,
        Trace {
            identity: false,
            read: false,
            replaced: false,
            depth: 0,
        },
    )
}
