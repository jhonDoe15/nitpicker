//! `no-dropped-subscription-handle`: a subscription statement in a long-lived object whose returned handle is
//! dropped, so the listener is never removed.
use crate::typescript::rules::Context;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::runtime::lifecycles::scopes::{is_function, source_of};
use crate::typescript::rules::subscriptions::release_handle::is_release_handle;
use crate::typescript::rules::subscriptions::{bounded_receiver, owned_emitter, releasing_class, subscribing_name};

const RULE: &str = "no-dropped-subscription-handle";
const DROPPED: &str = "The handle returned by {{name}}(...) is dropped, so this listener is never removed and keeps the object alive and firing after its owner is gone. Keep the handle and release it on dispose: register it with the disposable store (`this._register(...)`, `store.add(...)`), assign it to a field that dispose() releases, or use `once`. An exception fits only when the emitter is owned by and dies with this object.";

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let source = context.file.text;
    let mut found = Vec::new();
    for statement in view.nodes().filter(|node| node.is("ExpressionStatement")) {
        let Some(expression) = statement.node("expression") else {
            continue;
        };
        let call = if expression.is("ChainExpression") {
            expression.node("expression")
        } else {
            Some(expression)
        };
        let Some(call) = call.filter(|call| call.is("CallExpression")) else {
            continue;
        };
        if subscribing_name(call).is_none() {
            continue;
        }
        let class_body = statement.ancestors().find(|ancestor| ancestor.is("ClassBody"));
        let module_level = class_body.is_none() && !statement.ancestors().any(is_function);
        let long_lived = module_level || class_body.is_some_and(releasing_class);
        let owned = class_body.is_some_and(|body| owned_emitter(body, call));
        if !long_lived || bounded_receiver(source, call) || owned {
            continue;
        }
        let dropped = is_release_handle(&mut types.borrow_mut(), call);
        if types.borrow().refused.is_some() {
            return;
        }
        if dropped {
            let callee = call.node("callee").map_or("", |callee| source_of(source, callee));
            found.push((call.start(), call.end(), interpolate(DROPPED, &[("name", callee)])));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
