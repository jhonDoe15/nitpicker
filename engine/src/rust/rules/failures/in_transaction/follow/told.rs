use super::super::scope::File;
use super::arms::asks_about_the_database;
use super::{Choice, Followed, Follower, Value};
use crate::rust::rules::support::{arguments, callee, receiver};

const COLLECTS: &[&str] = &[
    "push",
    "insert",
    "extend",
    "push_str",
    "push_back",
    "append",
    "add",
    "replace",
    "store",
    "fetch_add",
];
const EMPTY: &[&str] = &["0", "0.0", "\"\"", "[]", "&[]", "vec![]"];
const PLAIN_TYPES: &[&str] = &[
    "Vec", "String", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "Default", "Ok", "Cow",
];

fn tail_values(file: &File, branch: u32) -> Vec<u32> {
    let view = &file.view;
    match view.kind(branch) {
        "else_clause" => view
            .children(branch)
            .last()
            .map(|inner| tail_values(file, *inner))
            .unwrap_or_default(),
        "block" | "expression_statement" => {
            let last = view.children(branch).last().copied();
            let last = last.filter(|last| view.kind(branch) != "block" || file.is_tail(*last));
            last.map(|last| tail_values(file, last)).unwrap_or_default()
        }
        "if_expression" => {
            let sides = ["consequence", "alternative"]
                .into_iter()
                .filter_map(|side| view.field(branch, side));
            sides.flat_map(|side| tail_values(file, side)).collect()
        }
        "match_expression" => {
            let arms = view
                .field(branch, "body")
                .map(|body| view.children(body))
                .unwrap_or_default();
            let tails: Vec<u32> = arms
                .iter()
                .filter_map(|arm| view.field(*arm, "value"))
                .flat_map(|arm| tail_values(file, arm))
                .collect();
            let forgives = tails.iter().any(|tail| view.text(*tail).starts_with("Ok("));
            if forgives && asks_about_the_database(view.text(branch)) {
                vec![branch]
            } else {
                tails
            }
        }
        _ => vec![branch],
    }
}

fn is_handed_over(file: &File, value: u32) -> bool {
    let view = &file.view;
    let bare = match view.kind(value) {
        "try_expression" | "await_expression" => {
            return view
                .children(value)
                .first()
                .is_some_and(|inner| is_handed_over(file, *inner));
        }
        "call_expression" => value,
        _ => return false,
    };
    let is_plain = callee(view, bare).is_some_and(|name| name.starts_with(|first: char| first.is_ascii_lowercase()));
    let given = arguments(view, bare);
    is_plain
        && given.iter().any(|one| {
            let inner = if view.kind(*one) == "reference_expression" {
                view.children(*one).last()
            } else {
                Some(one)
            };
            inner.is_some_and(|inner| is_the_failure(file, *inner))
        })
}

fn is_a_value(file: &File, node: u32) -> Option<bool> {
    let view = &file.view;
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "function_item" => return Some(view.field(outer, "return_type").is_some()),
            "closure_expression" | "async_block" => return None,
            "expression_statement" if !file.is_tail(outer) => return Some(false),
            "block" if !file.is_tail(at) => return Some(false),
            "expression_statement"
            | "block"
            | "if_expression"
            | "else_clause"
            | "match_arm"
            | "match_block"
            | "match_expression" => at = outer,
            _ => return Some(true),
        }
    }
    Some(false)
}

fn is_empty(file: &File, value: u32) -> bool {
    let view = &file.view;
    let given = || {
        view.field(value, "arguments")
            .map(|list| view.children(list))
            .unwrap_or_default()
    };
    match view.kind(value) {
        "unit_expression" => true,
        "call_expression" => match callee(view, value).unwrap_or_default() {
            "Ok" => given().first().is_some_and(|inner| is_empty(file, *inner)),
            "new" | "default" => given().is_empty(),
            "with_capacity" => true,
            _ => false,
        },
        _ => EMPTY.contains(&view.text(value)),
    }
}

fn answers_early(file: &File, choice: &Choice) -> bool {
    let view = &file.view;
    let is_told = |branch: u32| {
        let last = view.children(branch).last().copied()?;
        let leaving = if view.kind(last) == "expression_statement" {
            *view.children(last).first()?
        } else {
            last
        };
        let value = *view
            .children(leaving)
            .first()
            .filter(|_| view.kind(leaving) == "return_expression")?;
        Some(tells(file, value))
    };
    choice.failed.iter().all(Option::is_none)
        && choice
            .worked
            .iter()
            .flatten()
            .any(|branch| is_told(*branch).unwrap_or_default())
}

pub fn answers(file: &File, node: u32, choice: &Choice) -> bool {
    let view = &file.view;
    let leaves = |branch: u32| {
        view.below(branch).any(|inner| {
            let text = view.text(inner);
            let is_return = view.kind(inner) == "return_expression";
            is_return
                && view
                    .children(inner)
                    .first()
                    .is_some_and(|value| !is_empty(file, *value))
                || view.kind(inner) == "try_expression"
                || view.kind(inner) == "macro_invocation"
                    && ["panic", "bail", "unreachable", "anyhow::bail"]
                        .iter()
                        .any(|name| text.starts_with(name))
        })
    };
    let is_used = is_a_value(file, node);
    let gives = |branch: u32| {
        let is_given = |tail: u32| is_used.unwrap_or(view.kind(tail) != "call_expression");
        tail_values(file, branch)
            .into_iter()
            .any(|tail| is_given(tail) && !is_empty(file, tail) && value_of(file, tail).is_some())
    };
    choice
        .failed
        .iter()
        .flatten()
        .any(|branch| leaves(*branch) || gives(*branch))
        || answers_early(file, choice)
}

