//! Work over a list that the run knows to be empty: the loop, `list.forEach(..)` and `Promise.all(list.map(..))` do
//! nothing for it.
use super::File;
use super::conditions::{COUNTS, Conditions, atom, bare, plain_text};
use super::flags::AT_ONCE;
use super::run::state::State;
use crate::typescript::rules::handlers::walk::named_member;
use crate::typescript::rules::logic_terms::logical;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const JOINERS: [&str; 2] = ["Promise.all", "Promise.allSettled"];

/// Whether the list has nothing in it on this way. A list that is missing makes the work throw, so it is not empty.
fn is_empty<'s>(file: &File<'_, '_, 's>, list: Node<'s>, state: &State) -> bool {
    let list = bare(list);
    if !list.is("Identifier") && !list.is("MemberExpression") {
        return false;
    }
    let shown = plain_text(file.text, list);
    let conditions = Conditions { file };
    let held = COUNTS.iter().any(|count| {
        let counted = format!("{shown}{count}");
        let filled = logical(Some("&&"), vec![atom(&shown), atom(&counted)]);
        conditions.settled(&filled, &HashSet::from([shown.clone(), counted]), state) == Some(false)
    });
    held && conditions.verdict(list, state) != Some(false)
}

/// The list a loop goes through: `for (const row of rows)`, `for (let i = 0; i < rows.length; i++)`.
fn looped<'s>(statement: Node<'s>) -> Option<Node<'s>> {
    if !statement.is("ForStatement") {
        return statement
            .node("right")
            .filter(|_| statement.is("ForOfStatement") || statement.is("ForInStatement"));
    }
    let test = statement
        .node("test")
        .filter(|test| test.text("operator").as_deref() == Some("<"))?;
    let count = test
        .node("right")
        .map(bare)
        .filter(|count| named_member(*count).as_deref() == Some("length"))?;
    count.node("object")
}

pub fn has_no_rounds<'s>(file: &File<'_, '_, 's>, statement: Node<'s>, state: &State) -> bool {
    looped(statement).is_some_and(|list| is_empty(file, list, state))
}

/// Whether the call only does something for each entry of an empty list.
pub fn is_over_nothing<'s>(file: &File<'_, '_, 's>, call: Node<'s>, state: &State) -> bool {
    let Some(callee) = call.node("callee").map(bare).filter(|_| call.is("CallExpression")) else {
        return false;
    };
    if JOINERS.contains(&plain_text(file.text, callee).as_str()) {
        return call
            .nodes("arguments")
            .first()
            .is_some_and(|first| is_over_nothing(file, bare(*first), state));
    }
    let goes_through = named_member(callee).is_some_and(|name| AT_ONCE.contains(&name.as_str()));
    goes_through && callee.node("object").is_some_and(|list| is_empty(file, list, state))
}
