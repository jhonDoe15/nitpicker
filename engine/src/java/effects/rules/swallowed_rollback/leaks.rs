//! What a handler leaves behind (a flag, a list of errors, a last failure), and whether the code after it throws
//! because of that, rolls back on purpose or goes on.
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::*;
use crate::java::bytecode::code::{Operand, TryCatch};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{self, Origins};
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::reach;
use std::collections::HashSet;

/// Calls that change what their receiver holds.
const CHANGES: &[&str] = &[
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "put",
    "putIfAbsent",
    "merge",
    "compute",
    "computeIfAbsent",
    "append",
    "offer",
    "push",
    "set",
    "compareAndSet",
    "increment",
    "incrementAndGet",
    "getAndIncrement",
];
const ROLLBACK: &str = "setRollbackOnly";

/// An object as two places of a method see it.
#[derive(PartialEq, Eq, Hash, Clone)]
pub enum Key {
    Node(u32),
    Parameter(u32),
    Field(String),
}

pub fn keys(flow: &MethodFlow, value: Option<Sources<'_>>) -> Vec<Key> {
    let identity = Origins::new(flow).identity(value);
    let node = |at: &u32| match flow.field(*at as usize) {
        Some(field) => Key::Field(field.name.to_string()),
        None => Key::Node(*at),
    };
    let parameters = identity.parameters.items().iter().map(|slot| Key::Parameter(*slot));
    identity.terminals.items().iter().map(node).chain(parameters).collect()
}

pub struct Effects {
    /// The nodes whose values exist because of the failure.
    nodes: Vec<bool>,
    pub keys: HashSet<Key>,
}

impl Effects {
    pub fn new(flow: &MethodFlow, node: Option<usize>, keys: HashSet<Key>) -> Effects {
        let nodes = (0..flow.len()).map(|at| Some(at) == node).collect();
        Effects { nodes, keys }
    }

    /// What only runs once the handler at the node has taken a failure, and what it changes.
    pub fn of_handler(flow: &MethodFlow, handler: usize) -> Effects {
        let along = reach::after(flow, handler.saturating_sub(1), false);
        let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch[..]);
        let entry = |block: &TryCatch| block.handler as usize == handler && block.kind.is_some();
        let plain = reach::handled_only(flow);
        let nodes: Vec<bool> = match blocks.iter().any(entry) {
            true => along.iter().zip(&plain).map(|(along, plain)| *along && *plain).collect(),
            false => vec![false; flow.len()],
        };
        let mut nodes = nodes;
        for (at, node) in nodes.iter_mut().enumerate() {
            *node = *node && !steps_loop(flow, at);
        }
        let mut keys = HashSet::new();
        for at in (0..flow.len()).filter(|at| nodes[*at]) {
            if let Some(field) = flow.field(at).filter(|_| flow.is(at, PUTFIELD) || flow.is(at, PUTSTATIC)) {
                keys.insert(Key::Field(field.name.to_string()));
            }
            if flow.calls_one_of(at, CHANGES) {
                keys.extend(self::keys(flow, flow.receiver(at)));
            }
        }
        Effects { nodes, keys }
    }

    fn reaches(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        let written = |at: usize| flow.local(at).is_some_and(|stores| stores.iter().any(|s| self.nodes[*s as usize]));
        Origins::new(flow).depends_on(value, |at| {
            if self.nodes[at] || self.keys.contains(&Key::Node(at as u32)) {
                return true;
            }
            let field = flow.field(at).is_some_and(|f| self.keys.contains(&Key::Field(f.name.to_string())));
            let slot = || flow.var(at).filter(|_| flow.local(at).is_some_and(<[u32]>::is_empty));
            let parameter = || slot().is_some_and(|slot| self.keys.contains(&Key::Parameter(slot)));
            field || (origins::is_load(flow, at) && (written(at) || parameter()))
        })
    }

    fn depends(&self, flow: &MethodFlow, at: usize) -> bool {
        flow.operands(at).iter().any(|operand| self.reaches(flow, Some(operand)))
    }
}

