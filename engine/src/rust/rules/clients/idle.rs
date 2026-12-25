use crate::rust::rules::support::{View, arguments, callee, declaration, holder_value, outer_function, receiver};

const UNITS: &[(&str, u64)] = &[
    ("from_secs", 1),
    ("from_mins", 60),
    ("from_hours", 3600),
    ("from_days", 86400),
];
const LONG: u64 = 300;
const ASKS: &[&str] = &[
    "read_line",
    "readline",
    "interact",
    "interact_text",
    "prompt",
    "read_key",
];
const EXPIRY: &[&str] = &["expir", "valid_until", "still_valid", "is_fresh"];
const STORES: &[&str] = &["cache", "map", "clients", "by_"];

fn constant(view: &View, name: &str) -> Option<u32> {
    let item = view.all().find(|node| {
        view.kind(*node) == "const_item" && view.field(*node, "name").is_some_and(|at| view.text(at) == name)
    })?;
    view.field(item, "value")
}

fn number(view: &View, node: u32) -> Option<u64> {
    match view.kind(node) {
        "integer_literal" => {
            let digits: String = view.text(node).chars().filter(|one| *one != '_').collect();
            digits.split(['u', 'i']).next()?.parse().ok()
        }
        "identifier" => number(view, constant(view, view.text(node))?),
        "binary_expression" if view.marks(node) == "*" => view
            .children(node)
            .iter()
            .try_fold(1, |total, side| Some(total * number(view, *side)?)),
        _ => None,
    }
}

fn passed_in(view: &View, node: u32) -> bool {
    let own = view.field(node, "value").is_some_and(|on| view.text(on) == "self");
    let parameter = || {
        let held = declaration(view, node, view.text(node));
        held.is_some_and(|held| view.kind(held) == "parameter")
    };
    own || view.kind(node) == "identifier" && parameter()
}

fn lasts(view: &View, made: u32) -> bool {
    let name = callee(view, made).unwrap_or_default();
    let amount = arguments(view, made).first().and_then(|amount| number(view, *amount));
    let unit = UNITS.iter().find(|(unit, _)| *unit == name);
    unit.zip(amount)
        .is_some_and(|((_, seconds), amount)| amount * seconds >= LONG)
}

fn answers_with_a_long_pause(view: &View, name: &str) -> bool {
    view.all().any(|node| {
        view.kind(node) == "function_item"
            && view.field(node, "name").is_some_and(|other| view.text(other) == name)
            && view
                .below(node)
                .any(|inner| view.kind(inner) == "call_expression" && lasts(view, inner))
    })
}

fn long(view: &View, pause: u32) -> bool {
    if passed_in(view, pause) {
        return true;
    }
    if view.kind(pause) == "identifier" {
        let local = declaration(view, pause, view.text(pause)).and_then(|held| holder_value(view, held));
        return local
            .or_else(|| constant(view, view.text(pause)))
            .is_some_and(|value| long(view, value));
    }
    if matches!(view.kind(pause), "await_expression" | "try_expression") {
        return view.children(pause).first().is_some_and(|inner| long(view, *inner));
    }
    if view.kind(pause) != "call_expression" {
        return false;
    }
    let name = callee(view, pause).unwrap_or_default();
    let Some(amount) = arguments(view, pause).first().copied() else {
        return answers_with_a_long_pause(view, name);
    };
    match UNITS.iter().find(|(unit, _)| *unit == name) {
        Some(_) => passed_in(view, amount) || lasts(view, pause),
        None => answers_with_a_long_pause(view, name),
    }
}

fn paused_for(view: &View, call: u32) -> Option<u32> {
    match callee(view, call)? {
        "sleep" => arguments(view, call).first().copied(),
        "tick" => {
            let ticker = receiver(view, call)?;
            let held = declaration(view, ticker, view.text(ticker))?;
            let made = holder_value(view, held)?;
            arguments(view, made).last().copied()
        }
        _ => None,
    }
}

fn asks_the_user(view: &View, node: u32) -> bool {
    view.below(node).any(|inner| {
        view.kind(inner) == "call_expression" && callee(view, inner).is_some_and(|name| ASKS.contains(&name))
    })
}

