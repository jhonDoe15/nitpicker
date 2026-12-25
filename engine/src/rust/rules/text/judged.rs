//! Which offsets that cut a string are in doubt: in the slice itself, or in the calls that hand them to the private
//! function that slices.
use super::boundary::{self, Sites};
use crate::rust::rules::support::{
    Origin, View, arguments, callee, calls, declaration, origin, outer_function, receiver,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const FOUND_ON: &[&str] = &[
    "find",
    "rfind",
    "char_indices",
    "match_indices",
    "rmatch_indices",
    "position",
    "rposition",
];
const GUARDS: &[&str] = &["is_char_boundary", "floor_char_boundary", "ceil_char_boundary"];
const SHAPE_CHECKS: &[&str] = &[
    "ends_with",
    "strip_suffix",
    "starts_with",
    "strip_prefix",
    "as_bytes",
    "bytes",
];
/// Methods of a match, a syntax node or a token that give a place in the text it was found in.
const PLACES: &[&str] = &["start", "end", "start_byte", "end_byte"];
/// Parameters that are followed for one slice. Past it the slice is reported like one that anyone can call.
const LIMIT: usize = 2_000;
const PASSED_IN: &str = "an offset passed in";

fn unwrapped(view: &View, node: u32) -> u32 {
    let mut at = node;
    while view.kind(at) == "parenthesized_expression" {
        match view.children(at).first() {
            Some(inner) => at = *inner,
            None => break,
        }
    }
    at
}

/// The string a receiver reads: `text` of `text`, `text[..end]`, `text.get(..end)?` or `text.as_str()`.
fn string_of<'f>(view: &View<'f>, searched: u32) -> &'f str {
    let mut at = searched;
    loop {
        let inner = match view.kind(at) {
            "try_expression" | "parenthesized_expression" | "reference_expression" => view.children(at).last().copied(),
            "index_expression" => view.children(at).first().copied(),
            "call_expression"
                if matches!(
                    callee(view, at),
                    Some("get" | "as_str" | "as_bytes" | "trim_end" | "unwrap" | "expect")
                ) =>
            {
                receiver(view, at)
            }
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return view.text(at),
        }
    }
}

/// The strings the offset-giving calls in a value search.
fn found_on<'f>(view: &View<'f>, value: u32) -> Vec<&'f str> {
    calls(view, value)
        .into_iter()
        .filter(|call| callee(view, *call).is_some_and(|name| FOUND_ON.contains(&name)))
        .filter_map(|call| receiver(view, call).map(|on| string_of(view, on)))
        .collect()
}

fn function_checks(view: &View, end: u32, base: &str, names: &[&str]) -> bool {
    outer_function(view, end).is_some_and(|function| {
        calls(view, function).into_iter().any(|call| {
            callee(view, call).is_some_and(|name| names.contains(&name))
                && receiver(view, call).is_none_or(|on| view.text(on) == base)
        })
    })
}

fn sum_reason(view: &View, end: u32, base: &str) -> Option<&'static str> {
    let (left, right) = (
        unwrapped(view, view.field(end, "left")?),
        unwrapped(view, view.field(end, "right")?),
    );
    let right_is_length =
        view.kind(right) == "call_expression" && matches!(callee(view, right), Some("len" | "len_utf8"));
    match view.marks(end) {
        "-" if view.kind(left) == "call_expression"
            && callee(view, left) == Some("len")
            && function_checks(view, end, base, SHAPE_CHECKS) =>
        {
            None
        }
        "-" if view.kind(left) == "call_expression"
            && callee(view, left) == Some("len")
            && receiver(view, left).is_some_and(|on| view.text(on) == base)
            && boundary::leads_back(view, end, right, base) =>
        {
            None
        }
        "-" if boundary::is_line_start(view, left, right) => None,
        "-" => Some("an offset minus a count"),
        "+" if right_is_length
            || boundary::offset_within(view, left, right, base)
            || boundary::leads_on(view, left, right, base) =>
        {
            None
        }
        "+" => {
            let step = view.text(right).parse::<usize>().ok();
            let width = boundary::width(view, left, base);
            let within = step.zip(width).is_some_and(|(step, width)| step <= width);
            (!within).then_some("an offset plus a count")
        }
        _ => None,
    }
}

