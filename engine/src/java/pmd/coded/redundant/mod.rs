//! Ports of PMD's code style rules about code that says nothing: modifiers the language implies and empty
//! control statements.
mod catches;
mod empty;
mod modifiers;
mod parens;

pub(crate) use parens::{Need, needs};

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "UnnecessaryModifierRule" => modifiers::unnecessary_modifier,
        "EmptyControlStatementRule" => empty::empty_control_statement,
        "IdenticalCatchBranchesRule" => catches::identical_catch_branches,
        "UselessParenthesesRule" => parens::useless_parentheses,
        _ => return None,
    })
}
