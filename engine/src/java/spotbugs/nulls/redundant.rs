//! What the forward pass knows at a test or a read of a local variable, reported as SpotBugs does:
//! RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE, RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE,
//! RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE and NP_LOAD_OF_KNOWN_NULL_VALUE.
//!
//! As measured, a comparison with `null` of a variable or field whose value is already known is reported by what the
//! way the test rules out leads to: code of its own, a place where other ways meet too (empty), or a `throw`. By what is known and that way (own code / empty /
//! throw): dereferenced before, high / medium / medium; known from an earlier test, high / medium / not
//! reported; created here (`new`, a string, `this`), medium / not / not; known null, medium / not / not.
//! Fields count too, named with their class's full name. A read of a local variable known to be null from a comparison is reported once per such null and method,
//! where it is first read, unless it is handed straight to `return`. Of the tests one value (proved, dereferenced,
//! or created and then tested) makes redundant, only the one with the highest priority is reported, the first on a
//! tie. A test or read in a `finally` body counts
//! only when it is so on every way out.
use super::super::Context;
use super::effects::Unit;
use super::forward::{Flow, Kind, NONNULL, NULL, State};
use super::{copies, paths};
use crate::engine::source::parent;
use crate::java::flow::cfg::{Cfg, Exit};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub const NONNULL_CHECK: &str = "RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE";
pub const NULL_CHECK: &str = "RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE";
pub const WOULD_THROW: &str = "RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE";
pub const KNOWN_NULL: &str = "NP_LOAD_OF_KNOWN_NULL_VALUE";

#[derive(PartialEq)]
pub enum Way {
    Own,
    Empty,
    Throw,
}

fn successors(cfg: &Cfg, block: usize) -> Vec<usize> {
    match &cfg.blocks[block].exit {
        Exit::End => Vec::new(),
        Exit::Jump(to) => vec![*to],
        Exit::Branch(_, holds, fails) => vec![*holds, *fails],
        Exit::Any(all) => all.clone(),
    }
}

fn passes_on(cfg: &Cfg, block: usize) -> bool {
    cfg.blocks[block].steps.is_empty() && matches!(cfg.blocks[block].exit, Exit::Jump(_)) && block != cfg.end
}

/// The first block on the way that does something, past blocks that only pass on.
pub fn first_doing(cfg: &Cfg, mut block: usize) -> usize {
    for _ in 0..cfg.blocks.len() {
        match cfg.blocks[block].exit {
            Exit::Jump(to) if passes_on(cfg, block) => block = to,
            _ => break,
        }
    }
    block
}

/// Whether more than one way leads into the block: a place where ways meet.
pub fn joins(cfg: &Cfg, target: usize) -> bool {
    let mut from = HashSet::new();
    for block in (0..cfg.blocks.len()).filter(|block| !passes_on(cfg, *block)) {
        if successors(cfg, block)
            .into_iter()
            .any(|next| first_doing(cfg, next) == target)
        {
            from.insert(block);
        }
    }
    from.len() > 1
}

fn throws(cfg: &Cfg, mut block: usize) -> bool {
    for _ in 0..cfg.blocks.len() {
        let current = &cfg.blocks[block];
        if let Some(first) = current.steps.first() {
            const THROWING: &[&str] = &["throw_statement", "assert_statement"];
            return THROWING.contains(&first.kind()) || crate::engine::source::ancestor(*first, THROWING).is_some();
        }
        match current.exit {
            Exit::Jump(to) => block = to,
            _ => return false,
        }
    }
    false
}

pub fn way(cfg: &Cfg, dead: usize) -> Way {
    let target = first_doing(cfg, dead);
    if joins(cfg, target) {
        Way::Empty
    } else if throws(cfg, target) {
        Way::Throw
    } else {
        Way::Own
    }
}

/// The priority SpotBugs gives, if it reports it at all at medium priority.
fn priority(kind: Kind, way: &Way) -> Option<u8> {
    match (kind, way) {
        (Kind::Dereferenced | Kind::Proved, Way::Own) => Some(1),
        (Kind::Dereferenced, _) | (Kind::Proved, Way::Empty) => Some(2),
        (Kind::Created, Way::Own) => Some(2),
        _ => None,
    }
}

fn returned(node: Node) -> bool {
    let mut inner = node;
    while let Some(above) = parent(inner) {
        match above.kind() {
            "parenthesized_expression" | "cast_expression" => inner = above,
            "ternary_expression" if above.child_by_field_name("condition") != Some(inner) => inner = above,
            "return_statement" => return true,
            _ => return false,
        }
    }
    false
}

