//! `react-no-leaked-effect-resource` (= effect-resources.mts and the rule): sockets, workers, observers and position
//! watches an effect opens and never closes, and `requestAnimationFrame` loops nothing cancels.
mod frame_loops;
mod opened;

use super::argument;
use crate::typescript::rules::Context;
use crate::typescript::rules::react::{defs_of, is_effect_callback, name_of, runs_once};
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "react-no-leaked-effect-resource";
const TYPE_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "ChainExpression",
];
const GLOBAL_OBJECTS: [&str; 3] = ["window", "globalThis", "self"];
const ENDLESS_FRAME_LOOP: &str = "This `requestAnimationFrame` loop schedules itself again on every frame and nothing in the effect cancels it, so it keeps running after the component unmounts. Keep the frame id and return a cleanup that calls `cancelAnimationFrame(id)`.";

static APP_MOUNT: LazyLock<Regex> = LazyLock::new(|| {
    let pattern = format!(
        r"(?-u:\b)(?:createRoot|hydrateRoot){SPACE}*\(|(?-u:\b)ReactDOM\.render{SPACE}*\(|(?-u:\b)registerComponent{SPACE}*\("
    );
    Regex::new(&pattern).expect("pattern")
});

/// `isUnbound`: the name has no variable with a definition.
pub fn is_unbound(scopes: &Scopes, identifier: Node) -> bool {
    defs_of(scopes, identifier).unwrap_or_default().is_empty()
}

/// `globalName`: an unbound name, or a plain member of an unbound `window`, `globalThis` or `self`.
pub fn global_name(scopes: &Scopes, node: Node) -> Option<String> {
    let plain = unwrap(node, TYPE_WRAPPERS);
    if plain.is("Identifier") {
        return if is_unbound(scopes, plain) {
            name_of(Some(plain))
        } else {
            None
        };
    }
    let object = plain
        .node("object")
        .filter(|object| plain.is("MemberExpression") && !plain.flag("computed") && object.is("Identifier"))?;
    let global =
        name_of(Some(object)).is_some_and(|name| GLOBAL_OBJECTS.contains(&name.as_str())) && is_unbound(scopes, object);
    plain
        .node("property")
        .filter(|property| global && property.is("Identifier"))
        .and_then(|property| name_of(Some(property)))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mounts_app = APP_MOUNT.is_match(text);
    let mut found: Vec<(Node, String)> = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(effect) = argument(call, 0).filter(|effect| is_effect_callback(scopes, *effect)) else {
            continue;
        };
        let Some(body) = effect.node("body").filter(|body| body.is("BlockStatement")) else {
            continue;
        };
        if mounts_app && runs_once(call) {
            continue;
        }
        for leak in opened::leaked_resources(scopes, text, body) {
            let message = format!(
                "`{}` is opened in this effect and never closed: it stays open after the component unmounts and keeps calling into a component that is gone, and every further run of the effect opens another one. Keep the handle and return a cleanup that calls `{}`. An exception fits only when the resource closes itself or must outlive the component.",
                leak.resource, leak.close
            );
            found.push((leak.node, message));
        }
        found.extend(
            frame_loops::endless_frame_loops(scopes, text, effect)
                .into_iter()
                .map(|node| (node, ENDLESS_FRAME_LOOP.to_string())),
        );
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
