//! `table-names.mts`: the table a query reads or writes, and the name its columns are qualified with.
use super::{first_argument, named};
use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::queries::chains::Step;
use crate::typescript::rules::security_values::{call_name, member_name, string_value, unwrapped};
use crate::typescript::rules::support::view::Node;

const TABLE_STEPS: [&str; 3] = ["selectFrom", "from", "createQueryBuilder"];
const REPOSITORY_CALLS: [&str; 3] = ["getRepository", "getTreeRepository", "withRepository"];

fn is_repository_call(call: Node) -> bool {
    call.is("CallExpression") && call_name(call).is_some_and(|name| REPOSITORY_CALLS.contains(&name.as_str()))
}

fn made_from(call: Node) -> Option<Node> {
    if is_repository_call(call) { call.nodes("arguments").last().copied() } else { first_argument(call) }
}

/// `repositoryOf`: the call that gives the repository of an entity.
pub fn repository_of(node: Node) -> Option<Node> {
    Some(unwrapped(node)).filter(|target| is_repository_call(*target))
}

/// `tableName`: the last part of the name of a table, model or repository, through the call that makes the handle.
pub fn table_name(node: Option<Node>) -> Option<String> {
    let mut target = unwrapped(node?);
    while let Some(inner) = made_from(target).filter(|_| target.is("CallExpression")) {
        target = unwrapped(inner);
    }
    if let Some(text) = string_value(Some(target)) {
        let word = text.trim().split(char::is_whitespace).next().unwrap_or_default();
        return word.rsplit('.').next().map(str::to_string);
    }
    if target.is("MemberExpression") { member_name(target) } else { target.name().map(|name| name.into_owned()) }
}

/// `queriedTable`.
pub fn queried_table(steps: &[Step], root: Node) -> Option<String> {
    match steps.iter().find(|step| named(step, &TABLE_STEPS)) {
        None => table_name(Some(root)),
        Some(step) if named(step, &["createQueryBuilder"]) => table_name(Some(step.object)),
        Some(step) => table_name(first_argument(step.call)),
    }
}

/// `tableLabel`: the alias of a table text, or the source of a table object.
pub fn table_label(module: &ModuleScope, node: Option<Node>) -> Option<String> {
    let target = unwrapped(node?);
    if let Some(text) = string_value(Some(target)) {
        return Some(text.trim().rsplit(char::is_whitespace).next().unwrap_or_default().to_string());
    }
    (target.is("Identifier") || target.is("MemberExpression")).then(|| module.source(target).to_string())
}

/// `queriedNode`: the table a query names, before its alias or its text is read.
pub fn queried_node<'s>(steps: &[Step<'s>], root: Node<'s>) -> Option<Node<'s>> {
    match steps.iter().find(|step| named(step, &TABLE_STEPS)) {
        Some(step) => first_argument(step.call),
        None => first_argument(root).filter(|_| root.is("CallExpression")),
    }
}
