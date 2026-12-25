//! A method body as ASM's tree API gives it (`MethodNode.instructions` after `ClassReader.accept`): real
//! instructions with resolved operands, and label, line-number and frame pseudo nodes at the places ASM puts them.
//! A node's index equals `InsnList.indexOf` of the same node in ASM.
mod frames;
mod insns;
pub mod opcodes;
mod read;

use super::pool::{Const, Handle, Member};
use std::sync::Arc;

pub(super) use read::read;

/// ASM's frame node types (`Opcodes.F_NEW` to `F_SAME1`).
pub const F_NEW: i8 = -1;
pub const F_FULL: i8 = 0;
pub const F_APPEND: i8 = 1;
pub const F_CHOP: i8 = 2;
pub const F_SAME: i8 = 3;
pub const F_SAME1: i8 = 4;

#[derive(Debug, PartialEq)]
pub struct InvokeDynamic {
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub bootstrap: Handle,
    pub arguments: Vec<Const>,
}

/// A `tableswitch` (keys `min..=max`, `keys` empty) or a `lookupswitch` (`keys` holds one key per target).
#[derive(Debug, PartialEq)]
pub struct Switch {
    pub min: i32,
    pub max: i32,
    pub keys: Vec<i32>,
    /// Node index of the default target.
    pub default: u32,
    /// Node index of each case target.
    pub targets: Vec<u32>,
}

/// The operand of an instruction; which variant an opcode has is the same as the ASM node class it gets.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    /// `InsnNode`.
    None,
    /// `IntInsnNode`: `bipush`, `sipush`, `newarray`.
    Int(i32),
    /// `VarInsnNode`: loads, stores and `ret`.
    Var(u16),
    /// `TypeInsnNode`: an internal name, or an array descriptor.
    Type(Arc<str>),
    /// `FieldInsnNode`.
    Field(Arc<Member>),
    /// `MethodInsnNode`.
    Method(Arc<Member>),
    /// `InvokeDynamicInsnNode`.
    Dynamic(Arc<InvokeDynamic>),
    /// `JumpInsnNode`: the node index of the target label.
    Jump(u32),
    /// `LdcInsnNode`.
    Ldc(Const),
    /// `IincInsnNode`.
    Iinc { var: u16, by: i16 },
    /// `TableSwitchInsnNode` and `LookupSwitchInsnNode`.
    Switch(Arc<Switch>),
    /// `MultiANewArrayInsnNode`.
    MultiNewArray { desc: Arc<str>, dimensions: u8 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Insn {
    pub opcode: u8,
    pub operand: Operand,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// `LabelNode`.
    Label,
    /// `LineNumberNode`: the line and the node index of its label.
    Line {
        line: u16,
        start: u32,
    },
    /// `FrameNode`: its type, one of `F_NEW` to `F_SAME1`.
    Frame {
        kind: i8,
    },
    Insn(Insn),
}

impl Node {
    /// The instruction, or `None` for a pseudo node (ASM's `getOpcode() == -1`).
    pub fn insn(&self) -> Option<&Insn> {
        match self {
            Node::Insn(insn) => Some(insn),
            _ => None,
        }
    }
}

/// `TryCatchBlockNode`: the node indices of its labels; `kind` is `None` for `finally`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TryCatch {
    pub start: u32,
    pub end: u32,
    pub handler: u32,
    pub kind: Option<Arc<str>>,
}

/// The index ASM's `InsnList.indexOf` gives (as -1) for a label that lies inside an instruction.
pub const NOT_IN_LIST: u32 = u32::MAX;

/// `LocalVariableNode`: `start` and `end` are the node indices of its labels, or `NOT_IN_LIST`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVariable {
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub signature: Option<Arc<str>>,
    pub start: u32,
    pub end: u32,
    pub index: u16,
}

#[derive(Debug, Default, PartialEq)]
pub struct Code {
    pub max_stack: u16,
    pub max_locals: u16,
    pub nodes: Vec<Node>,
    pub try_catch: Vec<TryCatch>,
    pub locals: Vec<LocalVariable>,
}

impl Code {
    /// For each node the line of the last line-number node at or before it, 0 before the first.
    pub fn lines(&self) -> Vec<u16> {
        let mut current = 0;
        let line = |node: &Node| {
            if let Node::Line { line, .. } = node {
                current = *line;
            }
            current
        };
        self.nodes.iter().map(line).collect()
    }
}
