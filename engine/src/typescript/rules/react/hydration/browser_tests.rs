//! `browser-tests.mts`: whether an expression tests for the browser (`typeof window`, a flag built from such a test,
//! or a hook that returns one).
use super::browser_hooks::Hooks;
use super::hook_returns::BROWSER_GLOBALS;
use crate::typescript::rules::react::{name_of, own_nodes, string_of};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_ast::ast::Program;

const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const GLOBAL_THIS: [&str; 1] = ["globalThis"];

/// What the browser tests of one file need: its scopes, its hooks and its text.
pub struct Browser<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub path: &'c str,
    pub program: &'c Program<'a>,
    pub hooks: Hooks,
}

fn operator_is(node: Node, operators: &[&str]) -> bool {
    node.text("operator")
        .is_some_and(|operator| operators.contains(&&*operator))
}

impl<'s> Browser<'_, '_, 's> {
    fn is_global(&self, node: Node<'s>, names: &[&str]) -> bool {
        let Some(name) = node
            .name()
            .filter(|name| node.is("Identifier") && names.contains(&&**name))
        else {
            return false;
        };
        self.scopes
            .find_by_name(&name, node)
            .is_none_or(|symbol| self.scopes.defs(symbol).is_empty())
    }

    fn global_this_member(&self, node: Node<'s>) -> bool {
        let property = node.node("property").filter(|property| property.is("Identifier"));
        node.is("MemberExpression")
            && !node.flag("computed")
            && property
                .and_then(|property| name_of(Some(property)))
                .is_some_and(|name| BROWSER_GLOBALS.contains(&name.as_str()))
            && node
                .node("object")
                .is_some_and(|object| self.is_global(object, &GLOBAL_THIS))
    }

    fn typeof_global(&self, node: Node<'s>) -> bool {
        let Some(argument) = node
            .node("argument")
            .filter(|_| node.is("UnaryExpression") && operator_is(node, &["typeof"]))
        else {
            return false;
        };
        self.is_global(argument, &BROWSER_GLOBALS) || self.global_this_member(argument)
    }

    fn in_global_this(&self, node: Node<'s>) -> bool {
        let global = node
            .node("left")
            .and_then(string_of)
            .is_some_and(|name| BROWSER_GLOBALS.contains(&name.as_str()));
        node.is("BinaryExpression")
            && operator_is(node, &["in"])
            && global
            && node
                .node("right")
                .is_some_and(|right| self.is_global(right, &GLOBAL_THIS))
    }

    fn is_typeof_test(&self, node: Node<'s>) -> bool {
        let sides = [node.node("left"), node.node("right")];
        let compared = node.is("BinaryExpression")
            && operator_is(node, &EQUALITY)
            && sides.into_iter().flatten().any(|side| self.typeof_global(side));
        compared || self.in_global_this(node)
    }

    fn combines_typeof_tests(&self, node: Node<'s>) -> bool {
        let mut pending = vec![node];
        let mut at = 0;
        while at < pending.len() {
            let each = pending[at];
            at += 1;
            if each.is("LogicalExpression") {
                pending.extend(each.node("left"));
                pending.extend(each.node("right"));
            } else if each.is("UnaryExpression") && operator_is(each, &["!"]) {
                pending.extend(each.node("argument"));
            } else if !self.is_typeof_test(each) {
                return false;
            }
        }
        true
    }

    fn is_hook_call(&self, node: Node<'s>) -> bool {
        let Some(callee) = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("Identifier"))
        else {
            return false;
        };
        let Some(name) = name_of(Some(callee)) else {
            return false;
        };
        let scope = self
            .scopes
            .find_by_name(&name, callee)
            .and_then(|symbol| self.scopes.scope_of(symbol));
        let top_level = scope.is_some_and(|(kind, _)| matches!(kind, ScopeKind::Module | ScopeKind::Global));
        let hook_name = name
            .strip_prefix("use")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase());
        node.list("arguments").is_empty()
            && top_level
            && hook_name
            && self.hooks.is_browser_test(&name, self.path, self.program)
    }

    fn browser_flag(&self, node: Node<'s>) -> bool {
        if !node.is("Identifier") || !names_value(node) {
            return false;
        }
        let Some(declarator) = defs(self.scopes, node).first().map(|definition| definition.node) else {
            return false;
        };
        let declaration = declarator.parent().filter(|parent| parent.is("VariableDeclaration"));
        let is_const = declaration.is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
        let Some(init) = declarator
            .node("init")
            .filter(|_| declarator.is("VariableDeclarator") && is_const)
        else {
            return false;
        };
        let top_level = declaration
            .and_then(|declaration| declaration.parent())
            .is_some_and(|parent| parent.is("Program"));
        if top_level {
            self.combines_typeof_tests(init)
        } else {
            self.is_hook_call(init)
        }
    }

    /// `testsBrowser`.
    pub fn tests_browser(&self, node: Node<'s>) -> bool {
        own_nodes(node)
            .into_iter()
            .any(|each| self.is_typeof_test(each) || self.browser_flag(each) || self.is_hook_call(each))
    }
}

fn names_value(node: Node) -> bool {
    let Some(parent) = node.parent() else { return true };
    let property_name = (parent.is("MemberExpression") && parent.node("property") == Some(node))
        || (parent.is("Property") && parent.node("key") == Some(node));
    !(property_name && !parent.flag("computed"))
}
