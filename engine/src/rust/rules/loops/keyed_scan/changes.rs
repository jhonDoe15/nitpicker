use super::Pass;
use crate::rust::rules::support::{View, callee, calls, collection, holder_value, receiver};

const MOVES: &[&str] = &[
    "insert",
    "remove",
    "swap",
    "swap_remove",
    "pop",
    "retain",
    "clear",
    "truncate",
    "drain",
    "sort",
    "sort_by",
    "sort_by_key",
    "reverse",
];
const ADDS: &[&str] = &["push", "extend", "append"];
const ASSIGNS: &[&str] = &["assignment_expression", "compound_assignment_expr"];

pub struct Change {
    pub list: String,
    pub field: Option<String>,
    pub only_grows: bool,
}

pub fn moves(name: &str) -> bool {
    MOVES.contains(&name)
}

pub fn last_name(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text).trim()
}

fn lent_by(view: &View, name: u32) -> Option<u32> {
    let bindings = view.bindings();
    let mut at = holder_value(view, bindings.resolve(name)?.holder)?;
    loop {
        at = match view.kind(at) {
            "call_expression" => {
                let on = receiver(view, at)?;
                if callee(view, at)?.ends_with("_mut") {
                    return Some(on);
                }
                on
            }
            "reference_expression" if view.text(at).starts_with("&mut ") => {
                let inner = view.field(at, "value")?;
                let indexed = view.kind(inner) == "index_expression";
                return if indexed {
                    view.children(inner).first().copied()
                } else {
                    Some(inner)
                };
            }
            "try_expression" | "parenthesized_expression" => *view.children(at).first()?,
            _ => return None,
        };
    }
}

fn element(view: &View, node: u32) -> Option<(u32, Option<String>)> {
    let (mut at, mut field) = (node, None);
    loop {
        at = match view.kind(at) {
            "index_expression" => return Some((*view.children(at).first()?, field)),
            "field_expression" => {
                field = Some(view.text(view.field(at, "field")?).to_string());
                view.field(at, "value")?
            }
            "call_expression" => receiver(view, at)?,
            "unary_expression" | "parenthesized_expression" => *view.children(at).last()?,
            "identifier" if at != node => return Some((lent_by(view, at)?, field)),
            _ => return None,
        };
    }
}

struct Place {
    list: u32,
    field: Option<String>,
    only_grows: bool,
}

fn part((list, field): (u32, Option<String>)) -> Place {
    Place {
        list,
        field,
        only_grows: false,
    }
}

fn changed_places(view: &View, body: u32) -> Vec<Place> {
    let mut found = Vec::new();
    for call in calls(view, body) {
        let Some((name, on)) = callee(view, call).zip(receiver(view, call)) else {
            continue;
        };
        let only_grows = ADDS.contains(&name);
        if !only_grows && !moves(name) {
            continue;
        }
        found.push(Place {
            list: on,
            field: None,
            only_grows,
        });
        found.extend(element(view, on).map(part));
    }
    for assigned in view.below(body).filter(|node| ASSIGNS.contains(&view.kind(*node))) {
        let Some(left) = view.field(assigned, "left") else {
            continue;
        };
        let inside = element(view, left);
        let whole = inside.is_none() && view.kind(assigned) == ASSIGNS[0];
        found.extend(inside.or_else(|| whole.then_some((left, None))).map(part));
    }
    found
}

fn change(view: &View, place: Place) -> Change {
    Change {
        list: last_name(collection(view, place.list)).to_string(),
        field: place.field,
        only_grows: place.only_grows,
    }
}

pub fn changed(view: &View, pass: &Pass) -> Vec<Change> {
    let places = changed_places(view, pass.body).into_iter();
    places.map(|place| change(view, place)).collect()
}

pub fn changes_itself(view: &View, function: u32) -> Vec<Change> {
    let given = view.field(function, "parameters").map_or("", |given| view.text(given));
    let body = view.field(function, "body").filter(|_| given.contains("mut self"));
    let places = body.map_or_default(|body| changed_places(view, body));
    places
        .into_iter()
        .filter(|place| view.text(place.list).starts_with("self."))
        .map(|place| change(view, place))
        .collect()
}

pub fn moved<'f>(view: &View<'f>, body: u32) -> Vec<&'f str> {
    let assigned = view.below(body).filter(|node| view.kind(*node) == ASSIGNS[0]);
    let mut found = Vec::new();
    for left in assigned.filter_map(|node| view.field(node, "left")) {
        if view.kind(left) == "tuple_expression" {
            found.extend(view.children(left).iter().map(|part| view.text(*part)));
        } else {
            found.push(view.text(left).trim_start_matches('*'));
        }
    }
    found
}
