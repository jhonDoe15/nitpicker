//! `sources/child-close.mts`: whether an identifier is a child process started by `node:child_process`, which emits
//! `close` also after it fails to start.
use super::member_name;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const PROCESS_MODULES: [&str; 2] = ["child_process", "node:child_process"];
const STARTERS: [&str; 3] = ["execFile", "fork", "spawn"];

fn import_of<'v>(env: Env<'_, '_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let definition = env
        .first_def(identifier)
        .filter(|definition| definition.kind == DefKind::ImportBinding)?;
    let source = definition.node.parent()?.node("source")?.text("value")?;
    PROCESS_MODULES.contains(&source.as_ref()).then_some(definition.node)
}

fn is_starter<'v>(env: Env<'_, '_, 'v>, callee: Node<'v>) -> bool {
    if callee.is("Identifier") {
        let imported = import_of(env, callee)
            .filter(|specifier| specifier.is("ImportSpecifier"))
            .and_then(|specifier| specifier.node("imported"));
        return imported
            .and_then(|imported| imported.name())
            .is_some_and(|name| STARTERS.contains(&name.as_ref()));
    }
    callee.is("MemberExpression")
        && member_name(callee).is_some_and(|name| STARTERS.contains(&name.as_str()))
        && callee
            .node("object")
            .filter(|object| object.is("Identifier"))
            .is_some_and(|object| import_of(env, object).is_some())
}

pub fn is_started_process<'v>(env: Env<'_, '_, 'v>, identifier: Node<'v>) -> bool {
    if !identifier.is("Identifier") {
        return false;
    }
    let Some(declarator) = env
        .first_def(identifier)
        .map(|definition| definition.node)
        .filter(|node| node.is("VariableDeclarator"))
    else {
        return false;
    };
    let constant = declarator
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .is_some_and(|kind| kind == "const");
    constant
        && declarator
            .node("init")
            .filter(|init| init.is("CallExpression"))
            .and_then(|init| init.node("callee"))
            .is_some_and(|callee| is_starter(env, callee))
}
