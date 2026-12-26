//! The git command a child process call is given as an argument list.
use crate::git_commands::{GitCommand, Verdict, classify};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::option_lookup::static_text;
use crate::typescript::rules::support::view::Node;

/// The git command of an argument list, when the list is written out or stands for a constant one.
pub fn of_list<'v>(env: Env<'_, '_, 'v>, list: Option<Node<'v>>) -> GitCommand {
    let resolved = env.resolve_constant(list).filter(|list| list.is("ArrayExpression"));
    let Some(list) = resolved else {
        return GitCommand {
            verdict: Verdict::Unknown,
            moved: false,
        };
    };
    let words: Vec<Option<String>> = list
        .nodes("elements")
        .into_iter()
        .map(|element| static_text(env, Some(element)))
        .collect();
    classify(&words)
}