const STATEMENTS: &[&str] = &[
    "expression_statement",
    "local_variable_declaration",
    "return_statement",
    "throw_statement",
    "if_statement",
    "while_statement",
    "for_statement",
    "enhanced_for_statement",
    "do_statement",
    "switch_expression",
    "assert_statement",
    "yield_statement",
    "explicit_constructor_invocation",
    "field_declaration",
    "lambda_expression",
    "synchronized_statement",
];

/// Where the condition of a `?:` or a loop starts and the line the compiler marks for it: the line of its
/// operator, or of the condition itself.
fn condition_mark(context: &Context, part: Node) -> Option<(usize, usize)> {
    let field = match part.kind() {
        "ternary_expression" | "while_statement" | "for_statement" | "do_statement" => "condition",
        _ => return None,
    };
    let condition = paths::strip(part.child_by_field_name(field)?);
    let marked = condition
        .child_by_field_name("operator")
        .filter(|_| condition.kind() == "binary_expression")
        .unwrap_or(condition);
    Some((condition.start_byte(), context.line(marked)))
}

/// The line the compiled code gives a read or a test. A read in a branch of a `?:` takes the branch's own line
/// mark, which the shared javac line model of the comparison patterns knows; anywhere else it is the line of the
/// statement, moved on by every method call that finished before it (the compiler marks the line of a call where
/// it is made, after its arguments) and by the condition of a `?:` or a loop it is in or after (marked at its
/// operator).
fn load_line(context: &Context, node: Node) -> usize {
    let mut inner = node;
    while let Some(above) = parent(inner) {
        if STATEMENTS.contains(&above.kind()) {
            break;
        }
        if above.kind() == "ternary_expression" && above.child_by_field_name("condition") != Some(inner) {
            return super::super::compare::lines::line(context, node);
        }
        inner = above;
    }
    line_before(context, node, node.start_byte())
}

/// The line the compiled code gives an instruction that runs at `offset` inside the statement around `node`.
pub fn line_before(context: &Context, node: Node, offset: usize) -> usize {
    let Some(statement) = crate::engine::source::ancestor(node, STATEMENTS) else {
        return context.line(node);
    };
    let mut last = (statement.start_byte(), context.line(statement));
    let mut cursor = statement.walk();
    let mut around: Vec<Option<Node>> = vec![None];
    loop {
        let part = cursor.node();
        let inside = around.last().copied().flatten();
        let elsewhere = inside
            .is_some_and(|nested| !(nested.start_byte() <= node.start_byte() && node.end_byte() <= nested.end_byte()));
        let call = part.kind() == "method_invocation" && part.end_byte() <= offset && !elsewhere;
        let mark = if call {
            Some((
                part.end_byte(),
                context.line(part.child_by_field_name("name").unwrap_or(part)),
            ))
        } else {
            condition_mark(context, part)
        };
        if let Some((at, line)) = mark.filter(|(at, _)| *at <= offset && *at >= last.0) {
            last = (at, line);
        }
        if cursor.goto_first_child() {
            around.push(if matches!(part.kind(), "class_body" | "lambda_expression") {
                Some(part)
            } else {
                inside
            });
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return last.1;
            }
            around.pop();
        }
    }
}

/// The place SpotBugs' SARIF names for a tested value: the field with its class's full name, or the local variable.
fn place_of(label: &str, named: &paths::Path) -> String {
    if named.field {
        format!("member:{}", named.full)
    } else {
        super::super::place::variable(label, &named.shown)
    }
}

/// The place for a test of a non-null value, with the package of the file and the name SpotBugs shows: a value a
/// call or `new` produced has its variable named under that callee, a field is shown without the package.
fn place_made_by(context: &Context, unit: &Unit, label: &str, named: &paths::Path, producer: Option<&str>) -> String {
    let package = super::super::names::package_of(&super::super::names::binary(context, unit.finder.class)).to_string();
    if named.field {
        let shown = named
            .full
            .strip_prefix(&format!("{package}."))
            .filter(|_| !package.is_empty())
            .unwrap_or(&named.full);
        format!("member:{}|{package}@{shown}", named.full)
    } else {
        format!(
            "{}|{package}@{}",
            super::super::place::variable(producer.unwrap_or(label), &named.shown),
            named.shown
        )
    }
}

struct Candidate<'a> {
    rank: u8,
    place: String,
    node: Node<'a>,
    line: usize,
    name: String,
    full: String,
}

