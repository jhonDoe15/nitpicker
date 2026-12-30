//! Whether the laid over trees are the same or parameterizable, and whether they share a run of statements.
use super::align::{State, align_runs};
use crate::near::canonical::effects::{Access, accesses_of, leaves_run};
use crate::near::keys::{ABSTRACT, key_of};
use crate::near::tree::{Node, Text, Tree, pre_order, size_of};
use std::collections::{HashMap, HashSet};

const MIN_SHARED: usize = 30;
const MIN_SHARED_PERCENT: usize = 80;
const MIN_STATEMENTS: usize = 3;
const MAX_VALUES_AFTER: usize = 1;
const MAX_WINDOW: usize = 64;
const MAX_LIST_CELLS: usize = 4_000_000;

type Names = HashSet<Option<Text>>;

pub fn whole(left: &Tree, right: &Tree, state: &State) -> Option<&'static str> {
    let covers = |tree: &Tree| state.shared * 100 >= MIN_SHARED_PERCENT * size_of(tree);
    let is_close = state.conflicts == 0 && state.gaps == 0 && state.shared >= MIN_SHARED;
    if !is_close || !covers(left) || !covers(right) {
        return None;
    }
    if state.holes.is_empty() {
        return Some("same");
    }
    (!state.has_too_many_holes() && !state.has_control_flow_hole()).then_some("parameterizable")
}

pub struct Run<'t> {
    pub state: State,
    pub template: Tree,
    pub statements: [Vec<&'t Tree>; 2],
}

fn is_loop(node: &Node) -> bool {
    matches!(&*node.kind, "for" | "while" | "do" | "foreach")
}

#[derive(Default)]
struct Reads {
    before: Names,
    after: Names,
}

struct Around<'r, 't> {
    run: &'r HashSet<*const Tree>,
    seen: bool,
    reads: Reads,
    _tree: std::marker::PhantomData<&'t Tree>,
}

impl<'t> Around<'_, 't> {
    fn visit(&mut self, node: &'t Tree, is_late: bool) {
        let in_run = self.run.contains(&std::ptr::from_ref(node));
        self.seen |= in_run;
        if node.is_bound() {
            let names = if self.seen || is_late {
                &mut self.reads.after
            } else {
                &mut self.reads.before
            };
            names.insert(node.value.clone());
        }
        if in_run {
            return;
        }
        let is_late = is_late || node.is("lambda");
        for (slot, child) in node.children.iter().enumerate() {
            let is_target = (matches!(&*node.kind, "declare" | "foreach" | "parameter") && slot == 1)
                || (node.is("assign") && node.value_is("=") && slot == 0);
            if !(is_target && child.is_bound()) {
                self.visit(child, is_late);
            }
        }
    }
}

fn repeated(node: &Tree, block: &Tree, is_repeated: bool) -> Option<bool> {
    if std::ptr::eq(node, block) {
        return Some(is_repeated);
    }
    let is_repeated = is_repeated || is_loop(node) || node.is("lambda");
    node.children
        .iter()
        .find_map(|child| repeated(child, block, is_repeated))
}

fn read_before_written(accesses: &[Access]) -> Names {
    let mut written = Names::new();
    let mut names = Names::new();
    for access in accesses {
        names.extend(access.reads.iter().filter(|name| !written.contains(*name)).cloned());
        written.extend(access.writes.iter().cloned());
    }
    names
}

fn values_used_after(tree: &Tree, block: &Tree, statements: &[&Tree]) -> usize {
    let accesses: Vec<Access> = statements.iter().map(|statement| accesses_of(statement)).collect();
    let defined: Names = accesses
        .iter()
        .flat_map(|access| access.writes.iter().cloned())
        .collect();
    let run: HashSet<*const Tree> = statements
        .iter()
        .map(|statement| std::ptr::from_ref(*statement))
        .collect();
    let mut around = Around {
        run: &run,
        seen: false,
        reads: Reads::default(),
        _tree: std::marker::PhantomData,
    };
    around.visit(tree, false);
    let mut carried = Names::new();
    if repeated(tree, block, false) == Some(true) {
        carried = around.reads.before;
        carried.extend(read_before_written(&accesses));
    }
    let is_used = |name: &&Option<Text>| around.reads.after.contains(*name) || carried.contains(*name);
    defined.iter().filter(is_used).count()
}

struct Block<'t> {
    tree: &'t Tree,
    block: &'t Tree,
    keys: Vec<usize>,
}

