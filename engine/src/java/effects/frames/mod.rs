//! The frames of a method as the effects rules read them, kept small: for every node the producers of each
//! operand stack value, and for every load, store and `iinc` the producers of the local it names. The rules ask
//! nothing else of ASM's `Frame`, and the full frames of a build would not fit in memory.
pub mod source;

use crate::java::bytecode::analysis;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::{Node, Operand};
use source::{Ordered, OrderedInterpreter};
use std::collections::HashMap;

/// `Budget.MAX_INSTRUCTIONS` and `Budget.MAX_BACK_EDGES`.
pub const MAX_INSTRUCTIONS: usize = 30_000;
pub const MAX_BACK_EDGES: usize = 64;

#[derive(Debug, Default)]
pub struct Frames {
    reached: Vec<bool>,
    starts: Vec<u32>,
    stack: Vec<u32>,
    locals: Vec<(u32, u32)>,
    spans: Vec<(u32, u32)>,
    producers: Vec<u32>,
}

/// What `MethodFlow.analyze` gives for a method.
#[derive(Debug)]
pub enum Analysis {
    /// No instructions: no frames, and not counted.
    Empty,
    /// Over the node or back-edge limit: no frames, counted as oversized.
    Oversized,
    /// ASM's analysis throws.
    Failed,
    Ready(Frames),
}

#[derive(Default)]
struct Builder {
    frames: Frames,
    known: HashMap<Vec<u32>, u32>,
}

impl Builder {
    fn value(&mut self, value: &Ordered) -> u32 {
        let list = value.producers.list();
        if let Some(id) = self.known.get(list) {
            return *id;
        }
        let id = self.frames.spans.len() as u32;
        self.frames
            .spans
            .push((self.frames.producers.len() as u32, list.len() as u32));
        self.frames.producers.extend_from_slice(list);
        self.known.insert(list.to_vec(), id);
        id
    }
}

fn too_large(nodes: &[Node]) -> bool {
    if nodes.len() > MAX_INSTRUCTIONS {
        return true;
    }
    let back = |(index, node): (usize, &Node)| match node.insn().map(|insn| &insn.operand) {
        Some(Operand::Jump(target)) => *target as usize <= index,
        _ => false,
    };
    nodes.iter().enumerate().filter(|entry| back(*entry)).count() > MAX_BACK_EDGES
}

pub fn analyze(owner: &str, method: &Method) -> Analysis {
    let nodes = method.code.as_ref().map_or(&[][..], |code| &code.nodes);
    if nodes.is_empty() {
        return Analysis::Empty;
    }
    if too_large(nodes) {
        return Analysis::Oversized;
    }
    let Ok(found) = analysis::analyze(owner, method, &mut OrderedInterpreter) else {
        return Analysis::Failed;
    };
    let mut builder = Builder::default();
    for (index, frame) in found.iter().enumerate() {
        builder.frames.starts.push(builder.frames.stack.len() as u32);
        builder.frames.reached.push(frame.is_some());
        let Some(frame) = frame else { continue };
        for value in frame.stack() {
            let id = builder.value(value);
            builder.frames.stack.push(id);
        }
        let slot = match nodes[index].insn().map(|insn| &insn.operand) {
            Some(Operand::Var(slot)) | Some(Operand::Iinc { var: slot, .. }) => usize::from(*slot),
            _ => continue,
        };
        if let Some(local) = frame.locals().get(slot) {
            let id = builder.value(local);
            builder.frames.locals.push((index as u32, id));
        }
    }
    builder.frames.starts.push(builder.frames.stack.len() as u32);
    Analysis::Ready(builder.frames)
}

impl Frames {
    /// Whether ASM has a frame for the node: control reaches it.
    pub fn reached(&self, index: usize) -> bool {
        self.reached.get(index).copied().unwrap_or(false)
    }

    fn value(&self, id: u32) -> &[u32] {
        let (start, length) = self.spans[id as usize];
        &self.producers[start as usize..(start + length) as usize]
    }

    /// The number of values on the operand stack before the node.
    pub fn stack_size(&self, index: usize) -> usize {
        if !self.reached(index) {
            return 0;
        }
        (self.starts[index + 1] - self.starts[index]) as usize
    }

    /// The producers of the stack value at `position`, counted from the bottom.
    pub fn stack(&self, index: usize, position: usize) -> &[u32] {
        self.value(self.stack[self.starts[index] as usize + position])
    }

    /// The producers of the local the load, store or `iinc` at `index` names; `None` when the node is no such
    /// instruction, is not reached, or names a local beyond the frame.
    pub fn local(&self, index: usize) -> Option<&[u32]> {
        let at = self
            .locals
            .binary_search_by_key(&(index as u32), |(node, _)| *node)
            .ok()?;
        Some(self.value(self.locals[at].1))
    }
}
