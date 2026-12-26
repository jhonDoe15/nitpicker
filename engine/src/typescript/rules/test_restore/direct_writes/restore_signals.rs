//! `restore-signals`: what in a test file puts a written state back, or makes a write harmless.
use super::state_writes::{COOKIE_KEY, DIRECTORY_KEY, STORAGE_KEYS, is_page_call, member_key_of};
use crate::typescript::rules::support::nodes::{enclosing_function, is_function};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{bindings, string_literal};
use std::borrow::Cow;
use std::collections::HashSet;

const NAVIGATOR_PREFIX: &str = "navigator.";
const STUBBING_CALLS: [&str; 3] = ["stubGlobal", "spyOn", "replaceProperty"];
const EACH_HOOKS: [&str; 2] = ["beforeEach", "afterEach"];
pub const CLEARING_HOOKS: [&str; 4] = ["beforeEach", "afterEach", "afterAll", "onTestFinished"];

pub struct Placed<'v> {
    pub node: Node<'v>,
    pub key: String,
}

pub fn is_put_back_by_later_write(key: &str) -> bool {
    key == DIRECTORY_KEY || key == COOKIE_KEY || key.starts_with(NAVIGATOR_PREFIX)
}

pub fn stubbed_name(call: Node) -> Option<String> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let method = member_key_of(callee, "");
    if !STUBBING_CALLS.contains(&method.as_str()) {
        return None;
    }
    let arguments = call.nodes("arguments");
    let (first, second) = (arguments.first().copied(), arguments.get(1).copied());
    if method == "stubGlobal" {
        return string_literal(first);
    }
    let owner = first.filter(|first| first.is("Identifier"))?.name()?;
    Some(format!("{owner}.{}", string_literal(second)?))
}

pub fn is_stubbed_away(key: &str, stubbed: &HashSet<String>) -> bool {
    if STORAGE_KEYS.contains(&key) {
        return stubbed.contains(key) || stubbed.contains(&format!("window.{key}"));
    }
    if key == COOKIE_KEY {
        return stubbed.contains("document") || stubbed.contains(COOKIE_KEY);
    }
    if key == DIRECTORY_KEY {
        return stubbed.contains("process.chdir");
    }
    key.starts_with(NAVIGATOR_PREFIX) && (stubbed.contains("navigator") || stubbed.contains(key))
}

pub fn is_named_page_function(scopes: &Scopes, node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        let holder = if ancestor.is("FunctionDeclaration") || !is_function(ancestor) {
            None
        } else {
            ancestor.parent()
        };
        holder
            .filter(|holder| holder.is("VariableDeclarator"))
            .is_some_and(|holder| {
                bindings(holder).into_iter().any(|name| {
                    let symbol = name.name().and_then(|text| scopes.find_by_name(&text, name));
                    symbol.is_some_and(|symbol| {
                        scopes
                            .references(symbol)
                            .iter()
                            .any(|reference| is_page_call(reference.identifier.parent()))
                    })
                })
            })
    })
}

pub fn enclosing_function_name(node: Node) -> Option<String> {
    let owner = node.ancestors().find(|ancestor| is_function(*ancestor))?;
    if owner.is("FunctionDeclaration") {
        return owner.node("id")?.name().map(Cow::into_owned);
    }
    let holder = owner.parent()?;
    let id = holder
        .node("id")
        .filter(|id| holder.is("VariableDeclarator") && id.is("Identifier"))?;
    id.name().map(Cow::into_owned)
}

pub fn in_each_hook(node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        let callee = ancestor
            .node("callee")
            .filter(|callee| ancestor.is("CallExpression") && callee.is("Identifier"));
        callee
            .and_then(|callee| callee.name())
            .is_some_and(|name| EACH_HOOKS.contains(&name.as_ref()))
    })
}

pub fn restores_later(write: &Placed, restores: &[Placed]) -> bool {
    let owner = enclosing_function(write.node);
    restores.iter().any(|restore| {
        restore.key == write.key
            && restore.node.start() > write.node.start()
            && enclosing_function(restore.node) == owner
    })
}
