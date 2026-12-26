//! `no-stat-per-listed-entry`: a stat of every entry of a directory listing only to learn its kind. Ported from
//! `no-stat-per-listed-entry.mts`.
use super::listed::{called_name, listed_entry};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::repeated_work::calls::is_fs_call;
use crate::typescript::rules::repeated_work::text_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const RULE: &str = "no-stat-per-listed-entry";
const STATS: &[&str] = &["lstat", "lstatSync", "stat", "statSync"];
const KIND_TESTS: &[&str] = &["isDirectory", "isFile", "isSymbolicLink"];

fn outer_value(call: Node) -> Node {
    call.parent()
        .filter(|parent| parent.is("AwaitExpression"))
        .unwrap_or(call)
}

fn is_kind_test(value: Node) -> bool {
    let Some(member) = value
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(value))
    else {
        return false;
    };
    KIND_TESTS.contains(&member_name(member).unwrap_or_default().as_str())
        && member
            .parent()
            .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(member))
}

fn ends_with_entry(path: Node, entry: &str) -> bool {
    if is_identifier(Some(path), entry) {
        return true;
    }
    match path.kind() {
        "CallExpression" => is_identifier(path.list("arguments").last().copied().flatten(), entry),
        "TemplateLiteral" => {
            let last_quasi = path.nodes("quasis").last().copied();
            let cooked = last_quasi.and_then(|quasi| match quasi.get("value") {
                crate::typescript::rules::support::view::Value::Node(index) => {
                    quasi.view.at(index).text("cooked").map(Cow::into_owned)
                }
                _ => None,
            });
            is_identifier(path.nodes("expressions").last().copied(), entry) && cooked.as_deref() == Some("")
        }
        "BinaryExpression" => is_identifier(path.node("right"), entry),
        _ => false,
    }
}

fn only_kind_tests(scopes: &Scopes, value: Node) -> bool {
    if is_kind_test(value) {
        return true;
    }
    let declarator = value
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator") && declarator.node("init") == Some(value));
    declarator.is_some_and(|declarator| every_use(scopes, declarator, is_kind_test))
}

/// Whether the declared name is used at all, and each use passes the test.
pub fn every_use(scopes: &Scopes, declarator: Node, accepts: fn(Node) -> bool) -> bool {
    let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else {
        return false;
    };
    let Some(symbol) = variable_of(scopes, id) else {
        return false;
    };
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let uses: Vec<Node> = scopes
        .references(symbol)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| !names.contains(identifier))
        .collect();
    !uses.is_empty() && uses.into_iter().all(accepts)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(path) = call.list("arguments").first().copied().flatten() else {
            continue;
        };
        let Some(callee) = call.node("callee") else { continue };
        if !STATS.contains(&called_name(callee).unwrap_or_default().as_str())
            || !is_fs_call(scopes, callee)
            || !only_kind_tests(scopes, outer_value(call))
        {
            continue;
        }
        let Some(entry) = listed_entry(scopes, call).and_then(|entry| entry.name()) else {
            continue;
        };
        if ends_with_entry(path, &entry) {
            let message = format!(
                "`{}` asks the file system about every entry of this directory listing, one system call per entry, \
                 only to learn its \
                 kind. List with `{{ withFileTypes: true }}` and ask the entry itself (`entry.isDirectory()`, `entry.isFile()`); keep a \
                 stat only for a symbolic link you follow on purpose.",
                text_of(text, callee)
            );
            found.push((call, message));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
