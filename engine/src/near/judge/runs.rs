//! Whether two trees hold a run of statements that one function could do for both.
use super::align::Alignment;
use super::place::{MIN_STATEMENTS, Side};
use crate::near::canonical::effects::{Access, accesses_of, leaves_run};
use crate::near::tree::{Node, Text};
use std::collections::HashSet;
use std::ops::Range;

const MIN_NODES: usize = 30;
const MAX_VALUES_AFTER: usize = 1;
const MAX_WINDOW: usize = 64;
const MAX_LIST_CELLS: usize = 4_000_000;

type Names = HashSet<Option<Text>>;

struct Block<'s> {
    side: &'s Side,
    at: usize,
    statements: Vec<usize>,
    keys: Vec<u32>,
}

#[derive(Default)]
struct Reads {
    before: Names,
    after: Names,
}

fn is_loop(node: &Node) -> bool {
    matches!(&*node.kind, "for" | "while" | "do" | "foreach")
}

/// The names read before the run and after it. A lambda may run at any time, so what it reads counts as after.
fn reads_around(side: &Side, at: usize, run: &Range<usize>, is_late: bool, reads: &mut Reads) {
    if run.contains(&at) {
        return;
    }
    let node = side.node(at);
    if node.is_bound() {
        let is_after = is_late || at >= run.start;
        let names = if is_after { &mut reads.after } else { &mut reads.before };
        names.insert(node.value.clone());
    }
    let is_late = is_late || node.is("lambda");
    for (slot, child) in side.children(at).into_iter().enumerate() {
        let is_written = match &*node.kind {
            "declare" | "foreach" | "parameter" => slot == 1,
            "assign" => slot == 0 && node.value_is("="),
            _ => false,
        };
        if !is_written || !side.node(child).is_bound() {
            reads_around(side, child, run, is_late, reads);
        }
    }
}

fn repeats(side: &Side, block: usize) -> bool {
    let holds = |at: &usize| side.places[*at].after > block;
    let mut around = (0..block).filter(holds).map(|at| side.node(at));
    around.any(|node| is_loop(node) || node.is("lambda"))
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

fn is_acceptable(block: &Block, window: &Range<usize>) -> bool {
    let (side, statements) = (block.side, &block.statements[window.clone()]);
    let accesses: Vec<Access> = statements.iter().map(|at| accesses_of(side.node(*at))).collect();
    let defined: Names = accesses
        .iter()
        .flat_map(|access| access.writes.iter().cloned())
        .collect();
    if defined.len() <= MAX_VALUES_AFTER {
        return true;
    }
    let run = statements[0]..side.places[statements[statements.len() - 1]].after;
    let mut reads = Reads::default();
    reads_around(side, 0, &run, false, &mut reads);
    if repeats(side, block.at) {
        reads.after.extend(reads.before);
        reads.after.extend(read_before_written(&accesses));
    }
    defined.intersection(&reads.after).count() <= MAX_VALUES_AFTER
}

fn blocks(side: &Side) -> Vec<Block<'_>> {
    let of_block = |at: &usize| {
        let statements = side.children(*at);
        let keys = statements.iter().map(|statement| side.places[*statement].key);
        Block {
            side,
            at: *at,
            keys: keys.collect(),
            statements,
        }
    };
    side.blocks.iter().map(of_block).collect()
}

/// The longest stretches of statements with the same keys on both sides, as their two starts and their length.
fn stretches(left: &[u32], right: &[u32]) -> Vec<(usize, usize, usize)> {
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

fn is_shared(blocks: [&Block; 2], windows: [Range<usize>; 2]) -> bool {
    let is_left_alone = |at: usize| is_acceptable(blocks[at], &windows[at]);
    let mut alignment = Alignment::new([blocks[0].side, blocks[1].side]);
    let runs = [
        &blocks[0].statements[windows[0].clone()],
        &blocks[1].statements[windows[1].clone()],
    ];
    is_left_alone(0) && is_left_alone(1) && alignment.runs(runs).is_ok() && alignment.shared >= MIN_NODES
}

/// Whether some window of the stretch that starts at `offset` can be shared.
fn has_window(blocks: [&Block; 2], (i, j, length): (usize, usize, usize), offset: usize) -> bool {
    let mut together = Alignment::new([blocks[0].side, blocks[1].side]);
    for step in offset..length {
        let [left, right] = [blocks[0].statements[i + step], blocks[1].statements[j + step]];
        let leaves = leaves_run(blocks[0].side.node(left)) || leaves_run(blocks[1].side.node(right));
        if leaves || together.trees([left, right]).is_err() {
            return false;
        }
        let is_long_enough = step + 1 - offset >= MIN_STATEMENTS && together.shared >= MIN_NODES;
        if is_long_enough && is_shared(blocks, [i + offset..i + step + 1, j + offset..j + step + 1]) {
            return true;
        }
    }
    false
}

pub fn share_a_run(left: &Side, right: &Side) -> bool {
    let others = blocks(right);
    blocks(left).iter().any(|block| {
        others.iter().any(|other| {
            stretches(&block.keys, &other.keys).into_iter().any(|stretch| {
                let mut offsets = 0..=stretch.2 - MIN_STATEMENTS;
                offsets.any(|offset| has_window([block, other], stretch, offset))
            })
        })
    })
}