fn blocks<'t>(tree: &'t Tree, numbers: &mut HashMap<String, usize>) -> Vec<Block<'t>> {
    let mut nodes = Vec::new();
    pre_order(tree, &mut nodes);
    let found = nodes.into_iter().filter(|node| node.is("block"));
    found
        .map(|block| {
            let keys = block.children.iter().map(|statement| {
                let next = numbers.len();
                *numbers.entry(key_of(statement, &ABSTRACT)).or_insert(next)
            });
            Block {
                tree,
                block,
                keys: keys.collect(),
            }
        })
        .collect()
}

/// The longest stretches of statements with the same keys on both sides, as their two starts and their length.
fn stretches(left: &[usize], right: &[usize]) -> Vec<(usize, usize, usize)> {
    if left.len() * right.len() > MAX_LIST_CELLS || !left.iter().any(|key| right.contains(key)) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for i in 0..left.len() {
        for j in 0..right.len() {
            if left[i] != right[j] || (i > 0 && j > 0 && left[i - 1] == right[j - 1]) {
                continue;
            }
            let pairs = left[i..].iter().zip(&right[j..]);
            let length = pairs.take_while(|(one, other)| one == other).count();
            if length >= MIN_STATEMENTS {
                found.push((i, j, length.min(MAX_WINDOW)));
            }
        }
    }
    found
}

#[derive(Clone, Copy)]
struct Window {
    offset: usize,
    length: usize,
    shared: usize,
}

struct Placed<'b, 't> {
    blocks: [&'b Block<'t>; 2],
    from: [usize; 2],
}

impl<'t> Placed<'_, 't> {
    fn statements(&self, side: usize, offset: usize, length: usize) -> Vec<&'t Tree> {
        let start = self.from[side] + offset;
        self.blocks[side].block.children[start..start + length].iter().collect()
    }

    /// The windows from an offset that stay alignable while they grow, with what they share.
    fn windows(&self, offset: usize, total: usize) -> Vec<Window> {
        let mut state = State::default();
        let mut found = Vec::new();
        for length in 1..=total - offset {
            let [left, right] = [0, 1].map(|side| self.statements(side, offset, length));
            let (one, other) = (left[length - 1], right[length - 1]);
            if leaves_run(one) || leaves_run(other) {
                break;
            }
            state.align_more(one, other);
            if state.is_broken() {
                break;
            }
            if length >= MIN_STATEMENTS && state.shared >= MIN_SHARED {
                found.push(Window {
                    offset,
                    length,
                    shared: state.shared,
                });
            }
        }
        found
    }

    fn attempt(&self, window: Window) -> Option<Run<'t>> {
        let [left, right] = [0, 1].map(|side| self.statements(side, window.offset, window.length));
        let is_alone = |side: usize, statements: &[&Tree]| {
            values_used_after(self.blocks[side].tree, self.blocks[side].block, statements) <= MAX_VALUES_AFTER
        };
        if !(is_alone(0, &left) && is_alone(1, &right)) {
            return None;
        }
        let (state, template) = align_runs(&left, &right);
        let is_kept = !state.is_broken() && state.shared >= MIN_SHARED;
        is_kept.then(|| Run {
            state,
            template,
            statements: [left, right],
        })
    }

    fn best(&self, length: usize) -> Option<Run<'t>> {
        let mut candidates: Vec<Window> = (0..=length - MIN_STATEMENTS)
            .flat_map(|offset| self.windows(offset, length))
            .collect();
        candidates.sort_by(|left, right| {
            (right.shared.cmp(&left.shared))
                .then(right.length.cmp(&left.length))
                .then(left.offset.cmp(&right.offset))
        });
        candidates.into_iter().find_map(|window| self.attempt(window))
    }
}

pub fn shared_run<'t>(left: &'t Tree, right: &'t Tree) -> Option<Run<'t>> {
    let mut numbers = HashMap::new();
    let ones = blocks(left, &mut numbers);
    let others = blocks(right, &mut numbers);
    let mut best: Option<Run<'t>> = None;
    for one in &ones {
        for other in &others {
            for (i, j, length) in stretches(&one.keys, &other.keys) {
                let placed = Placed {
                    blocks: [one, other],
                    from: [i, j],
                };
                let Some(found) = placed.best(length) else { continue };
                if best
                    .as_ref()
                    .is_none_or(|known| found.state.shared > known.state.shared)
                {
                    best = Some(found);
                }
            }
        }
    }
    best
}
