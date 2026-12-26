//! `flow/MethodFlow.java`: one method of a project class as the rules read it. The node list, the lines and the
//! frames come from the shared class; the name, the external flag and the loops belong to the module view.
use super::loops::Loop;
use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::code::opcodes::{
    ARETURN, ARRAYLENGTH, ASTORE, ATHROW, CHECKCAST, DCMPG, DREM, DRETURN, DSTORE, FRETURN, FSTORE, GETFIELD, I2L,
    IADD, IALOAD, IASTORE, IF_ACMPNE, IF_ICMPEQ, IFEQ, IFLE, IFNONNULL, IFNULL, INEG, INSTANCEOF, INVOKESTATIC,
    IRETURN, ISHL, ISTORE, L2I, LCMP, LNEG, LOOKUPSWITCH, LRETURN, LSTORE, LXOR, MONITORENTER, MONITOREXIT, PUTFIELD,
    PUTSTATIC, SALOAD, SASTORE, SWAP, TABLESWITCH,
};
use crate::java::bytecode::code::{Insn, InvokeDynamic, NOT_IN_LIST, Node, Operand};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::{index::ClassIndex, store::Loaded};
use crate::java::effects::frames::{Analysis, Frames};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `Budget.java`: the time one module's analysis may take before methods stop being analysed, and the count of
/// methods that got no frames because of it or because of their size.
pub struct Budget {
    start: Instant,
    /// `None` when the Java pass's nanosecond count wraps below zero: the budget is then spent from the start.
    limit: Option<Duration>,
    oversized: Cell<u32>,
}

impl Budget {
    pub fn begin(seconds: i64) -> Budget {
        let nanoseconds = (if seconds > 0 { seconds } else { 240 }).wrapping_mul(1_000_000_000);
        let limit = u64::try_from(nanoseconds).ok().map(Duration::from_nanos);
        Budget {
            start: Instant::now(),
            limit,
            oversized: Cell::new(0),
        }
    }

    pub fn expired(&self) -> bool {
        self.limit.is_none_or(|limit| self.start.elapsed() > limit)
    }

    pub fn oversized_methods(&self) -> u32 {
        self.oversized.get()
    }
}

/// The producers of a value: ASM's `SourceValue.insns` as node indices, in iteration order.
pub type Sources<'a> = &'a [u32];

pub struct MethodFlow {
    /// The position of the flow among the flows of its program.
    pub id: usize,
    pub owner: Arc<Loaded>,
    pub method: usize,
    pub external: bool,
    pub(super) index: Rc<ClassIndex>,
    pub(super) name: OnceCell<String>,
    budget: Rc<Budget>,
    asked: OnceCell<bool>,
    pub(super) loops: OnceCell<Rc<[Loop]>>,
}

impl MethodFlow {
    pub(super) fn new(
        id: usize,
        owner: Arc<Loaded>,
        method: usize,
        index: Rc<ClassIndex>,
        budget: Rc<Budget>,
    ) -> MethodFlow {
        MethodFlow {
            id,
            external: index.is_external(&owner.class.name),
            owner,
            method,
            index,
            name: OnceCell::new(),
            budget,
            asked: OnceCell::new(),
            loops: OnceCell::new(),
        }
    }

    pub fn def(&self) -> &Method {
        self.owner.method(self.method)
    }

    pub fn owner_name(&self) -> &str {
        &self.owner.class.name
    }

    pub fn nodes(&self) -> &[Node] {
        self.def().code.as_ref().map_or(&[], |code| &code.nodes)
    }

    pub fn len(&self) -> usize {
        self.nodes().len()
    }

    pub fn insn(&self, index: usize) -> Option<&Insn> {
        self.nodes().get(index).and_then(Node::insn)
    }

    /// ASM's `getOpcode`: -1 for a label, line or frame node.
    pub fn opcode(&self, index: usize) -> i32 {
        self.insn(index).map_or(-1, |insn| i32::from(insn.opcode))
    }

    pub fn is(&self, index: usize, opcode: u8) -> bool {
        self.insn(index).is_some_and(|insn| insn.opcode == opcode)
    }

    /// Whether the instruction calls a method of one of these names.
    pub fn calls_one_of(&self, index: usize, names: &[&str]) -> bool {
        self.call(index).is_some_and(|call| names.contains(&&*call.name))
    }

    /// The method of a `MethodInsnNode`.
    pub fn call(&self, index: usize) -> Option<&Arc<Member>> {
        match &self.insn(index)?.operand {
            Operand::Method(member) => Some(member),
            _ => None,
        }
    }

    /// The field of a `FieldInsnNode`.
    pub fn field(&self, index: usize) -> Option<&Arc<Member>> {
        match &self.insn(index)?.operand {
            Operand::Field(member) => Some(member),
            _ => None,
        }
    }

    /// Whether an instruction stores into this field.
    pub fn stores_to(&self, index: usize, field: &Member) -> bool {
        let is_same = |put: &Arc<Member>| put.owner == field.owner && put.name == field.name;
        (self.is(index, PUTFIELD) || self.is(index, PUTSTATIC)) && self.field(index).is_some_and(is_same)
    }

    pub fn dynamic(&self, index: usize) -> Option<&Arc<InvokeDynamic>> {
        match &self.insn(index)?.operand {
            Operand::Dynamic(call) => Some(call),
            _ => None,
        }
    }

