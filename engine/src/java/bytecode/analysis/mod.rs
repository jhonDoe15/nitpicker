//! ASM's `Analyzer`: a forward dataflow over a method's node list that keeps, for every node, the frame (locals and
//! operand stack) before it. The values come from an `Interpreter`, as in ASM; `source::SourceInterpreter` tracks
//! which instructions produced each value, `basic::BasicInterpreter` the kind of each value.
//!
//! Same results as ASM 9.9 for the same method: `None` for a node control never reaches, the same merges in the same
//! order, and an error where ASM throws `AnalyzerException`. One known difference: a method with `jsr` or `ret`
//! (class files older than Java 6) is refused here, while ASM analyses its subroutines.
pub mod basic;
mod frame;
pub mod source;

use super::class::{ACC_ABSTRACT, ACC_NATIVE, ACC_STATIC, Method};
use super::code::opcodes::{ATHROW, GOTO, IRETURN, JSR, LOOKUPSWITCH, RET, RETURN, TABLESWITCH};
use super::code::{Code, Insn, Node, Operand, TryCatch};
use super::descriptor;
pub use frame::Frame;

/// Why a method has no frames: the message of ASM's `AnalyzerException`, or the reason the engine refuses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unanalyzable(pub &'static str);

pub const SUBROUTINES: Unanalyzable = Unanalyzable("jsr and ret are not analysed");

pub type Analysed<T> = Result<T, Unanalyzable>;

/// ASM's `Value`.
pub trait Value: Clone + PartialEq {
    /// The number of stack slots: 2 for `long` and `double` values.
    fn size(&self) -> u8;
}

/// ASM's `Interpreter`. `at` is the node index of the instruction; types are descriptors (`I`, `Lp/Name;`, `[J`).
pub trait Interpreter {
    type Value: Value;

    /// `newValue`: a value of a type that is not `void`; `None` for a local that holds nothing yet.
    fn new_value(&mut self, kind: Option<&str>) -> Self::Value;
    fn new_parameter_value(&mut self, _instance_method: bool, _local: usize, kind: &str) -> Self::Value {
        self.new_value(Some(kind))
    }
    fn new_empty_value(&mut self, _local: usize) -> Self::Value {
        self.new_value(None)
    }
    fn new_exception_value(&mut self, _block: &TryCatch, _handler: &Frame<Self::Value>, kind: &str) -> Self::Value {
        self.new_value(Some(kind))
    }
    fn new_operation(&mut self, at: usize, insn: &Insn) -> Analysed<Self::Value>;
    fn copy_operation(&mut self, at: usize, insn: &Insn, value: &Self::Value) -> Analysed<Self::Value>;
    fn unary_operation(&mut self, at: usize, insn: &Insn, value: &Self::Value) -> Analysed<Self::Value>;
    fn binary_operation(&mut self, at: usize, insn: &Insn, first: &Self::Value, second: &Self::Value) -> Analysed<Self::Value>;
    fn ternary_operation(&mut self, at: usize, insn: &Insn, values: [&Self::Value; 3]) -> Analysed<Self::Value>;
    fn nary_operation(&mut self, at: usize, insn: &Insn, values: &[Self::Value]) -> Analysed<Self::Value>;
    /// `expected` is the value of the method's return type; `None` in a `void` method.
    fn return_operation(&mut self, _at: usize, _insn: &Insn, _value: &Self::Value, _expected: Option<&Self::Value>) -> Analysed<()> {
        Ok(())
    }
    fn merge(&mut self, first: &Self::Value, second: &Self::Value) -> Self::Value;
}

struct Analyzer<'a, I: Interpreter> {
    code: &'a Code,
    interpreter: &'a mut I,
    frames: Vec<Option<Frame<I::Value>>>,
    /// For each node the exception table entries that cover it, in table order.
    handlers: Vec<Vec<u32>>,
    queued: Vec<bool>,
    queue: Vec<u32>,
}

/// `new Analyzer<>(interpreter).analyze(owner, method)`: the frame before each node of the method's code. Empty for
/// an abstract or native method.
pub fn analyze<I: Interpreter>(owner: &str, method: &Method, interpreter: &mut I) -> Analysed<Vec<Option<Frame<I::Value>>>> {
    if method.access & (ACC_ABSTRACT | ACC_NATIVE) != 0 {
        return Ok(Vec::new());
    }
    let code = method.code.as_ref().ok_or(Unanalyzable("Execution can fall off the end of the code"))?;
    let size = code.nodes.len();
    if code.nodes.iter().any(|node| matches!(node.insn(), Some(Insn { opcode: JSR | RET, .. }))) {
        return Err(SUBROUTINES);
    }
    let mut handlers = vec![Vec::new(); size];
    for (index, block) in code.try_catch.iter().enumerate() {
        for covered in block.start..block.end {
            handlers[covered as usize].push(index as u32);
        }
    }
    let mut analyzer = Analyzer { code, interpreter, frames: Vec::new(), handlers, queued: vec![false; size], queue: Vec::new() };
    analyzer.frames.resize_with(size, || None);
    analyzer.check_reachable_end()?;
    let (first, returns) = analyzer.initial_frame(owner, method)?;
    if size == 0 {
        return Err(Unanalyzable("no instructions"));
    }
    analyzer.merge(0, &first)?;
    let kinds: Vec<String> = code.try_catch.iter().map(|block| format!("L{};", block.kind.as_deref().unwrap_or("java/lang/Throwable"))).collect();
    while let Some(index) = analyzer.queue.pop() {
        analyzer.queued[index as usize] = false;
        analyzer.step(index as usize, returns.as_ref(), &kinds)?;
    }
    Ok(analyzer.frames)
}

