//! `no-unguarded-cyclic-recursion`: a function that recurses into a neighbour of its parameter along an edge that
//! can lead back to it (`error.cause`, `route.deps`, a compiler `Type`'s `types`), with no visited set or depth
//! limit. Walks the compiler's own tree of the file, as the ESLint-plugin rule does.
mod steps;
mod tree;

use crate::typescript::rules::Context;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind, type_flags};
use regex::Regex;
use std::sync::LazyLock;
use steps::{Scope, step_of};
use tree::{At, declaration_files, same_symbol, symbol_at, type_at, type_of_name, unwrap};

const RULE: &str = "no-unguarded-cyclic-recursion";
const GUARD_TYPES: [&str; 6] = ["Set", "WeakSet", "Map", "WeakMap", "ReadonlySet", "ReadonlyMap"];

static GUARD_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)depth|level|seen|visited|visiting|stack|memo|cache|limit|remaining|budget|ttl").expect("pattern")
});
static SYNTAX_PACKAGES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"node_modules/(?:typescript/lib/typescript\.d\.ts|@typescript-eslint/|@types/estree/|estree/|eslint/|@babel/|acorn/)").expect("pattern")
});
static TYPE_API: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"node_modules/typescript/lib/typescript\.d\.ts$").expect("pattern"));

struct Walk {
    function: At,
    name: String,
    name_node: At,
}

struct Finding {
    call: At,
    name: String,
    via: String,
}

/// `functionOf`: a function or method declaration with a body and a plain name, or a variable that holds an
/// arrow function or function expression.
fn walk_of(node: &At) -> Option<Walk> {
    if node.is(kind::FUNCTION_DECLARATION) || node.is(kind::METHOD_DECLARATION) {
        node.child("body")?;
        let name = node.child("name").filter(|name| name.is(kind::IDENTIFIER))?;
        return Some(Walk {
            function: node.clone(),
            name: name.text(),
            name_node: name,
        });
    }
    let initializer = node
        .child("initializer")
        .filter(|_| node.is(kind::VARIABLE_DECLARATION))?;
    let callable = initializer.is(kind::ARROW_FUNCTION) || initializer.is(kind::FUNCTION_EXPRESSION);
    let name = node
        .child("name")
        .filter(|name| callable && name.is(kind::IDENTIFIER))?;
    Some(Walk {
        function: initializer,
        name: name.text(),
        name_node: name,
    })
}

/// `recursiveTarget`: the callee name of a plain call or of a call on `this`.
fn recursive_target(call: &At) -> Option<At> {
    let callee = call.child("expression")?;
    if callee.is(kind::IDENTIFIER) {
        return Some(callee);
    }
    let on_this = callee.is(kind::PROPERTY_ACCESS_EXPRESSION)
        && callee
            .child("expression")
            .is_some_and(|object| object.is(kind::THIS_KEYWORD));
    if on_this { callee.child("name") } else { None }
}

fn is_any(kind: &Type) -> bool {
    kind.flags & type_flags::ANY != 0
}

/// `type.getSymbol() ?? type.aliasSymbol`.
fn symbol_or_alias(types: &mut Types, kind: &Type) -> Option<Symbol> {
    if let Some(symbol) = types.symbol(kind) {
        return Some((*symbol).clone());
    }
    types.alias_symbol(kind)
}

/// `isSyntaxType`: a type of an ESTree or Babel tree, or of the compiler's own tree (its `Type` aside).
fn is_syntax_type(types: &mut Types, kind: &Type) -> bool {
    let Some(symbol) = symbol_or_alias(types, kind) else {
        return false;
    };
    declaration_files(&symbol)
        .iter()
        .any(|file| SYNTAX_PACKAGES.is_match(file))
        && symbol.name != "Type"
}

/// `isTypeApi`: the compiler's `Type` interface.
fn is_type_api(types: &mut Types, kind: &Type) -> bool {
    let Some(symbol) = types.symbol(kind) else { return false };
    symbol.name == "Type"
        && declaration_files(&symbol)
            .first()
            .is_some_and(|file| TYPE_API.is_match(file))
}

