//! `test-tsconfig-pins-lib-and-types`: a tsconfig a test writes with `JSON.stringify` whose `compilerOptions` do not
//! set `types` and `lib` (or `noLib`), with the missing options added where `compilerOptions` is a plain object.
use super::object_keys::collect_object_keys;
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::fixes::edits::{adding_property, is_plain_object, key_name};
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::whole_lists::json_text::is_named_member;

const RULE: &str = "test-tsconfig-pins-lib-and-types";
const MESSAGE: &str = "A tsconfig a test writes must set compilerOptions.types and compilerOptions.lib (or noLib), for example types: [] and lib: ['ES2022'], so tsc does not load every @types package and the full default lib.";

/// `pinsFix`.
fn pins_fix(context: &Context, compiler_options: Node) -> Option<Edit> {
    let object = compiler_options.node("value");
    if !is_plain_object(object) {
        return None;
    }
    let object = object?;
    let keys: Vec<Option<String>> = object.nodes("properties").into_iter().map(key_name).collect();
    let has = |name: &str| keys.iter().any(|key| key.as_deref() == Some(name));
    let mut missing = Vec::new();
    if !has("types") {
        missing.push("types: []");
    }
    if !(has("lib") || has("noLib")) {
        missing.push("lib: ['ES2022']");
    }
    if missing.is_empty() {
        None
    } else {
        adding_property(context, object, &missing.join(", "))
    }
}

/// `isVirtualFileEntry`: the config is the content of an absolute path in an in-memory file map, which has no
/// `node_modules` to load type packages from.
fn is_virtual_file_entry(call: Node) -> bool {
    let Some(parent) = call.parent().filter(|parent| parent.is("Property")) else {
        return false;
    };
    let key = parent.node("key").filter(|key| key.is("Literal"));
    parent
        .node("value")
        .is_some_and(|value| value.start() == call.start() && value.end() == call.end())
        && key
            .and_then(|key| key.text("value"))
            .is_some_and(|value| value.starts_with('/'))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found: Vec<(Node, Fixes)> = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        if !is_named_member(call.node("callee"), "JSON", "stringify") || is_virtual_file_entry(call) {
            continue;
        }
        let config = resolve_constant(scopes, call.nodes("arguments").first().copied());
        let Some(config) = config.filter(|config| config.is("ObjectExpression")) else {
            continue;
        };
        let compiler_options = config
            .nodes("properties")
            .into_iter()
            .find(|property| property.is("Property") && key_name(*property).as_deref() == Some("compilerOptions"));
        let Some(compiler_options) = compiler_options else {
            continue;
        };
        let (keys, complete) = collect_object_keys(scopes, compiler_options.node("value"), key_name);
        if !complete || keys.contains("noLib") || (keys.contains("types") && keys.contains("lib")) {
            continue;
        }
        found.push((
            compiler_options,
            Fixes::fix(pins_fix(context, compiler_options).into_iter().collect()),
        ));
    }
    for (property, fixes) in found {
        context.report_fixing(
            RULE,
            (property.start(), Some(property.end())),
            MESSAGE.to_string(),
            &fixes,
        );
    }
}