/// An offset that is not known to be a boundary, and the slice or the call that it stands in.
#[derive(Clone, Copy)]
pub struct Doubt {
    pub at: u32,
    pub offset: u32,
    pub why: &'static str,
}

/// What one expression says about the offset it gives.
#[derive(Clone, Copy)]
enum Step {
    Safe,
    Doubt(Doubt),
    /// Nothing speaks for the offset or against it.
    Open,
    /// The offset is this parameter.
    Parameter(u32),
}

/// What all calls pass for a parameter.
struct Given<'f> {
    doubts: Vec<Doubt>,
    parameters: Vec<(u32, &'f str)>,
    open: bool,
}

type Key<'f> = (u32, &'f str, &'f str);

pub struct Judged<'v, 'f> {
    view: &'v View<'f>,
    sites: Sites<'f>,
    given: HashMap<Key<'f>, Option<Rc<Given<'f>>>>,
}

impl<'v, 'f> Judged<'v, 'f> {
    pub fn of(view: &'v View<'f>) -> Judged<'v, 'f> {
        Judged {
            view,
            sites: Sites::of(view),
            given: HashMap::new(),
        }
    }

    /// The offsets in doubt behind one end of a slice.
    pub fn doubts(&mut self, slice: u32, offset: u32, base: &'f str) -> Vec<Doubt> {
        let name = match self.step(slice, offset, base) {
            Step::Safe | Step::Open => return Vec::new(),
            Step::Doubt(doubt) => return vec![doubt],
            Step::Parameter(name) => name,
        };
        let passed_in = Doubt {
            at: slice,
            offset: name,
            why: PASSED_IN,
        };
        let (mut open, mut seen) = (vec![(name, base)], HashSet::new());
        let (mut found, mut found_at) = (Vec::new(), HashSet::new());
        while let Some((name, base)) = open.pop() {
            let Some(key) = self.key(name, base).filter(|key| !seen.contains(key)) else {
                continue;
            };
            seen.insert(key);
            match self.given(key, name).filter(|given| !given.open && seen.len() <= LIMIT) {
                Some(given) => {
                    found.extend(
                        given
                            .doubts
                            .iter()
                            .filter(|doubt| found_at.insert((doubt.at, doubt.offset))),
                    );
                    open.extend(&given.parameters);
                }
                None => return vec![passed_in],
            }
        }
        found
    }