/// `findingOf`: the edge the first argument that steps from its parameter to a neighbour follows.
fn finding_of(types: &mut Types, call: &At, function: &At) -> Option<String> {
    let parameters = function.listed("parameters");
    for (index, argument) in call.listed("arguments").iter().enumerate() {
        let Some(name) = parameters
            .get(index)
            .and_then(|parameter| parameter.child("name"))
            .filter(|name| name.is(kind::IDENTIFIER))
        else {
            continue;
        };
        let Some(param) = symbol_at(types, &name) else { continue };
        let Some(param_type) = type_at(types, &name) else {
            continue;
        };
        let Some(argument_type) = type_at(types, &unwrap(argument)).and_then(|found| types.non_nullable(&found)) else {
            continue;
        };
        if is_any(&param_type) || is_any(&argument_type) || is_syntax_type(types, &param_type) {
            continue;
        }
        let is_type = types
            .non_nullable(&param_type)
            .is_some_and(|plain| is_type_api(types, &plain));
        let Some(via) = step_of(types, argument, &Scope { param: &param, is_type }) else {
            continue;
        };
        if types.is_assignable(&argument_type, &param_type) {
            return Some(via);
        }
    }
    None
}

fn finding_of_walk(types: &mut Types, walk: &Walk) -> Option<Finding> {
    let body = walk.function.child("body")?;
    let calls: Vec<At> = body
        .descendants()
        .into_iter()
        .filter(|node| !node.same(&body) && node.is(kind::CALL_EXPRESSION))
        .filter(|call| recursive_target(call).is_some_and(|target| target.text() == walk.name))
        .collect();
    if calls.is_empty() {
        return None;
    }
    let symbol = symbol_at(types, &walk.name_node)?;
    for call in calls {
        let recursive = recursive_target(&call).is_some_and(|target| same_symbol(types, &target, &symbol));
        if let Some(via) = recursive.then(|| finding_of(types, &call, &walk.function)).flatten() {
            return Some(Finding {
                call,
                name: walk.name.clone(),
                via,
            });
        }
    }
    None
}

/// `isGuarded`: a name in the function that reads as a visited set, a depth or a budget, or a value whose type is
/// a `Set` or `Map`.
fn is_guarded(types: &mut Types, function: &At) -> bool {
    function
        .descendants()
        .into_iter()
        .filter(|node| node.is(kind::IDENTIFIER))
        .any(|node| {
            GUARD_NAME.is_match(&node.text())
                || type_of_name(types, &node)
                    .and_then(|found| types.symbol(&found))
                    .is_some_and(|symbol| GUARD_TYPES.contains(&symbol.name.as_str()))
        })
}

fn findings(types: &mut Types) -> Vec<Finding> {
    let Some(root) = At::root(types) else { return Vec::new() };
    let mut found = Vec::new();
    for node in root.descendants() {
        let Some(walk) = walk_of(&node) else { continue };
        if let Some(finding) = finding_of_walk(types, &walk).filter(|_| !is_guarded(types, &walk.function)) {
            found.push(finding);
        }
        if types.refused.is_some() {
            return Vec::new();
        }
    }
    found
}

/// The byte offset of a place the compiler counts in UTF-16 units, a byte order mark at the start not counted.
fn byte_of(text: &str, unit: u32) -> u32 {
    let mut counted = 0;
    for (offset, character) in text.char_indices() {
        if offset == 0 && character == '\u{feff}' {
            continue;
        }
        if counted >= unit {
            return offset as u32;
        }
        counted += character.len_utf16() as u32;
    }
    text.len() as u32
}

const MESSAGE: &str = "`{name}` recurses into `{via}` with no visited set or depth limit, so a cycle (a recursive \
                       type, a dependency graph, an \
                       error cause chain) overflows the stack. Pass a `Set` of visited values and return when the \
                       value is in it, or stop at a depth limit.";

pub fn check(context: &mut Context) {
    let Some(types) = context.types else { return };
    let found = findings(&mut types.borrow_mut());
    let text = context.file.text;
    for Finding { call, name, via } in found {
        let (start, end) = (
            byte_of(text, call.table.start(call.index)),
            byte_of(text, call.table.end(call.index)),
        );
        context.report_range(
            RULE,
            start,
            Some(end),
            MESSAGE.replace("{name}", &name).replace("{via}", &via),
        );
    }
}
