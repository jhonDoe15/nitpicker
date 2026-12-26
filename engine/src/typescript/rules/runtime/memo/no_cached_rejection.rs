//! `no-cached-rejection`: a cached promise must be cleared when its attempt rejects, and only while it still holds
//! that attempt.
use super::bindings::{cache_binding, is_guarded};
use super::clears::{checks_identity, rejection_clears};
use super::keyed::KeyedCaches;
use crate::typescript::rules::Context;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::runtime::lifecycles::scopes::is_function;

const RULE: &str = "no-cached-rejection";
const KEPT: &str = "{{name}} caches a promise and returns it on later calls, but nothing clears it when the attempt rejects, so every later call replays the first failure instead of trying again. Clear it in a catch, only while it still holds this attempt: `const attempt = start(); {{name}} = attempt; try { return await attempt; } catch (error) { if ({{name}} === attempt) { {{name}} = undefined; } throw error; }`. An exception fits only when keeping the first failure is intended (a startup-only cache).";
const STALE: &str = "{{name}} is cleared after a rejection without checking that it still holds the failed attempt, so a late failure of an old attempt wipes the newer attempt. Keep the attempt in a variable and clear only if it matches: `if ({{name}} === attempt) { {{name}} = undefined; }`. An exception fits only when keeping the first failure is intended (a startup-only cache).";
const KEPT_PER_KEY: &str = "{{name}} keeps one promise per key and returns it on later calls, but nothing removes the entry when the attempt rejects, so every later call for that key gets the first failure instead of trying again. Remove the entry in a catch: `const attempt = start(key); {{name}}.set(key, attempt); try { return await attempt; } catch (error) { {{name}}.delete(key); throw error; }`. An exception fits only when a failure is meant to be remembered.";

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let source = context.file.text;
    let mut found = Vec::new();
    for assignment in view.nodes().filter(|node| node.is("AssignmentExpression")) {
        let Some(binding) = cache_binding(scopes, source, assignment) else {
            continue;
        };
        let Some(function) = assignment.ancestors().find(|ancestor| is_function(*ancestor)) else {
            continue;
        };
        let Some(right) = assignment.node("right") else {
            continue;
        };
        let thenable = {
            let mut types = types.borrow_mut();
            let handle = types.handle_at(None, right.start(), right.end());
            handle.is_some_and(|handle| types.is_thenable_at(&handle))
        };
        if types.borrow().refused.is_some() {
            return;
        }
        if !thenable || !is_guarded(source, &binding, function, assignment) {
            continue;
        }
        let clears = rejection_clears(source, function, &binding);
        let data = [("name", binding.text.as_str())];
        match clears.first() {
            None => found.push((assignment.start(), assignment.end(), interpolate(KEPT, &data))),
            Some(first) if !clears.iter().any(|clear| checks_identity(source, *clear, &binding)) => {
                found.push((first.start(), first.end(), interpolate(STALE, &data)));
            }
            Some(_) => {}
        }
    }
    let mut keyed = KeyedCaches::new(source, scopes, types);
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let kept = keyed.kept_failure(call);
        if types.borrow().refused.is_some() {
            return;
        }
        if let Some(name) = kept {
            found.push((
                call.start(),
                call.end(),
                interpolate(KEPT_PER_KEY, &[("name", name.as_str())]),
            ));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
