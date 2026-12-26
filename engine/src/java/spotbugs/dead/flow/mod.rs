//! Which stores the rest of the method never reads, and which stores another store to the same slot can follow,
//! over the flow graph with the edges to exception handlers that SpotBugs gives the compiled code: from calls
//! (to handlers of unchecked exceptions and of what the call declares), and from instructions that throw on
//! their own (to handlers of runtime exceptions), such as a division, an array access, a cast or `new`.
mod lines;
pub mod throws;

pub use lines::handler_lines;

use super::super::Context;
use super::slots::Layout;
use super::value::{increment, target, used};
use crate::engine::source::walk;
use crate::java::flow::cfg::{Block, Cfg, Exit};
use std::collections::HashMap;
use throws::{handlers, throws};
use tree_sitter::Node;

#[derive(Clone, PartialEq, Default)]
struct Bits(Vec<u64>);

impl Bits {
    fn of(size: usize) -> Bits {
        Bits(vec![0; size / 64 + 1])
    }
    fn set(&mut self, slot: u16) {
        self.0[slot as usize / 64] |= 1 << (slot % 64);
    }
    fn clear(&mut self, slot: u16) {
        self.0[slot as usize / 64] &= !(1 << (slot % 64));
    }
    fn has(&self, slot: u16) -> bool {
        self.0[slot as usize / 64] & (1 << (slot % 64)) != 0
    }
    fn add(&mut self, other: &Bits) {
        self.0
            .iter_mut()
            .zip(&other.0)
            .for_each(|(mine, theirs)| *mine |= theirs);
    }
}

#[derive(Default)]
struct Event {
    reads: Vec<u16>,
    /// Slot and, for a named variable, the store.
    writes: Vec<(u16, Option<usize>)>,
    /// Read right after the write: `++i` and `i += 1` used as a value.
    after: Vec<u16>,
    handlers: Vec<usize>,
}

/// What the flow says about a store: whether nothing reads it, and whether another store to its slot can follow.
#[derive(Clone, Copy)]
pub struct Fate<'a> {
    pub node: Node<'a>,
    pub var: usize,
    pub dead: bool,
    pub killed: bool,
}

pub struct Live<'a> {
    /// By the node of the store.
    pub fates: HashMap<usize, Fate<'a>>,
    entry: Bits,
}

impl Live<'_> {
    /// Whether the value a parameter comes in with may be read.
    pub fn read_on_entry(&self, slot: u16) -> bool {
        self.entry.has(slot)
    }
}

fn successors(cfg: &Cfg, block: usize) -> Vec<usize> {
    match &cfg.blocks[block].exit {
        Exit::End => Vec::new(),
        Exit::Jump(to) => vec![*to],
        Exit::Branch(test, _, fails) if test.kind() == "false" => vec![*fails],
        Exit::Branch(test, holds, _) if test.kind() == "true" => vec![*holds],
        Exit::Branch(_, holds, fails) => vec![*holds, *fails],
        Exit::Any(all) => all.clone(),
    }
}

pub fn run<'a>(context: &Context<'a>, layout: &Layout<'a>, cfg: &Cfg<'a>) -> Live<'a> {
    let size = layout
        .vars
        .iter()
        .map(|var| var.slot as usize + 2)
        .chain(layout.hidden.values().flatten().map(|slot| *slot as usize + 1))
        .max()
        .unwrap_or(1);
    let events: Vec<Vec<Event>> = cfg
        .blocks
        .iter()
        .map(|block| {
            block
                .steps
                .iter()
                .map(|step| event(context, layout, block, *step))
                .collect()
        })
        .collect();
    let leaves = leaving(context, cfg, &events);
    let count = cfg.blocks.len();
    let mut slots = Slots {
        cfg,
        events,
        leaves,
        live: vec![Bits::of(size); count],
        reach: vec![Bits::of(size); count],
        size,
    };
    slots.settle();
    Live {
        fates: slots.fates(),
        entry: slots.live.first().cloned().unwrap_or_default(),
    }
}