impl<I: Interpreter> Analyzer<'_, I> {
    /// `findSubroutines` without subroutines: it still fails when control can run past the last node.
    fn check_reachable_end(&self) -> Analysed<()> {
        let size = self.code.nodes.len();
        let mut seen = vec![false; size];
        let mut pending = vec![0];
        while let Some(index) = pending.pop() {
            if index >= size {
                return Err(Unanalyzable("Execution can fall off the end of the code"));
            }
            if std::mem::replace(&mut seen[index], true) {
                continue;
            }
            let insn = self.code.nodes[index].insn();
            match insn.map(|insn| &insn.operand) {
                Some(Operand::Jump(target)) => pending.push(*target as usize),
                Some(Operand::Switch(switch)) => {
                    pending.push(switch.default as usize);
                    pending.extend(switch.targets.iter().map(|target| *target as usize));
                }
                _ => {}
            }
            pending.extend(self.handlers[index].iter().map(|block| self.code.try_catch[*block as usize].handler as usize));
            if !matches!(insn.map(|insn| insn.opcode), Some(GOTO | TABLESWITCH | LOOKUPSWITCH | IRETURN..=RETURN | ATHROW)) {
                pending.push(index + 1);
            }
        }
        Ok(())
    }

    /// `computeInitialFrame`: `this`, the arguments, then empty locals; and the value of the return type.
    fn initial_frame(&mut self, owner: &str, method: &Method) -> Analysed<(Frame<I::Value>, Option<I::Value>)> {
        let instance = method.access & ACC_STATIC == 0;
        let mut locals = Vec::new();
        if instance {
            locals.push(self.interpreter.new_parameter_value(true, 0, &format!("L{owner};")));
        }
        for argument in descriptor::arguments(&method.desc) {
            locals.push(self.interpreter.new_parameter_value(instance, locals.len(), argument));
            if descriptor::size(argument) == 2 {
                locals.push(self.interpreter.new_empty_value(locals.len()));
            }
        }
        let wanted = usize::from(self.code.max_locals);
        if locals.len() > wanted {
            return Err(Unanalyzable("Trying to set an inexistant local variable"));
        }
        while locals.len() < wanted {
            locals.push(self.interpreter.new_empty_value(locals.len()));
        }
        let returns = descriptor::returns(&method.desc);
        let expected = (returns != "V").then(|| self.interpreter.new_value(Some(returns)));
        Ok((Frame::new(locals, self.code.max_stack), expected))
    }

    fn merge(&mut self, index: usize, frame: &Frame<I::Value>) -> Analysed<()> {
        let slot = self.frames.get_mut(index).ok_or(Unanalyzable("Execution can fall off the end of the code"))?;
        let changed = match slot {
            Some(old) => old.merge(frame, self.interpreter)?,
            None => {
                *slot = Some(frame.clone());
                true
            }
        };
        if changed && !std::mem::replace(&mut self.queued[index], true) {
            self.queue.push(index as u32);
        }
        Ok(())
    }

    /// One round of the main loop of `Analyzer.analyze` for the node at `index`.
    fn step(&mut self, index: usize, returns: Option<&I::Value>, kinds: &[String]) -> Analysed<()> {
        let code = self.code;
        let mut current = self.frames[index].clone().ok_or(Unanalyzable("queued node without a frame"))?;
        match &code.nodes[index] {
            Node::Insn(insn) => {
                current.execute(index, insn, self.interpreter, returns)?;
                match &insn.operand {
                    Operand::Jump(target) => {
                        if insn.opcode != GOTO {
                            self.merge(index + 1, &current)?;
                        }
                        self.merge(*target as usize, &current)?;
                    }
                    Operand::Switch(switch) => {
                        self.merge(switch.default as usize, &current)?;
                        for target in &switch.targets {
                            self.merge(*target as usize, &current)?;
                        }
                    }
                    _ if insn.opcode != ATHROW && !(IRETURN..=RETURN).contains(&insn.opcode) => {
                        self.merge(index + 1, &current)?;
                    }
                    _ => {}
                }
            }
            _ => self.merge(index + 1, &current)?,
        }
        for position in 0..self.handlers[index].len() {
            let block = &code.try_catch[self.handlers[index][position] as usize];
            let kind = &kinds[self.handlers[index][position] as usize];
            let mut handler = self.frames[index].clone().ok_or(Unanalyzable("queued node without a frame"))?;
            handler.clear_stack();
            let exception = self.interpreter.new_exception_value(block, &handler, kind);
            handler.push(exception.clone())?;
            self.merge(block.handler as usize, &handler)?;
            let mut handler = current.clone();
            handler.clear_stack();
            handler.push(exception)?;
            self.merge(block.handler as usize, &handler)?;
        }
        Ok(())
    }
}
