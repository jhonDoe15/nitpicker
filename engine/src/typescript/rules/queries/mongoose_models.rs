//! `mongoose-models.mts`: the pages of a model that `model(...)` of Mongoose makes, skipped into with no `sort`.
use super::chains::{Step, expanded_chain, step_names};
use crate::typescript::rules::database::modules::{ModuleScope, root_name};
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::security_values::{call_name, member_name, static_key, unwrapped};
use crate::typescript::rules::support::view::Node;

const MONGOOSE: &str = "mongoose";
const ORDERING_STEPS: [&str; 5] = ["sort", "setOptions", "setQuery", "merge", "transform"];
const OPTIONS_INDEX: usize = 2;

fn creates_model(module: &ModuleScope, node: Node) -> bool {
    let call = unwrapped(node);
    let Some(callee) = call.node("callee").map(unwrapped).filter(|_| call.is("CallExpression")) else {
        return false;
    };
    if callee.is("Identifier") {
        let binding = root_name(callee).and_then(|name| module.binding(&name));
        return binding
            .is_some_and(|binding| binding.source == MONGOOSE && binding.imported.as_deref() == Some("model"));
    }
    call_name(call).as_deref() == Some("model") && module.sources().any(|source| source == MONGOOSE)
}

fn is_model<'s>(module: &ModuleScope<'_, '_, 's>, node: Node<'s>) -> bool {
    let Some(init) = module.initializer_of(node) else {
        return false;
    };
    ["||", "??"]
        .into_iter()
        .flat_map(|operator| operands_of(init, operator))
        .any(|operand| creates_model(module, operand))
}

fn is_find(name: Option<&str>) -> bool {
    name.is_some_and(|name| name.starts_with("find"))
}

/// `unsortedModelPage`.
pub fn unsorted_model_page<'s>(module: &ModuleScope<'_, '_, 's>, node: Node<'s>) -> Option<Step<'s>> {
    let chain = expanded_chain(module.scopes, node, |root| is_model(module, root))?;
    if !is_model(module, chain.root) {
        return None;
    }
    let names = step_names(chain.steps.iter().chain(&chain.related));
    let has = |wanted: &str| names.iter().any(|name| name.as_deref() == Some(wanted));
    let finds = is_find(chain.steps.first().and_then(|step| step.name.as_deref())) || has("where");
    if !finds || ORDERING_STEPS.into_iter().any(has) {
        return None;
    }
    chain
        .steps
        .into_iter()
        .find(|step| step.name.as_deref() == Some("skip"))
}

/// `unsortedModelOption`.
pub fn unsorted_model_option<'s>(module: &ModuleScope<'_, '_, 's>, call: Node<'s>) -> Option<Node<'s>> {
    let callee = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"))?;
    let options = call
        .nodes("arguments")
        .get(OPTIONS_INDEX)
        .copied()
        .map(unwrapped)
        .filter(|options| options.is("ObjectExpression"))?;
    if !is_find(member_name(callee).as_deref()) || !is_model(module, unwrapped(callee.node("object")?)) {
        return None;
    }
    let properties = options.nodes("properties");
    let keys: Option<Vec<String>> = properties.iter().map(|property| static_key(*property)).collect();
    let keys = keys.filter(|keys| !keys.iter().any(|key| key == "sort"))?;
    keys.iter().position(|key| key == "skip").map(|index| properties[index])
}
