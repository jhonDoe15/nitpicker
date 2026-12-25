//! Functions of the project that close what the work uses, or give it back.
use super::stops::{CLOSING, is_closing};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::wait::{Wait, Work};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

/// Helpers that hand the thing on to helpers.
const MAX_HANDS: usize = 4;

/// `closeQuietly(client)` or `closeAll()`: a function of the project that closes what the work uses.
pub fn closes_by_helper<'w>(world: &World<'w>, region: At<'w>, work: &Work<'w>, wait: &Wait<'w>) -> bool {
    static CLOSES: LazyLock<Regex> = LazyLock::new(|| {
        let verbs = CLOSING.map(|verb| verb.trim_start_matches('$')).join("|");
        let named = verbs
            .split('|')
            .map(|verb| format!("{}{}", verb[..1].to_uppercase(), &verb[1..]));
        let inner = named.collect::<Vec<String>>().join("|");
        Regex::new(&format!(
            r"^(?:{verbs}|discard)(?:[^a-z]|$)|[a-z](?:{inner}|Discard)(?:[^a-z]|$)"
        ))
        .expect("pattern")
    });
    let mut used = work.body.unwrap_or(work.site).names();
    used.extend(work.kept);
    region
        .all()
        .filter(|at| matches!(at.kind(), AstKind::CallExpression(_)))
        .any(|call| {
            let is_given = |given: At<'w>| given.name().is_some_and(|given| used.contains(&given));
            let is_read = || match world.callee(call) {
                Callee::Own(function) => used.iter().any(|name| function.reads(*name)),
                _ => false,
            };
            !is_left_out(call, wait)
                && (CLOSES.is_match(call.called()) && (call.arguments().into_iter().any(is_given) || is_read())
                    || world.ends_given(call, &used, 0))
        })
}

/// `if (connected) client.close()`, where only a success of the wait sets `connected`.
pub fn is_left_out(call: At, wait: &Wait) -> bool {
    call.ancestors().take_while(|above| !above.is_function()).any(|above| {
        let AstKind::IfStatement(it) = above.kind() else {
            return false;
        };
        let Some(flag) = above
            .to(&it.test)
            .name()
            .filter(|_| above.to(&it.consequent).holds(call))
        else {
            return false;
        };
        let sets: Vec<At> = flag
            .uses()
            .into_iter()
            .map(At::parent)
            .filter(|set| matches!(set.kind(), AstKind::AssignmentExpression(_)))
            .collect();
        let starts_empty = [" = false", " = null", " = undefined"]
            .iter()
            .any(|none| flag.declaration().text().ends_with(none));
        starts_empty && !sets.is_empty() && sets.iter().all(|set| set.span().end > wait.at.span().end)
    })
}

impl<'w> World<'w> {
    /// `giveUp(client)`, whose body calls `client.destroy()`, whatever its name is. It may hand the client on.
    fn ends_given(&self, call: At<'w>, used: &[Name<'w>], hands: usize) -> bool {
        let Callee::Own(function) = self.callee(call) else {
            return false;
        };
        if hands > MAX_HANDS || !self.step(1) {
            return false;
        }
        let mut names: Vec<Name<'w>> = used.iter().copied().filter(|name| function.reads(*name)).collect();
        for (parameter, given) in function.parameters().into_iter().zip(call.arguments()) {
            if given.names().iter().any(|name| used.contains(name)) {
                let bound = parameter
                    .all()
                    .filter(|at| matches!(at.kind(), AstKind::BindingIdentifier(_)));
                names.extend(bound.filter_map(At::name));
            }
        }
        if names.is_empty() {
            return false;
        }
        let calls: Vec<At<'w>> = function
            .all()
            .filter(|at| matches!(at.kind(), AstKind::CallExpression(_)) && self.step(1))
            .collect();
        let late: Vec<Name<'w>> = calls
            .iter()
            .filter(|chain| chain.called() == "then" && is_of(**chain, &names))
            .filter_map(|chain| chain.argument(0)?.parameters().first()?.bound())
            .collect();
        names.extend(late);
        calls.into_iter().any(|inner| {
            (is_closing(inner.called()) || inner.called() == "release") && is_of(inner, &names)
                || self.ends_given(inner, &names, hands + 1)
        })
    }
}

/// Whether the object of a method call is one of these variables.
fn is_of(call: At, names: &[Name]) -> bool {
    let object = call.callee().and_then(At::member).map(|(object, _)| object.awaited());
    object.and_then(At::name).is_some_and(|name| names.contains(&name))
}
