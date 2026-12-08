//! Compiled Java classes the way ASM 9.9 shows them to a bytecode analysis, without a JVM: the class with its
//! members and annotations (`class`), each method body as a node list whose indices equal those of ASM's tree API
//! (`code`), and ASM's frame analysis over that list with a pluggable interpreter (`analysis`).
//!
//! The reader and the analyser are ports of ASM's `ClassReader`, `Analyzer`, `Frame`, `SourceInterpreter` and
//! `BasicInterpreter` (BSD-3-Clause, notice in `engine/licenses/ASM-BSD.txt`). `types/classfile.rs` stays the
//! reader of the type index and skips method bodies; this module is for the passes that read them.
//!
//! Known differences from ASM, all on class files compilers do not write:
//! - a method with `jsr` or `ret` (before Java 6) has no frames here: `analysis::SUBROUTINES`;
//! - a jump or exception range that points inside an instruction makes the class unreadable, where ASM returns a
//!   label node that is in no list (a variable range does the same in both: `code::NOT_IN_LIST`);
//! - an unpaired surrogate in a string constant reads as U+FFFD;
//! - opcodes above 201, which only ASM's own writer uses between two passes, make the class unreadable;
//! - a `Code` attribute whose code is longer than the attribute itself is unreadable, so that the work stays in
//!   step with the size of the file; ASM reads on into the bytes that follow;
//! - dynamic constants nested more than 16 deep are unreadable;
//! - names and descriptors are not validated: a missing name (pool index 0) is unreadable here and `null` in ASM,
//!   and a descriptor that is no type, or an index to a pool entry of the wrong kind, is taken as it comes where
//!   ASM throws while reading or analysing (#3204 lists the cases found).
pub mod analysis;
pub mod annotations;
pub mod class;
pub mod code;
pub mod descriptor;
pub mod dump;
pub mod pool;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_hostile;
