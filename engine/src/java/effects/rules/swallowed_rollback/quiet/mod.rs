//! The `catch` clauses of Spring's empty result exceptions around code that can only read with JDBC. No proxy is on
//! the way, so nothing marks the transaction and `SpringNoSwallowedTransactionException` is wrong there.
mod library;

use super::facts::{Facts, Kind};
use super::tx::targets;
use crate::java::bytecode::code::TryCatch;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::report::Report;
use library::Taken;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

const RULE: &str = "SpringNoSwallowedTransactionException";
const CAUGHT: &[&str] = &[
    "org/springframework/dao/EmptyResultDataAccessException",
    "org/springframework/dao/IncorrectResultSizeDataAccessException",
];
const TEMPLATES: &[&str] = &[
    "org/springframework/jdbc/core/JdbcOperations",
    "org/springframework/jdbc/core/namedparam/NamedParameterJdbcOperations",
];
/// The callbacks a query runs, which must be shown by the code around the call.
const CALLBACKS: &[&str] = &[
    "RowMapper;",
    "ResultSetExtractor;",
    "RowCallbackHandler;",
    "PreparedStatementSetter;",
    "PreparedStatementCreator;",
];
fn template(program: &Program, call: &Member) -> bool {
    TEMPLATES.iter().any(|kind| program.index.is_subtype(&call.owner, kind))
}

struct Reads<'r, 'a> {
    facts: &'r Facts<'a>,
    seen: HashSet<usize>,
}

impl Reads<'_, '_> {
    fn body(&mut self, flow: &std::rc::Rc<MethodFlow>) -> bool {
        !self.seen.insert(flow.id) || (flow.analyzed() && (0..flow.len()).all(|at| self.node(flow, at)))
    }

    fn node(&mut self, flow: &std::rc::Rc<MethodFlow>, at: usize) -> bool {
        let program = self.facts.program;
        let made = program.lambdas(flow);
        if let Some(one) = made.iter().find(|one| one.index == at) {
            return one.bodies.iter().all(|body| self.body(body));
        }
        let Some(call) = flow.call(at) else { return true };
        if call.owner.starts_with("org/springframework/jdbc/") && template(program, call) {
            return call.name.starts_with("query") && self.callbacks_shown(flow, at, call);
        }
        match self.facts.site(flow, at).as_deref().map(|site| &site.kind) {
            Some(Kind::Body {
                body, proxied: false, ..
            }) => self.body(body),
            Some(Kind::Library(_)) => self.harmless(flow, at, call),
            _ => false,
        }
    }

    fn callbacks_shown(&mut self, flow: &MethodFlow, at: usize, call: &Member) -> bool {
        let operands = flow.operands(at);
        let callbacks = descriptor::arguments(&call.desc)
            .into_iter()
            .enumerate()
            .filter(|(_, kind)| CALLBACKS.iter().any(|one| kind.ends_with(one)));
        callbacks
            .into_iter()
            .all(|(position, _)| self.followed(flow, operands.get(position + 1).copied()))
    }

    fn harmless(&mut self, flow: &MethodFlow, at: usize, call: &Member) -> bool {
        let program = self.facts.program;
        let fixed = flow.is(at, INVOKESTATIC);
        let replaced = !targets::direct(flow, at)
            && !call.owner.starts_with("java/util/")
            && !program.index.implementations(&call.owner).is_empty();
        if replaced || !library::receiver(flow, at, call, fixed) {
            return false;
        }
        let operands = flow.operands(at);
        let first = usize::from(!fixed);
        descriptor::arguments(&call.desc)
            .into_iter()
            .enumerate()
            .all(|(position, kind)| {
                let given = operands.get(first + position).copied();
                match library::taken(kind) {
                    Taken::Plain => true,
                    Taken::Collection => library::made_here(flow, given),
                    Taken::Code => self.followed(flow, given),
                }
            })
    }

    /// Whether the value can only be a function that the walk follows, or one of Spring's JDBC library.
    fn followed(&mut self, flow: &MethodFlow, given: Option<Sources<'_>>) -> bool {
        let made = self.facts.program.lambdas(flow);
        let identity = Origins::new(flow).identity(given);
        identity.parameters.items().is_empty()
            && identity.terminals.items().iter().all(|node| {
                let node = *node as usize;
                match made.iter().find(|one| one.index == node) {
                    Some(one) => !one.bodies.is_empty() && one.bodies.iter().all(|body| self.body(body)),
                    None => flow.call(node).is_some_and(|source| harmless_factory(source)),
                }
            })
    }
}

fn harmless_factory(source: &Arc<Member>) -> bool {
    source.owner.starts_with("org/springframework/jdbc/core/")
}

/// The covered nodes of each handler that takes only empty results.
fn handlers(blocks: &[TryCatch]) -> BTreeMap<u32, Vec<(u32, u32)>> {
    let mut found: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    let mut other = HashSet::new();
    for block in blocks {
        if block.kind.as_deref().is_some_and(|kind| CAUGHT.contains(&kind)) {
            found.entry(block.handler).or_default().push((block.start, block.end));
        } else {
            other.insert(block.handler);
        }
    }
    found.retain(|handler, _| !other.contains(handler));
    found
}

pub fn run(program: &Program, report: &mut Report) {
    let mut facts = None;
    let (mut quiet, mut loud) = (Vec::new(), HashSet::new());
    for flow in program.summarised().iter() {
        let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch[..]);
        let caught = handlers(blocks);
        for block in blocks.iter().filter(|block| block.kind.is_some()) {
            let handler = block.handler as usize;
            let Some(first) = (handler..flow.len()).find(|at| flow.insn(*at).is_some()) else {
                continue;
            };
            let line = (flow.owner_name().to_string(), flow.line(first));
            let reads_only = caught.get(&block.handler).is_some_and(|ranges| {
                let facts = facts.get_or_insert_with(|| Facts::new(program));
                let mut reads = Reads {
                    facts,
                    seen: HashSet::new(),
                };
                let mut covered = ranges.iter().flat_map(|(start, end)| *start as usize..*end as usize);
                flow.analyzed() && covered.all(|at| reads.node(flow, at))
            });
            if reads_only {
                quiet.push((line, flow.clone(), first));
            } else {
                loud.insert(line);
            }
        }
    }
    for (_, flow, first) in quiet.into_iter().filter(|(line, ..)| !loud.contains(line)) {
        report.cover(RULE, &flow, first, "none", "catch", false);
    }
}
