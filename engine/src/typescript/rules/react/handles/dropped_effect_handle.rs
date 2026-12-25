//! `react-no-dropped-effect-handle`: an effect that neither returns nor calls the handle a subscription gives
//! back leaves the listener registered after the component unmounts.
use super::dropped_calls::unreleased_calls;
use crate::typescript::rules::Context;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::react::is_effect_callback;
use crate::typescript::rules::subscriptions::release_handle::is_release_handle;
use crate::typescript::rules::subscriptions::{bounded_receiver, subscribing_name};

const RULE: &str = "react-no-dropped-effect-handle";
const DROPPED: &str = "The handle returned by {{name}}(...) is dropped, so the listener stays registered after the component unmounts and every run of the effect adds another one. The effect returns no cleanup: return the handle as the cleanup (`useEffect(() => {{name}}(...), [...])`) or call it in a cleanup the effect returns. An exception fits only when the source dies with the component.";
const UNUSED: &str = "`{{handle}}` keeps the handle returned by {{name}}(...) but the effect returns no cleanup and never calls or closes it, so the listener stays registered after the component unmounts and every run of the effect adds another one. Return a cleanup that releases `{{handle}}`. An exception fits only when the source dies with the component.";

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let text = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(effect) = call.list("arguments").first().copied().flatten() else {
            continue;
        };
        let body = effect.node("body").filter(|body| body.is("BlockStatement"));
        let Some(body) = body.filter(|_| is_effect_callback(scopes, effect)) else {
            continue;
        };
        for dropped in unreleased_calls(scopes, body) {
            let Some(name) = subscribing_name(dropped.call) else {
                continue;
            };
            if name.starts_with("register") || bounded_receiver(text, dropped.call) {
                continue;
            }
            let released = is_release_handle(&mut types.borrow_mut(), dropped.call);
            if types.borrow().refused.is_some() {
                return;
            }
            if !released {
                continue;
            }
            let callee = dropped
                .call
                .node("callee")
                .map_or("", |callee| &text[callee.start() as usize..callee.end() as usize]);
            let handle = dropped
                .kept
                .and_then(|kept| kept.name())
                .map(|name| name.into_owned())
                .unwrap_or_default();
            let template = if dropped.kept.is_none() { DROPPED } else { UNUSED };
            let message = interpolate(template, &[("name", callee), ("handle", &handle)]);
            found.push((dropped.call.start(), dropped.call.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