    fn key(&self, name: u32, base: &'f str) -> Option<Key<'f>> {
        let text = self.view.text(name);
        declaration(self.view, name, text).map(|holder| (holder, text, base))
    }

    fn given(&mut self, key: Key<'f>, name: u32) -> Option<Rc<Given<'f>>> {
        if let Some(known) = self.given.get(&key) {
            return known.clone();
        }
        let calls = boundary::passed(self.view, &self.sites, name, key.1, key.2);
        let given = calls.map(|calls| {
            let mut given = Given {
                doubts: Vec::new(),
                parameters: Vec::new(),
                open: false,
            };
            for call in calls {
                match self.proof(call.call, call.offset, call.base, &mut Vec::new()) {
                    Step::Safe => {}
                    Step::Doubt(doubt) => given.doubts.push(doubt),
                    Step::Open => given.open = true,
                    Step::Parameter(name) => given.parameters.push((name, call.base)),
                }
            }
            Rc::new(given)
        });
        self.given.insert(key, given.clone());
        given
    }

    /// What speaks against an offset.
    fn step(&self, at: u32, offset: u32, base: &str) -> Step {
        let view = self.view;
        let offset = unwrapped(view, offset);
        if function_checks(view, at, base, GUARDS) || boundary::guarded(view, at, offset, base) {
            return Step::Safe;
        }
        let why = match view.kind(offset) {
            "binary_expression" => sum_reason(view, offset, base),
            "identifier" => match origin(view, offset, view.text(offset)) {
                Origin::Parameter => return Step::Parameter(offset),
                Origin::Value(_) if boundary::of_name(view, offset, base).is_some() => return Step::Safe,
                Origin::Value(value) => {
                    let on = found_on(view, value);
                    (!on.is_empty() && !on.contains(&base)).then_some("an offset taken from a different string")
                }
                Origin::Unknown => None,
            },
            "field_expression"
                if view
                    .field(offset, "field")
                    .is_some_and(|field| view.kind(field) == "field_identifier") =>
            {
                Some("an offset stored in a field")
            }
            _ => None,
        };
        why.map_or(Step::Open, |why| Step::Doubt(Doubt { at, offset, why }))
    }

    /// What speaks for an offset, when nothing speaks against it. `seen` holds the variables being followed: a
    /// variable that moves on from itself is safe when it starts safe and each move is.
    fn proof(&self, at: u32, offset: u32, base: &str, seen: &mut Vec<u32>) -> Step {
        let view = self.view;
        let offset = unwrapped(view, offset);
        let found = self.step(at, offset, base);
        if !matches!(found, Step::Open) {
            return found;
        }
        match view.kind(offset) {
            _ if view.text(offset) == "0" || boundary::is_length(view, offset, base) => Step::Safe,
            "identifier" => self.followed(at, offset, base, seen),
            "binary_expression" if view.marks(offset) == "-" => Step::Safe,
            "binary_expression" if view.marks(offset) == "+" => {
                let (Some(left), Some(right)) = (view.field(offset, "left"), view.field(offset, "right")) else {
                    return Step::Open;
                };
                let (left, right) = (unwrapped(view, left), unwrapped(view, right));
                let known =
                    boundary::width(view, left, base).is_some() || boundary::starts_with(view, left, right, base);
                if known {
                    Step::Safe
                } else {
                    self.proof(at, left, base, seen)
                }
            }
            "call_expression" => {
                let place = callee(view, offset).is_some_and(|name| PLACES.contains(&name));
                let known =
                    place && arguments(view, offset).is_empty() || boundary::anchor(view, offset, base).is_some();
                if known { Step::Safe } else { Step::Open }
            }
            _ => Step::Open,
        }
    }

    fn followed(&self, at: u32, name: u32, base: &str, seen: &mut Vec<u32>) -> Step {
        let view = self.view;
        let text = view.text(name);
        let Some(holder) = declaration(view, name, text) else {
            return Step::Open;
        };
        if seen.contains(&holder) {
            return Step::Safe;
        }
        seen.push(holder);
        let moves = boundary::assignments(view, name, text);
        let moved = |node: &u32| {
            let Some((left, right)) = view.field(*node, "left").zip(view.field(*node, "right")) else {
                return false;
            };
            match view.marks(*node) {
                "+=" => boundary::moves_on(view, *node, left, right, base),
                _ => {
                    view.kind(*node) == "assignment_expression"
                        && matches!(self.proof(*node, right, base, seen), Step::Safe)
                }
            }
        };
        if !moves.iter().all(moved) {
            return Step::Open;
        }
        let walked = view.kind(holder) == "for_expression";
        match boundary::bound_value(view, name, text) {
            Some(value) if walked && boundary::anchor(view, value, base).is_some() => Step::Safe,
            Some(value) if !walked => {
                let start = self.proof(at, value, base, seen);
                if moves.is_empty() || matches!(start, Step::Safe) {
                    start
                } else {
                    Step::Open
                }
            }
            _ => Step::Open,
        }
    }
}