fn wakes_on_a_long_tick(view: &View, selected: u32) -> bool {
    let text = view.text(selected);
    let Some((head, _)) = text.split_once('!').filter(|(head, _)| head.ends_with("select")) else {
        return false;
    };
    let parts: Vec<&str> = text[head.len()..].split("=>").collect();
    let leaves = |body: &str| {
        let body = body.trim_start().trim_start_matches('{').trim_start();
        body.starts_with("break") || body.starts_with("return")
    };
    let mut staying = parts.windows(2).filter(|pair| !leaves(pair[1]));
    let (Some(only), None) = (staying.next(), staying.next()) else {
        return false;
    };
    let Some((before, _)) = only[0].split_once(".tick()") else {
        return false;
    };
    let ticker = before
        .rsplit(|one: char| !one.is_alphanumeric() && one != '_')
        .next()
        .unwrap_or_default();
    let held = declaration(view, selected, ticker).and_then(|held| holder_value(view, held));
    held.and_then(|made| arguments(view, made).last().copied())
        .is_some_and(|pause| long(view, pause))
}

pub fn waits_between(view: &View, around: u32) -> bool {
    let Some(body) = view.field(around, "body") else {
        return false;
    };
    let condition = view.field(around, "condition");
    let naps = view.children(body).iter().any(|statement| {
        let mut at = *statement;
        while matches!(view.kind(at), "expression_statement" | "await_expression") {
            let Some(inner) = view.children(at).first() else {
                return false;
            };
            at = *inner;
        }
        let slept = view.kind(at) == "call_expression" && paused_for(view, at).is_some_and(|pause| long(view, pause));
        slept || view.kind(at) == "macro_invocation" && wakes_on_a_long_tick(view, at)
    });
    naps || condition
        .into_iter()
        .chain(view.children(body).iter().copied())
        .any(|part| asks_the_user(view, part))
}

fn a_store(view: &View, looked_up: u32) -> bool {
    let text = view.text(looked_up).to_ascii_lowercase();
    let field = view
        .all()
        .filter(|node| view.kind(*node) == "field_declaration")
        .any(|node| {
            let name = view.field(node, "name").map_or("", |name| view.text(name));
            let written = view.field(node, "type").map_or("", |written| view.text(written));
            let kept = written.contains("Map<") || written.contains("Cache");
            kept && view.below(looked_up).any(|inner| view.text(inner) == name)
        });
    field || STORES.iter().any(|word| text.contains(word))
}

fn answers_from_a_store(view: &View, branch: u32) -> bool {
    if view.kind(branch) != "if_expression" {
        return false;
    }
    let Some(condition) = view.field(branch, "condition") else {
        return false;
    };
    let found = view.kind(condition) == "let_condition"
        && view
            .field(condition, "pattern")
            .is_some_and(|pattern| view.text(pattern).starts_with("Some("));
    let looked_up = view
        .field(condition, "value")
        .filter(|value| found && view.text(*value).contains(".get"));
    looked_up.is_some_and(|value| a_store(view, value))
        && view
            .field(branch, "consequence")
            .is_some_and(|body| view.below(body).any(|node| view.kind(node) == "return_expression"))
}

fn answers_while_fresh(view: &View, branch: u32) -> bool {
    if view.kind(branch) != "if_expression" {
        return false;
    }
    let condition = view
        .field(branch, "condition")
        .map_or("", |condition| view.text(condition));
    let Some(body) = view.field(branch, "consequence") else {
        return false;
    };
    let fresh = view
        .below(body)
        .filter(|node| view.kind(*node) == "if_expression")
        .chain([branch])
        .any(|one| {
            let asked = view
                .field(one, "condition")
                .map_or("", |condition| view.text(condition));
            let asked = asked.to_ascii_lowercase();
            let held = asked.contains("is_valid") && asked.contains("token") && !asked.starts_with('!');
            held || EXPIRY.iter().any(|word| asked.contains(word))
        });
    let answers = view
        .below(body)
        .filter(|node| view.kind(*node) == "return_expression")
        .any(|node| {
            let value = view.text(node).trim_start_matches("return").trim_start();
            !value.is_empty() && !value.starts_with("Err") && !value.starts_with("None")
        });
    fresh && answers && !condition.is_empty()
}

fn statements(view: &View, block: u32, before: usize, found: &mut Vec<u32>) {
    for statement in view
        .children(block)
        .iter()
        .filter(|statement| view.nodes[**statement as usize].end <= before)
    {
        let inner = view.children(*statement).first().copied();
        let inner = inner
            .filter(|_| view.kind(*statement) == "expression_statement")
            .unwrap_or(*statement);
        if view.kind(inner) == "block" {
            statements(view, inner, before, found);
        }
        found.push(inner);
    }
}

pub fn made_on_a_miss(view: &View, made: u32) -> bool {
    let body = outer_function(view, made).and_then(|function| view.field(function, "body"));
    let Some(body) = body else { return false };
    let mut before = Vec::new();
    statements(view, body, view.nodes[made as usize].start, &mut before);
    before
        .into_iter()
        .any(|branch| answers_from_a_store(view, branch) || answers_while_fresh(view, branch))
}