/// The blocks from which the method can end: by returning or, where a step throws, from there.
fn leaving(context: &Context, cfg: &Cfg, events: &[Vec<Event>]) -> Vec<bool> {
    let count = cfg.blocks.len();
    let mut before = vec![Vec::new(); count];
    for (from, steps) in events.iter().enumerate() {
        for to in after(cfg, from, steps) {
            before[to].push(from);
        }
    }
    let mut ends: Vec<usize> = (0..count)
        .filter(|block| matches!(cfg.blocks[*block].exit, Exit::End))
        .collect();
    let leaves = reaching(&before, &ends);
    let returning = ends.len();
    ends.extend((0..count).filter(|block| {
        !leaves[*block]
            && cfg.blocks[*block]
                .steps
                .iter()
                .any(|step| throws(context, *step).is_some())
    }));
    if ends.len() > returning {
        reaching(&before, &ends)
    } else {
        leaves
    }
}

/// The blocks that can run right after a block, the handlers of its steps among them.
fn after(cfg: &Cfg, block: usize, steps: &[Event]) -> Vec<usize> {
    let handlers = steps.iter().flat_map(|step| step.handlers.iter().copied());
    successors(cfg, block).into_iter().chain(handlers).collect()
}

/// What each block knows of the slots at its start.
struct Slots<'c, 'a> {
    cfg: &'c Cfg<'a>,
    events: Vec<Vec<Event>>,
    leaves: Vec<bool>,
    /// The slots whose value may be read.
    live: Vec<Bits>,
    /// The slots something later may write.
    reach: Vec<Bits>,
    size: usize,
}

impl<'a> Slots<'_, 'a> {
    /// What is known at the end of a block.
    fn out(&self, block: usize) -> (Bits, Bits) {
        let (mut now, mut ahead) = (Bits::of(self.size), Bits::of(self.size));
        for next in successors(self.cfg, block) {
            now.add(&self.live[next]);
            ahead.add(&self.reach[next]);
        }
        (now, ahead)
    }

    fn settle(&mut self) {
        let mut has_changed = true;
        while has_changed {
            has_changed = false;
            for block in (0..self.events.len()).rev() {
                has_changed |= self.leaves[block] && self.settle_block(block);
            }
        }
    }

    /// Works out what is read after the start of a block, and says whether that is new.
    fn settle_block(&mut self, block: usize) -> bool {
        let (mut now, mut ahead) = self.out(block);
        for step in self.events[block].iter().rev() {
            backward(step, &mut now, &mut ahead, &self.live, &self.reach);
        }
        let has_changed = now != self.live[block] || ahead != self.reach[block];
        (self.live[block], self.reach[block]) = (now, ahead);
        has_changed
    }

    fn reached(&self) -> Vec<bool> {
        let (mut reached, mut pending) = (vec![false; self.events.len()], vec![0]);
        while let Some(block) = pending.pop() {
            if !std::mem::replace(&mut reached[block], true) {
                pending.extend(after(self.cfg, block, &self.events[block]));
            }
        }
        reached
    }

    fn fates(&self) -> HashMap<usize, Fate<'a>> {
        let mut fates: HashMap<usize, Fate<'a>> = HashMap::new();
        let reached = self.reached();
        for block in (0..reached.len()).filter(|block| reached[*block]) {
            let (mut now, mut ahead) = self.out(block);
            for (position, step) in self.events[block].iter().enumerate().rev() {
                let node = self.cfg.blocks[block].steps[position];
                let is_left = self.leaves[block];
                let written = step.writes.iter().filter_map(|(slot, store)| {
                    let is_read = is_left && (now.has(*slot) || step.after.contains(slot));
                    Some(Fate {
                        node,
                        var: (*store)?,
                        dead: !is_read,
                        killed: is_left && ahead.has(*slot),
                    })
                });
                add_fates(&mut fates, written);
                backward(step, &mut now, &mut ahead, &self.live, &self.reach);
            }
        }
        fates
    }
}

/// The blocks from which one of `ends` can be reached. From the others the method never ends, and SpotBugs takes
/// nothing there to be read or stored later.
fn reaching(before: &[Vec<usize>], ends: &[usize]) -> Vec<bool> {
    let (mut found, mut pending) = (vec![false; before.len()], ends.to_vec());
    while let Some(block) = pending.pop() {
        if !std::mem::replace(&mut found[block], true) {
            pending.extend(before[block].iter().copied());
        }
    }
    found
}