/// A comparison with `null` of the result of a call that never returns null, reported where the way it rules out
/// is code of its own.
fn calls<'a>(context: &Context<'a>, unit: &Unit<'_, 'a>, flow: &Flow<'_, '_, 'a>, label: &str) {
    let mut ways: HashMap<usize, (Node<'a>, Node<'a>, bool)> = HashMap::new();
    let mut order = Vec::new();
    for (block, node) in &flow.call_checks {
        let Exit::Branch(_, holds, fails) = unit.cfg.blocks[*block].exit else {
            continue;
        };
        let Some(operator) = node
            .child_by_field_name("operator")
            .filter(|_| node.kind() == "binary_expression")
        else {
            continue;
        };
        let sides =
            [node.child_by_field_name("left"), node.child_by_field_name("right")].map(|side| side.map(paths::strip));
        let [Some(left), Some(right)] = sides else {
            continue;
        };
        let call = match (left.kind(), right.kind()) {
            ("null_literal", _) => right,
            (_, "null_literal") => left,
            _ => continue,
        };
        if !unit.nonnull_calls.contains_key(&call.id()) {
            continue;
        }
        let dead = if operator.kind() == "==" { holds } else { fails };
        let own = way(&unit.cfg, dead) == Way::Own;
        let entry = ways.entry(node.id()).or_insert_with(|| {
            order.push(node.id());
            (*node, call, true)
        });
        entry.2 &= own;
    }
    for id in order {
        let (node, call, own) = ways[&id];
        if own {
            let name = &unit.nonnull_calls[&call.id()];
            let message = format!("Redundant nullcheck of {name}, which is known to be non-null in {label}");
            let listed = vec![name.clone(), label.to_string()];
            let package =
                super::super::names::package_of(&super::super::names::binary(context, unit.finder.class)).to_string();
            let place = format!("{}|{package}@{name}", super::super::place::function(name));
            context.report_listed(NONNULL_CHECK, node, load_line(context, node), message, place, 2, listed);
        }
    }
}

pub fn report<'a>(context: &Context<'a>, unit: &Unit<'_, 'a>, flow: &Flow<'_, '_, 'a>, label: &str) {
    calls(context, unit, flow, label);
    let report = Report {
        context,
        unit,
        flow,
        label,
    };
    report.tests();
    report.resources();
    report.loads();
}

/// One body with what the flow found in it.
struct Report<'r, 'c, 'u, 'f, 'a> {
    context: &'r Context<'a>,
    unit: &'r Unit<'u, 'a>,
    flow: &'r Flow<'f, 'c, 'a>,
    label: &'r str,
}

