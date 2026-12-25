//! `no-type-lookup-per-node`: a type-checker lookup made for every node of a tree walk before a syntax-only test that
//! could skip the node. Ported from `type-lookups/no-type-lookup-per-node.mts`; the rule is syntax-only.
mod filters;
mod syntax_tests;
mod walks;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use filters::{declared_name, filters_by_outer_collection, is_inner_loop_exit};
use std::borrow::Cow;
use syntax_tests::{TestScope, is_syntax_only};
use walks::enclosing_walk;

const RULE: &str = "no-type-lookup-per-node";
const LOOKUPS: [&str; 3] = ["getSymbolAtLocation", "getTypeAtLocation", "getTypeOfSymbolAtLocation"];

const BEFORE_TEST: &str = "`{method}` runs in this {walk} before a syntax-only test that can skip the node without using the answer, so every node the test skips is type-checked for nothing. Type lookups are lazy, so asking about every node type-checks most of the program. Move the test before the lookup. An exception fits only when nearly every visited node passes the test.";
const BEFORE_NAME_FILTER: &str = "`{method}` runs for every node this {walk} reaches, and its answer is only looked up in a collection built before the walk, so the wanted names are known up front. Type lookups are lazy, so asking about every node type-checks most of the program. Keep a set of the wanted names and test the node's name against it before the lookup. An exception fits only when nearly every visited node has a wanted name.";

fn lookup_method(call: Node<'_>) -> Option<String> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    let name = property.name()?;
    LOOKUPS.contains(&name.as_ref()).then(|| name.into_owned())
}

fn innermost(statement: Node) -> Node {
    let mut current = statement;
    while current.is("BlockStatement") {
        let body = current.nodes("body");
        match body.as_slice() {
            [only] => current = *only,
            _ => break,
        }
    }
    current
}

fn is_exit(statement: Node) -> bool {
    matches!(innermost(statement).kind(), "ReturnStatement" | "ContinueStatement")
}

fn exit_value(statement: Node) -> Option<Node> {
    let inner = innermost(statement);
    if inner.is("ReturnStatement") {
        inner.node("argument")
    } else {
        None
    }
}

fn following_statements(declarator: Node) -> Vec<Node> {
    let Some(declaration) = declarator.parent() else {
        return Vec::new();
    };
    let Some(block) = declaration
        .parent()
        .filter(|block| block.is("BlockStatement") || block.is("Program"))
    else {
        return Vec::new();
    };
    let body = block.nodes("body");
    let index = body
        .iter()
        .position(|statement| *statement == declaration)
        .map_or(0, |at| at + 1);
    body[index..]
        .iter()
        .copied()
        .filter(|statement| !statement.is("ImportDeclaration"))
        .collect()
}

fn is_cheap_declaration(scope: &TestScope, statement: Node) -> bool {
    statement.is("VariableDeclaration")
        && statement.text("kind").as_deref() == Some("const")
        && statement.nodes("declarations").into_iter().all(|declarator| {
            declarator.node("id").is_some_and(|id| id.is("Identifier"))
                && declarator.node("init").is_some_and(|init| is_syntax_only(scope, init))
        })
}

fn early_test_after(scope: &TestScope, declarator: Node) -> bool {
    if is_inner_loop_exit(declarator, scope.walk.body) {
        return false;
    }
    for statement in following_statements(declarator) {
        if is_cheap_declaration(scope, statement) {
            continue;
        }
        if !statement.is("IfStatement") || statement.node("alternate").is_some() {
            return false;
        }
        let Some(consequent) = statement.node("consequent") else {
            return false;
        };
        let value = exit_value(consequent);
        return is_exit(consequent)
            && statement.node("test").is_some_and(|test| is_syntax_only(scope, test))
            && value.is_none_or(|value| is_syntax_only(scope, value));
    }
    false
}

fn finding<'v>(scopes: &Scopes<'_, 'v>, walk: &walks::Walk<'v>, call: Node<'v>, method: &str) -> Option<&'static str> {
    let declarator = declared_name(call);
    let lookup_name = declarator
        .and_then(|declarator| declarator.node("id"))
        .filter(|id| id.is("Identifier"))
        .and_then(|id| id.name())
        .map(Cow::into_owned);
    let scope = TestScope {
        scopes,
        walk,
        lookup_name,
    };
    if declarator.is_some_and(|declarator| early_test_after(&scope, declarator)) {
        return Some(BEFORE_TEST);
    }
    (method == "getSymbolAtLocation" && filters_by_outer_collection(&scope, call)).then_some(BEFORE_NAME_FILTER)
}

pub fn no_type_lookup_per_node(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(method) = lookup_method(call) else { continue };
        let Some(walk) = enclosing_walk(call) else { continue };
        if let Some(template) = finding(scopes, &walk, call, &method) {
            found.push((call, template.replace("{method}", &method).replace("{walk}", walk.word)));
        }
    }
    for (call, message) in found {
        context.report_range(RULE, call.start(), Some(call.end()), message);
    }
}