/// Moves what is read later (`now`) and what is stored later (`ahead`) back over a step.
fn backward(step: &Event, now: &mut Bits, ahead: &mut Bits, live: &[Bits], reach: &[Bits]) {
    step.after.iter().for_each(|slot| now.set(*slot));
    step.writes.iter().for_each(|(slot, _)| now.clear(*slot));
    step.reads.iter().for_each(|slot| now.set(*slot));
    step.writes.iter().for_each(|(slot, _)| ahead.set(*slot));
    for handler in &step.handlers {
        now.add(&live[*handler]);
        ahead.add(&reach[*handler]);
    }
}

fn read<'a>(layout: &Layout<'a>, node: Node<'a>, out: &mut Vec<u16>) {
    if let Some(var) = layout
        .uses
        .get(&node.id())
        .map(|var| &layout.vars[*var])
        .filter(|var| !var.constant)
    {
        out.push(var.slot);
    }
}

fn event<'a>(context: &Context<'a>, layout: &Layout<'a>, block: &Block<'a>, step: Node<'a>) -> Event {
    let mut event = Event::default();
    let declared = |node: Node| {
        layout
            .decls
            .get(&node.id())
            .map(|var| (layout.vars[*var].slot, Some(*var)))
    };
    match step.kind() {
        "identifier" => read(layout, step, &mut event.reads),
        "lambda_expression"
        | "object_creation_expression"
        | "class_declaration"
        | "record_declaration"
        | "enum_declaration"
        | "interface_declaration" => {
            let inner = if step.kind() == "object_creation_expression" {
                crate::engine::source::children(step)
                    .into_iter()
                    .find(|part| part.kind() == "class_body")
            } else {
                Some(step)
            };
            if let Some(inner) = inner {
                walk(inner, |part| {
                    if part.kind() == "identifier" {
                        read(layout, part, &mut event.reads);
                    }
                });
            }
        }
        "variable_declarator" if step.child_by_field_name("value").is_some() => event.writes.extend(declared(step)),
        "catch_formal_parameter" | "resource" => event.writes.extend(declared(step)),
        "assignment_expression" | "update_expression" => {
            if let Some(var) = target(step).and_then(|written| layout.uses.get(&written.id())) {
                let slot = layout.vars[*var].slot;
                event.writes.push((slot, Some(*var)));
                let prefix = step.kind() == "assignment_expression"
                    || !context
                        .text(step)
                        .trim_start()
                        .starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$' || c == '(');
                if prefix && used(step) && increment(context, layout, step) {
                    event.after.push(slot);
                }
            }
        }
        "enhanced_for_statement" => {
            event.writes.extend(
                layout
                    .hidden
                    .get(&step.id())
                    .into_iter()
                    .flatten()
                    .map(|slot| (*slot, None)),
            );
            event.writes.extend(declared(step));
        }
        "instanceof_expression" | "switch_label" => {
            walk(step, |part| {
                if !matches!(part.kind(), "lambda_expression" | "class_body") {
                    event.writes.extend(declared(part));
                }
            });
        }
        _ => {}
    }
    event.writes.extend(
        layout
            .hidden
            .get(&step.id())
            .filter(|_| step.kind() != "enhanced_for_statement")
            .into_iter()
            .flatten()
            .map(|slot| (*slot, None)),
    );
    let thrown = if block.catches.is_empty() {
        None
    } else {
        throws(context, step)
    };
    if let Some(thrown) = thrown {
        event.handlers = handlers(context, block, &thrown);
    }
    event
}

/// A node whose stores differ in their fate has a dead store when one of them is dead.
fn add_fates<'a>(fates: &mut HashMap<usize, Fate<'a>>, found: impl Iterator<Item = Fate<'a>>) {
    for fate in found {
        match fates.entry(fate.node.id()) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(fate);
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                let known = entry.get_mut();
                known.dead |= fate.dead;
                known.killed |= fate.killed;
            }
        }
    }
}