impl<'a> Report<'_, '_, '_, '_, 'a> {
    /// Tests of a value that is known. A test in a `finally` body is compiled once per way out: it is redundant only
    /// if it is in every copy.
    fn tests(&self) {
        let mut found: HashMap<u32, (u32, Candidate<'a>)> = HashMap::new();
        for (block, node, state) in self.known_tests() {
            let Some((path, way)) = self.ruled_out(block, state) else {
                continue;
            };
            let named = self.named(path, state);
            if state.tag == NULL && way == Way::Own {
                self.null_check(node, load_line(self.context, node), named);
            } else if state.tag != NULL
                && let Some((value, candidate)) = self.candidate(node, state, (named, &way))
            {
                keep_first(&mut found, value, (state.origin, candidate));
            }
        }
        let mut chosen: Vec<_> = found.into_values().collect();
        chosen.sort_by_key(|(_, candidate)| candidate.node.start_byte());
        for (origin, candidate) in chosen {
            self.nonnull_check(origin, candidate);
        }
    }

    /// The first copy of each test whose value is known to be null in every copy, or not null in every copy.
    fn known_tests(&self) -> Vec<(usize, Node<'a>, &State)> {
        let mut copies: HashMap<usize, Vec<u8>> = HashMap::new();
        for (_, node, state) in &self.flow.checks {
            copies.entry(node.id()).or_default().push(state.tag);
        }
        let mut seen = HashSet::new();
        let checks = self.flow.checks.iter();
        checks
            .filter(|(_, node, state)| {
                matches!(state.tag, NONNULL | NULL)
                    && copies[&node.id()].iter().all(|tag| *tag == state.tag)
                    && seen.insert(node.id())
            })
            .map(|(block, node, state)| (*block, *node, state))
            .collect()
    }

    /// The tested path, and the way out that the known value rules out.
    fn ruled_out(&self, block: usize, state: &State) -> Option<(usize, Way)> {
        let cfg = &self.unit.cfg;
        let test = self.unit.tests[block].as_ref()?;
        let Exit::Branch(_, holds, fails) = cfg.blocks[block].exit else {
            return None;
        };
        let is_null_ruled_out = state.tag == NONNULL;
        let dead = if test.null_holds? == is_null_ruled_out {
            holds
        } else {
            fails
        };
        Some((test.path, way(cfg, dead)))
    }

    /// The variable or field that a message names for the value in a path.
    fn named(&self, path: usize, state: &State) -> &paths::Path {
        let is_copy = state.same != copies::NONE;
        &self.unit.finder.all[if is_copy { state.same as usize } else { path }]
    }

    /// The finding for a test of a value that is not null, with the origin whose value that is.
    fn candidate(
        &self,
        node: Node<'a>,
        state: &State,
        (named, way): (&paths::Path, &Way),
    ) -> Option<(u32, Candidate<'a>)> {
        let origins = &self.flow.origins;
        let origin = origins.get(state.origin as usize)?;
        if origin.kind == Kind::Created && named.static_field {
            return None;
        }
        let rank = priority(origin.kind, way)?;
        let made = origins
            .get(origin.value as usize)
            .and_then(|made| made.producer.as_deref());
        let producer = made.or(origin.producer.as_deref());
        let candidate = Candidate {
            rank,
            place: place_made_by(self.context, self.unit, self.label, named, producer),
            node,
            line: load_line(self.context, node),
            name: named.shown.clone(),
            full: named.full.clone(),
        };
        Some((origin.value, candidate))
    }

    fn null_check(&self, node: Node<'a>, line: usize, named: &paths::Path) {
        let (full, label) = (&named.full, self.label);
        let message = format!("Redundant nullcheck of {full} which is known to be null in {label}");
        let listed = vec![full.clone(), label.to_string()];
        self.context
            .report_listed(NULL_CHECK, node, line, message, place_of(label, named), 2, listed);
    }

    fn nonnull_check(&self, origin: u32, found: Candidate<'a>) {
        let Candidate {
            rank,
            place,
            node,
            line,
            name,
            full,
        } = found;
        let label = self.label;
        if self.flow.origins[origin as usize].kind == Kind::Dereferenced {
            let at = self.flow.dereferenced.get(&origin).copied().unwrap_or(node);
            let message = format!("Nullcheck of {name} at line {line} of value previously dereferenced in {label}");
            let listed = vec![name, format!("line {line}"), label.to_string()];
            let line = self.context.line(at);
            self.context
                .report_listed(WOULD_THROW, at, line, message, place, rank, listed);
            return;
        }
        let message = format!("Redundant nullcheck of {full}, which is known to be non-null in {label}");
        let listed = vec![full, label.to_string()];
        self.context
            .report_listed(NONNULL_CHECK, node, line, message, place, rank, listed);
    }

    /// Resources known to be null, which an empty try-with-resources still tests.
    fn resources(&self) {
        let checks = &self.flow.resource_checks;
        let not_null = checks.iter().filter(|(.., state)| state.tag != NULL);
        let not_null: HashSet<usize> = not_null.map(|(node, ..)| node.id()).collect();
        let mut seen = HashSet::new();
        for (node, path, body, state) in checks {
            if !not_null.contains(&node.id()) && seen.insert(node.id()) {
                let line = self.context.line_at(body.end_byte().saturating_sub(1));
                self.null_check(*node, line, self.named(*path, state));
            }
        }
    }

    /// The first read of each null that a comparison made known. SpotBugs names the tested variable, even where the
    /// load reads a copy of it, and keeps one finding per line and place.
    fn loads(&self) {
        let (context, label) = (self.context, self.label);
        let is_everywhere = |node: &Node| {
            let counts = self.flow.read_counts.get(&node.id());
            counts.is_some_and(|(read, known)| read == known)
        };
        let mut loads: Vec<_> = (self.flow.loads.iter())
            .filter(|(_, node)| is_everywhere(node) && !returned(*node))
            .collect();
        loads.sort_by_key(|(_, node)| node.start_byte());
        let mut named = HashSet::new();
        loads.retain(|(origin, _)| named.insert(*origin));
        let mut placed = HashSet::new();
        for (origin, node) in loads {
            let place = match self.flow.origins[*origin].name.as_deref() {
                Some(name) => super::super::place::variable(label, name),
                None => super::super::place::value(context, label, *node),
            };
            let line = load_line(context, *node);
            if placed.insert((line, place.clone())) {
                let message = format!("Load of known null value in {label}");
                context.report_listed(KNOWN_NULL, *node, line, message, place, 2, vec![label.to_string()]);
            }
        }
    }
}

/// Keeps the finding for a value that comes before the one known so far.
fn keep_first<'a>(found: &mut HashMap<u32, (u32, Candidate<'a>)>, value: u32, new: (u32, Candidate<'a>)) {
    let rank = |(_, candidate): &(u32, Candidate)| (candidate.rank, candidate.node.start_byte());
    if found.get(&value).is_none_or(|known| rank(&new) < rank(known)) {
        found.insert(value, new);
    }
}
