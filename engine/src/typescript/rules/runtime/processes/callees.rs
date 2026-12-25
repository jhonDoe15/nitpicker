//! `process-callees.mts`: the process function a callee names, `util.promisify` wrappers and `.sync` forms included.
use super::bindings::{is_promisify, promisified_name};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, imported_callee_name};

const SYNC_TEMPLATE: &str = "$sync";
const TEMPLATE_TAGS: [&str; 4] = ["execa", "execaSync", "$", SYNC_TEMPLATE];

fn sync_member(name: &str) -> Option<&'static str> {
    match name {
        "spawn" => Some("spawnSync"),
        "execa" => Some("execaSync"),
        "$" => Some(SYNC_TEMPLATE),
        _ => None,
    }
}

/// `displayName`.
pub fn display_name(method: &str) -> &str {
    if method == SYNC_TEMPLATE { "$.sync" } else { method }
}

fn sync_member_method(callee: Node, bindings: &ModuleBindings) -> Option<String> {
    let named = callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| matches!(name.as_ref(), "sync" | "s"));
    let object = callee.node("object").filter(|_| named)?;
    sync_member(&imported_callee_name(object, bindings)?).map(str::to_string)
}

/// `calleeMethod`: the function a callee stands for, by the name the module gave it.
pub fn callee_method(callee: Node, bindings: &ModuleBindings) -> Option<String> {
    if callee.is("CallExpression") && callee.node("callee").is_some_and(is_promisify) {
        return promisified_name(callee, bindings);
    }
    sync_member_method(callee, bindings).or_else(|| imported_callee_name(callee, bindings))
}

/// `promisifiedBinding`: the bindings with the `const name = promisify(wrapped)` of a declarator added.
pub fn promisified_binding(declarator: Node, bindings: &ModuleBindings) -> Option<(String, String)> {
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    let init = declarator
        .node("init")
        .filter(|init| init.is("CallExpression") && init.node("callee").is_some_and(is_promisify))?;
    Some((id.name()?.into_owned(), promisified_name(init, bindings)?))
}

/// `templateTag`: the method of a tagged template tag (`execa\`...\``, `execa(options)\`...\``) and its call.
pub fn template_tag<'v>(tag: Node<'v>, bindings: &ModuleBindings) -> Option<(String, Option<Node<'v>>)> {
    let called = tag.is("CallExpression");
    let method = callee_method(if called { tag.node("callee")? } else { tag }, bindings)?;
    TEMPLATE_TAGS
        .contains(&method.as_str())
        .then(|| (method, called.then_some(tag)))
}