    /// The target of a `JumpInsnNode`.
    pub fn jump(&self, index: usize) -> Option<usize> {
        match &self.insn(index)?.operand {
            Operand::Jump(target) => Some(*target as usize),
            _ => None,
        }
    }

    /// The local of a `VarInsnNode`.
    pub fn var(&self, index: usize) -> Option<u32> {
        match &self.insn(index)?.operand {
            Operand::Var(slot) => Some(u32::from(*slot)),
            _ => None,
        }
    }

    fn frames(&self) -> Option<&Frames> {
        let analysis = || match self.owner.analysis(self.method) {
            Analysis::Ready(frames) => Some(frames),
            _ => None,
        };
        let ask = || {
            if self.len() == 0 {
                return false;
            }
            if self.budget.expired() || matches!(self.owner.analysis(self.method), Analysis::Oversized) {
                self.budget.oversized.set(self.budget.oversized.get() + 1);
                return false;
            }
            analysis().is_some()
        };
        if *self.asked.get_or_init(ask) { analysis() } else { None }
    }

    pub fn analyzed(&self) -> bool {
        self.frames().is_some()
    }

    pub fn line(&self, index: usize) -> i32 {
        self.owner.method_lines(self.method).get(index).copied().unwrap_or(0)
    }

    /// Whether `frame(index)` is not null.
    pub fn reached(&self, index: usize) -> bool {
        self.frames().is_some_and(|frames| frames.reached(index))
    }

    /// The top of the operand stack before the node; `None` without a frame or with an empty stack.
    pub fn top(&self, index: usize) -> Option<Sources<'_>> {
        let frames = self.frames()?;
        let size = frames.stack_size(index);
        (size > 0).then(|| frames.stack(index, size - 1))
    }

    /// Whether nothing is on the operand stack before the node.
    pub fn stack_empty(&self, index: usize) -> bool {
        self.frames().is_none_or(|frames| frames.stack_size(index) == 0)
    }

    /// The value under the top of the operand stack before the node.
    pub fn below_top(&self, index: usize) -> Option<Sources<'_>> {
        let frames = self.frames()?;
        let below = frames.stack_size(index).checked_sub(2)?;
        Some(frames.stack(index, below))
    }

    /// The producers of the local a load, store or `iinc` names; `None` without a frame.
    pub fn local(&self, index: usize) -> Option<Sources<'_>> {
        self.frames()?.local(index)
    }

    /// The values the instruction takes from the stack, first pushed first.
    pub fn operands(&self, index: usize) -> Vec<Sources<'_>> {
        let (Some(frames), Some(insn)) = (self.frames(), self.insn(index)) else {
            return Vec::new();
        };
        let (count, size) = (consumed(insn), frames.stack_size(index));
        if !frames.reached(index) || count > size {
            return Vec::new();
        }
        (size - count..size)
            .map(|position| frames.stack(index, position))
            .collect()
    }

    pub fn argument(&self, call: usize, argument: usize) -> Option<Sources<'_>> {
        let offset = usize::from(!self.is(call, INVOKESTATIC));
        self.operands(call).get(offset + argument).copied()
    }

    pub fn receiver(&self, call: usize) -> Option<Sources<'_>> {
        if self.is(call, INVOKESTATIC) {
            return None;
        }
        self.operands(call).first().copied()
    }

    /// The name of the local in `slot` around the node, or of the first local of that slot.
    pub fn local_name(&self, slot: u32, index: usize) -> Option<&str> {
        let position = |label: u32| if label == NOT_IN_LIST { -1 } else { i64::from(label) };
        let index = index as i64;
        let mut fallback = None;
        for local in self.def().code.as_ref().map_or(&[][..], |code| &code.locals) {
            if u32::from(local.index) != slot {
                continue;
            }
            if position(local.start) <= index + 1 && index <= position(local.end) {
                return Some(&local.name);
            }
            fallback = fallback.or(Some(&*local.name));
        }
        fallback
    }

    pub fn parameter_slot(&self, parameter: usize) -> u32 {
        let own = u32::from(self.def().access & ACC_STATIC == 0);
        let sizes = descriptor::arguments(&self.def().desc)
            .into_iter()
            .take(parameter)
            .map(|kind| u32::from(descriptor::size(kind)));
        own + sizes.sum::<u32>()
    }
}

/// `MethodFlow.consumed`: how many stack values the instruction takes, for the instructions the rules ask about.
fn consumed(insn: &Insn) -> usize {
    match &insn.operand {
        Operand::Method(call) => descriptor::argument_count(&call.desc) + usize::from(insn.opcode != INVOKESTATIC),
        Operand::Dynamic(call) => descriptor::argument_count(&call.desc),
        _ => match insn.opcode {
            IALOAD..=SALOAD => 2,
            IASTORE..=SASTORE => 3,
            PUTFIELD | SWAP => 2,
            IADD..=DREM | ISHL..=LXOR | LCMP..=DCMPG | IF_ICMPEQ..=IF_ACMPNE => 2,
            GETFIELD
            | CHECKCAST
            | ARRAYLENGTH
            | INSTANCEOF
            | INEG
            | LNEG
            | I2L
            | L2I
            | IFEQ..=IFLE
            | IFNULL
            | IFNONNULL => 1,
            ARETURN | IRETURN | LRETURN | FRETURN | DRETURN | ASTORE | ISTORE | LSTORE | FSTORE | DSTORE => 1,
            TABLESWITCH | LOOKUPSWITCH | MONITORENTER | MONITOREXIT | ATHROW | PUTSTATIC => 1,
            _ => 0,
        },
    }
}