fn is_the_failure(file: &File, value: u32) -> bool {
    let view = &file.view;
    let root = std::iter::successors(Some(value), |at| receiver(view, *at))
        .last()
        .unwrap_or(value);
    let Some(binding) = file.bindings.resolve(root) else {
        return false;
    };
    let outer = std::iter::successors(view.parent(binding.node), |node| view.parent(*node));
    let mut patterns = outer.take_while(|node| view.kind(*node).ends_with("_pattern"));
    patterns.any(|pattern| view.text(pattern).starts_with("Err("))
}

fn value_of(file: &File, tail: u32) -> Option<Value> {
    let view = &file.view;
    let text = view.text(tail);
    if is_the_failure(file, tail) {
        return Some(Value::Option { failed_is_none: false });
    }
    if let Some(inner) = text.strip_prefix("Ok(") {
        let given = view
            .field(tail, "arguments")
            .and_then(|list| view.children(list).first().copied());
        return given
            .filter(|_| inner != ")" && !inner.starts_with("()"))
            .and_then(|given| value_of(file, given));
    }
    if text.starts_with("Err(") {
        return Some(Value::Result);
    }
    let is_exit = matches!(
        view.kind(tail),
        "return_expression" | "break_expression" | "continue_expression"
    );
    let is_unit = matches!(
        view.kind(tail),
        "unit_expression" | "macro_invocation" | "assignment_expression"
    ) || view.kind(tail) == "compound_assignment_expr"
        || view.kind(tail) == "block"
        || matches!(
            view.kind(tail),
            "for_expression" | "while_expression" | "loop_expression" | "match_expression"
        );
    if is_exit || is_unit {
        return None;
    }
    let head = text
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .next()
        .unwrap_or_default();
    let is_typed = head.starts_with(|first: char| first.is_ascii_uppercase()) && !PLAIN_TYPES.contains(&head);
    match text {
        _ if is_handed_over(file, tail) => Some(Value::Handed),
        "false" => Some(Value::Truth { good: true }),
        "true" => Some(Value::Truth { good: false }),
        "None" => Some(Value::Option { failed_is_none: true }),
        _ if text.starts_with("Some(") => Some(Value::Option { failed_is_none: false }),
        _ if is_typed => Some(Value::Truth { good: true }),
        _ if view.kind(tail) == "call_expression" && COLLECTS.contains(&callee(view, tail).unwrap_or_default()) => None,
        _ => Some(Value::Default),
    }
}

pub fn tells(file: &File, value: u32) -> bool {
    matches!(value_of(file, value), Some(Value::Option { .. } | Value::Truth { .. }))
}

pub fn values_of(file: &File, branches: &[Option<u32>]) -> Vec<Value> {
    let tails = branches.iter().flatten().flat_map(|branch| tail_values(file, *branch));
    tails.filter_map(|tail| value_of(file, tail)).collect()
}

fn changed(file: &File, branch: u32) -> Vec<u32> {
    let view = &file.view;
    let mut found = Vec::new();
    for node in view.below(branch) {
        let target = match view.kind(node) {
            "assignment_expression" | "compound_assignment_expr" => view.field(node, "left"),
            "call_expression" if callee(view, node).is_some_and(|name| COLLECTS.contains(&name)) => {
                receiver(view, node)
            }
            _ => None,
        };
        let root = target.and_then(|target| view.below(target).find_map(|inner| file.bindings.resolve(inner)));
        found.extend(root.map(|binding| binding.node));
    }
    found
}

fn lists_the_failure(file: &File, branch: u32) -> bool {
    let view = &file.view;
    let is_given_back = |read: &u32| {
        let call = view
            .parent(*read)
            .filter(|list| view.kind(*list) == "arguments")
            .and_then(|list| view.parent(list));
        call.is_some_and(|call| callee(view, call) == Some("Ok"))
    };
    view.below(branch).any(|node| {
        let list =
            receiver(view, node).filter(|_| view.kind(node) == "call_expression" && callee(view, node) == Some("push"));
        let list = list.and_then(|list| file.bindings.resolve(list));
        list.is_some_and(|list| {
            let holds_it = arguments(view, node)
                .iter()
                .any(|given| view.below(*given).any(|one| is_the_failure(file, one)));
            holds_it && file.reads_of(list.node).iter().any(is_given_back)
        })
    })
}

pub fn flags<'a, 'f>(file: &'a File<'f>, home: u32, call: u32, found: &Followed) -> Follower<'a, 'f> {
    let mut follower = Follower::new(file, home, call);
    let branches = found
        .choices
        .values()
        .flat_map(|choice| choice.failed.iter().chain(&choice.worked))
        .flatten();
    let mut names: Vec<u32> = branches.flat_map(|branch| changed(file, *branch)).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        follower.read_again(name, Value::Flag);
    }
    let failures = found.choices.values().flat_map(|choice| choice.failed.iter().flatten());
    follower.found.is_told |= failures.into_iter().any(|branch| lists_the_failure(file, *branch));
    follower
}