/// Whether the node counts the rounds of a loop around it, which the loop tests whether anything failed or not.
fn steps_loop(flow: &MethodFlow, at: usize) -> bool {
    let Some(Operand::Iinc { var, .. }) = flow.insn(at).map(|insn| &insn.operand) else { return false };
    let back = (at..flow.len()).filter_map(|from| flow.jump(from).filter(|to| *to <= at).map(|to| (to, from)));
    back.into_iter().any(|(head, end)| {
        let test = (head..end).find(|node| flow.jump(*node).is_some_and(|_| !flow.is(*node, GOTO)));
        test.is_some_and(|test| (head..test).any(|node| flow.var(node) == Some(u32::from(*var))))
    })
}

fn returns(flow: &MethodFlow, at: usize) -> bool {
    (i32::from(IRETURN)..=i32::from(RETURN)).contains(&flow.opcode(at))
}

fn has(method: &Method, test: &dyn Fn(u8, &Operand) -> bool) -> bool {
    let nodes = method.code.iter().flat_map(|code| code.nodes.iter());
    nodes.filter_map(|node| node.insn()).any(|insn| test(insn.opcode, &insn.operand))
}

/// What a call does to the path it is on.
enum Call {
    Passes,
    RollsBack,
    Throws,
}

fn call(program: &Program, flow: &MethodFlow, at: usize, effects: &Effects) -> Call {
    let Some(target) = flow.call(at) else { return Call::Passes };
    if &*target.name == ROLLBACK {
        return Call::RollsBack;
    }
    if &*target.name == "throwOnFailure" && effects.depends(flow, at) {
        return Call::Throws;
    }
    let found = program.declaration(&target.owner, &target.name, &target.desc);
    let Some((owner, method)) = found else { return Call::Passes };
    let method = owner.method(method);
    if method.code.is_none() {
        return Call::Passes;
    }
    if has(method, &|_, operand| matches!(operand, Operand::Method(call) if &*call.name == ROLLBACK)) {
        return Call::RollsBack;
    }
    let throws = has(method, &|opcode, _| opcode == ATHROW);
    let never = !has(method, &|opcode, _| (IRETURN..=RETURN).contains(&opcode));
    if throws && (never || effects.depends(flow, at)) { Call::Throws } else { Call::Passes }
}

#[derive(Default)]
pub struct Walked {
    pub returns: bool,
    /// The nodes that throw.
    pub throws: Vec<usize>,
}

/// The nodes after one along jumps and fall-through, as far as `choose` lets the walk go.
fn walk(program: &Program, flow: &MethodFlow, start: usize, effects: &Effects, prune: bool) -> Walked {
    let mut found = Walked::default();
    let mut seen = vec![false; flow.len()];
    let mut stack = vec![start];
    while let Some(at) = stack.pop() {
        if at >= flow.len() || seen[at] {
            continue;
        }
        seen[at] = true;
        match call(program, flow, at, effects) {
            Call::RollsBack => continue,
            Call::Throws => {
                found.throws.push(at);
                continue;
            }
            Call::Passes => {}
        }
        match flow.insn(at).map(|insn| &insn.operand) {
            _ if returns(flow, at) => found.returns = true,
            _ if flow.is(at, ATHROW) => found.throws.push(at),
            Some(Operand::Jump(target)) if flow.is(at, GOTO) => stack.push(*target as usize),
            Some(Operand::Jump(target)) => {
                let sides = [*target as usize, at + 1];
                let decided = prune && !effects.nodes[at] && effects.depends(flow, at);
                let ends = |side: &usize| !walk(program, flow, *side, effects, false).returns;
                let ending: Vec<usize> = sides.into_iter().filter(|side| decided && ends(side)).collect();
                stack.extend(if ending.len() == 1 { ending } else { sides.to_vec() });
            }
            Some(Operand::Switch(switch)) => {
                stack.push(switch.default as usize);
                stack.extend(switch.targets.iter().map(|target| *target as usize));
            }
            _ => stack.push(at + 1),
        }
    }
    found
}

/// Where the code gets from the node: a condition that depends on the failure, with one side that only throws,
/// takes that side.
pub fn search(program: &Program, flow: &MethodFlow, start: usize, effects: &Effects) -> Walked {
    walk(program, flow, start, effects, true)
}
