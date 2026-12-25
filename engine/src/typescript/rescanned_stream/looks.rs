//! What is done with the kept text for every chunk, in the handler and in what it calls.
use super::adds::Add;
use super::long::Lengths;
use super::sources::{Sources, argument, method, separator};
use super::waits::Waits;
use oxc_ast::AstKind;
use oxc_ast::ast::CallExpression;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

const SEARCHES: [&str; 9] = [
    "indexOf",
    "lastIndexOf",
    "includes",
    "split",
    "match",
    "search",
    "replace",
    "startsWith",
    "endsWith",
];

/// How many calls away from the handler the kept text is still looked for.
const MAX_CALLS: usize = 2;

pub struct Looks {
    /// The calls that read the whole kept text for every chunk, in the order of the code.
    pub calls: Vec<&'static str>,
    pub separators: Vec<String>,
    /// The chunk is joined only once a separator or enough bytes have arrived.
    pub join_waits: bool,
    /// The kept text is set to something else: the rest, or nothing.
    pub cut: bool,
    pub emptied: bool,
}

struct Found {
    start: u32,
    id: NodeId,
    region: Span,
    call: &'static str,
    /// The call in the handler that leads here, with the region it stands in.
    through: Option<(NodeId, Span)>,
}

fn whole_call<'b>(
    sources: &Sources<'b>,
    add: &Add,
    call: &'b CallExpression<'b>,
) -> Option<(&'static str, Option<String>)> {
    if sources.is_json_parse(call) {
        return sources
            .is_whole(argument(call, 0)?, &add.place)
            .then_some(("JSON.parse", None));
    }
    let (name, object) = method(call)?;
    if matches!(name, "exec" | "test") {
        let called = if name == "exec" { "exec" } else { "test" };
        return sources
            .is_whole(argument(call, 0)?, &add.place)
            .then(|| (called, separator(object)));
    }
    let search = SEARCHES.into_iter().find(|each| *each == name)?;
    sources
        .is_whole(object, &add.place)
        .then(|| (search, argument(call, 0).and_then(separator)))
}

/// `''`, `[]`, `Buffer.alloc(0)` or `new Uint8Array(0)`.
fn is_empty(sources: &Sources, span: Span) -> bool {
    matches!(
        sources.nodes.text(span),
        "''" | "\"\"" | "``" | "Buffer.alloc(0)" | "new Uint8Array(0)" | "Buffer.from('')"
    )
}

/// What the handler of the chunk does, and what the functions of the file that it calls do.
struct Reading<'s, 'b> {
    sources: &'s Sources<'b>,
    add: &'s Add,
    found: Vec<Found>,
    separators: Vec<String>,
    cut: bool,
    emptied: bool,
    seen: HashSet<NodeId>,
}

impl<'b> Reading<'_, 'b> {
    fn read(&mut self, region: Span, depth: usize) {
        let sources = self.sources;
        for (id, kind) in sources.nodes.within(region) {
            match kind {
                AstKind::CallExpression(call) => {
                    if let Some((name, separator)) = whole_call(sources, self.add, call) {
                        self.separators.extend(separator);
                        self.found.push(Found {
                            start: call.span.start,
                            id,
                            region,
                            call: name,
                            through: None,
                        });
                    } else if let Some(function) = sources.function_of(&call.callee) {
                        self.follow(id, region, function, depth);
                    }
                }
                AstKind::AssignmentExpression(set)
                    if id != self.add.id && sources.nodes.text(set.left.span()) == self.add.name =>
                {
                    self.cut = true;
                    self.emptied |= is_empty(sources, set.right.span());
                }
                _ => {}
            }
        }
    }

    /// Reads a function that the handler calls, and notes where it was called from.
    fn follow(&mut self, call: NodeId, region: Span, function: NodeId, depth: usize) {
        let body = self.sources.kind(function).span();
        if depth >= MAX_CALLS || body.contains_inclusive(region) || !self.seen.insert(function) {
            return;
        }
        let before = self.found.len();
        self.read(body, depth + 1);
        for found in &mut self.found[before..] {
            found.through.get_or_insert((call, region));
        }
    }
}

impl Looks {
    pub fn of<'b>(sources: &Sources<'b>, lengths: &Lengths, add: &Add) -> Looks {
        let mut reading = Reading {
            sources,
            add,
            found: Vec::new(),
            separators: Vec::new(),
            cut: false,
            emptied: false,
            seen: HashSet::new(),
        };
        reading.read(add.region, 0);
        let Reading {
            mut found,
            separators,
            cut,
            emptied,
            ..
        } = reading;
        found.sort_by_key(|each| each.start);
        let waits = Waits {
            sources,
            lengths,
            add,
            separators: &separators,
        };
        let calls = found.iter().filter(|each| {
            !waits.is_waiting(each.id, each.region, true)
                && !each
                    .through
                    .is_some_and(|(call, region)| waits.is_waiting(call, region, true))
        });
        let calls = calls.map(|each| each.call).collect();
        let join_waits = waits.is_waiting(add.id, add.region, false);
        Looks {
            calls,
            separators,
            join_waits,
            cut,
            emptied,
        }
    }
}
