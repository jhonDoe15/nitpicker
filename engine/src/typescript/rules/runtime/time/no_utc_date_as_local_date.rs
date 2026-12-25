//! `no-utc-date-as-local-date`: the UTC date cut out of `toISOString()` used as the calendar date of the user.
//! Ported from `no-utc-date-as-local-date.mts`.
use super::date_uses::{Use, date_use_of};
use super::utc_date_texts::is_utc_today;
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-utc-date-as-local-date";

fn use_text(date_use: Use) -> &'static str {
    match date_use {
        Use::State => "the first value of component or form state",
        Use::Input => "a value of a date input",
        Use::Fallback => "the value for a date that was not given",
    }
}

fn held_in(node: Node) -> Option<Node> {
    let holder = node
        .parent()
        .filter(|holder| holder.is("VariableDeclarator") && holder.node("init") == Some(node))?;
    let constant = holder.parent()?.text("kind").as_deref() == Some("const");
    holder.node("id").filter(|id| constant && id.is("Identifier"))
}

fn first_use<'v>(env: Env<'_, '_, 'v>, name: Node<'v>) -> Option<Use> {
    let variable = env.scopes.declared_named(name)?;
    env.scopes
        .references(variable)
        .into_iter()
        .filter(|reference| reference.identifier != name)
        .find_map(|reference| date_use_of(reference.identifier))
}

fn message(date_use: Use) -> String {
    format!(
        "`toISOString()` is in UTC, so this is the calendar date in UTC, used here as {}: for part of every day it is yesterday or tomorrow for the person who reads or enters the date (already tomorrow in the evening in the Americas, still yesterday in the morning in Asia). Format the date in their time zone instead: `new Intl.DateTimeFormat(\"en-CA\").format(new Date())` gives the local `YYYY-MM-DD` in a browser or command line tool (pass `timeZone` on a server), or use `format(new Date(), \"yyyy-MM-dd\")` of the date library in use. An exception fits only when the day is meant to change at midnight UTC.",
        use_text(date_use)
    )
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for node in view
        .nodes()
        .filter(|node| matches!(node.kind(), "CallExpression" | "MemberExpression"))
    {
        if !is_utc_today(env, node) {
            continue;
        }
        let date_use = match held_in(node) {
            Some(held) => first_use(env, held),
            None => date_use_of(node),
        };
        if let Some(date_use) = date_use {
            found.push((node.start(), node.end(), message(date_use)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
