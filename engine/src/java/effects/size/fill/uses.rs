use super::reading::{hashed, reads_argument};
use super::{ADDS, holds};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{
    ARETURN, ASTORE, CHECKCAST, IFNONNULL, IFNULL, INSTANCEOF, INVOKESTATIC, IRETURN, RETURN,
};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::size::{Frame, Size, Sizes};
use std::rc::Rc;

const READS: &[&str] = &[
    "get",
    "getFirst",
    "getLast",
    "size",
    "isEmpty",
    "contains",
    "containsAll",
    "indexOf",
    "lastIndexOf",
    "stream",
    "parallelStream",
    "forEach",
    "toString",
    "hashCode",
    "equals",
    "toArray",
    "iterator",
];
const DEPTH: usize = 3;

pub(in crate::java::effects::size) enum Use {
    Constructed(usize),
    Read(usize),
    Added(usize),
    Captured(usize),
    Leaves(usize),
    Other(usize),
}

impl Use {
    pub(super) fn at(&self) -> usize {
        match self {
            Use::Constructed(at) | Use::Read(at) | Use::Added(at) => *at,
            Use::Captured(at) | Use::Leaves(at) | Use::Other(at) => *at,
        }
    }
}

fn only_steps(flow: &MethodFlow, made: usize) -> bool {
    (made + 1..flow.len()).all(|at| {
        let used = flow.operands(at).iter().any(|operand| {
            Origins::new(flow)
                .identity(Some(operand))
                .terminals
                .contains(made as u32)
        });
        !used
            || flow.calls_one_of(at, &["hasNext", "next"])
            || [ASTORE, CHECKCAST].iter().any(|opcode| flow.is(at, *opcode))
    })
}

fn view(name: &str) -> bool {
    name.starts_with("synchronized") || name.starts_with("checked") || matches!(name, "asLifoQueue" | "newSetFromMap")
}

fn concatenated(flow: &MethodFlow, at: usize) -> bool {
    flow.dynamic(at)
        .is_some_and(|call| &*call.bootstrap.member.owner == "java/lang/invoke/StringConcatFactory")
}

type Mine<'m> = dyn Fn(Option<Sources<'_>>) -> bool + 'm;

impl Sizes<'_> {
    pub(in crate::java::effects::size) fn uses(&self, flow: &MethodFlow, mine: &Mine<'_>) -> Vec<Use> {
        let mut found = Vec::new();
        for at in 0..flow.len() {
            let operands = flow.operands(at);
            let held: Vec<usize> = (0..operands.len())
                .filter(|position| mine(Some(operands[*position])))
                .collect();
            if held.is_empty() {
                continue;
            }
            found.push(self.one_use(flow, at, &held));
        }
        found
    }

    fn one_use(&self, flow: &MethodFlow, at: usize, held: &[usize]) -> Use {
        if flow.is(at, ARETURN) {
            return Use::Leaves(at);
        }
        if [ASTORE, CHECKCAST, IFNULL, IFNONNULL, INSTANCEOF]
            .iter()
            .any(|opcode| flow.is(at, *opcode))
        {
            return Use::Read(at);
        }
        if hashed(flow, at) || concatenated(flow, at) {
            return Use::Read(at);
        }
        if flow.dynamic(at).is_some() {
            return Use::Captured(at);
        }
        let Some(call) = flow.call(at) else {
            return Use::Other(at);
        };
        let (owner, name) = (&*call.owner, &*call.name);
        let receives = !flow.is(at, INVOKESTATIC) && held.contains(&0);
        if receives && held.len() == 1 {
            return match name {
                "<init>" => Use::Constructed(at),
                _ if ADDS.contains(&name) => Use::Added(at),
                "iterator" if !only_steps(flow, at) => Use::Other(at),
                _ if READS.contains(&name) => Use::Read(at),
                _ => Use::Other(at),
            };
        }
        if !receives && reads_argument(owner, name, &call.desc) {
            return Use::Read(at);
        }
        let copies = owner.starts_with("java/util/")
            && ((owner == "java/util/Collections" && name != "addAll" && !view(name))
                || matches!(name, "copyOf" | "<init>" | "addAll" | "containsAll"));
        let joins = owner == "java/lang/String" && name == "join";
        let written = || {
            let declared = self.program.declaration(owner, name, &call.desc);
            declared.is_some_and(|(node, method)| node.method(method).code.is_some())
        };
        let saved = self.program.kinds.is_repository(owner) && !written();
        if !receives && (copies || joins || saved || self.only_read(flow, at, held, 0)) {
            return Use::Leaves(at);
        }
        Use::Other(at)
    }

    fn only_read(&self, flow: &MethodFlow, at: usize, held: &[usize], depth: usize) -> bool {
        let Some((declaring, method)) = self.target(flow, at).filter(|_| depth < DEPTH) else {
            return false;
        };
        if declaring.method(method).code.is_none() {
            return false;
        }
        let callee = self.program.flow(&declaring, method);
        let skipped = usize::from(!flow.is(at, INVOKESTATIC));
        held.iter().all(|position| {
            position
                .checked_sub(skipped)
                .is_some_and(|parameter| self.reads_only(&callee, parameter, depth + 1))
        })
    }

    fn reads_only(&self, callee: &MethodFlow, parameter: usize, depth: usize) -> bool {
        if !callee.analyzed() {
            return false;
        }
        let slot = callee.parameter_slot(parameter);
        let mine = |value: Option<Sources<'_>>| Origins::new(callee).identity(value).parameters.contains(slot);
        self.uses(callee, &mine).iter().all(|found| match found {
            Use::Read(_) => true,
            Use::Leaves(at) => !callee.is(*at, ARETURN) && self.passes(callee, *at, &mine, depth),
            _ => false,
        })
    }

    fn passes(&self, flow: &MethodFlow, at: usize, mine: &Mine<'_>, depth: usize) -> bool {
        let operands = flow.operands(at);
        let held: Vec<usize> = (0..operands.len())
            .filter(|position| mine(Some(operands[*position])))
            .collect();
        depth < DEPTH && self.only_read(flow, at, &held, depth)
    }

    pub(in crate::java::effects::size) fn untouched(&self, flow: &MethodFlow, mine: &Mine<'_>) -> bool {
        self.uses(flow, mine).iter().all(|found| match found {
            Use::Other(_) => false,
            Use::Captured(at) => self.captured_only_read(flow, *at, mine),
            _ => true,
        })
    }

    pub(in crate::java::effects::size) fn captured_only_read(
        &self,
        flow: &MethodFlow,
        at: usize,
        mine: &Mine<'_>,
    ) -> bool {
        let captured = flow.operands(at);
        let lambdas = self.program.lambdas(flow);
        let Some(lambda) = lambdas.iter().find(|lambda| lambda.index == at) else {
            return false;
        };
        !lambda.bodies.is_empty()
            && lambda.bodies.iter().all(|body| {
                let receiver = usize::from(body.def().access & ACC_STATIC == 0);
                let held = captured
                    .iter()
                    .skip(receiver)
                    .enumerate()
                    .filter(|(_, value)| mine(Some(value)));
                held.into_iter().all(|(position, _)| self.reads_only(body, position, 0))
            })
    }

    pub(super) fn appended(&self, frame: &Frame<'_>, made: usize, at: usize, depth: usize) -> Option<Option<Size>> {
        let flow = &frame.flow;
        let lambdas = self.program.lambdas(flow);
        let lambda = lambdas.iter().find(|lambda| lambda.index == at)?;
        let consumer = lambda
            .consumer
            .filter(|at| flow.calls_one_of(*at, &["forEach", "forEachOrdered"]))?;
        let captured = flow.operands(at);
        let mut grown = None;
        for body in &lambda.bodies {
            let receiver = usize::from(body.def().access & ACC_STATIC == 0);
            let held = captured.iter().skip(receiver).enumerate();
            for (position, _) in held.filter(|(_, value)| holds(flow, Some(value), made)) {
                for _ in 0..self.adds_each_time(frame, body, position, depth)? {
                    let over = self.value(frame, flow.receiver(consumer), depth + 1);
                    grown = grown.or(Some(over).filter(Size::is_data));
                }
            }
        }
        self.always(frame, consumer, depth).then_some(grown)
    }

    /// How many places of a lambda add to the collection it captures at `position`, each on every run. Nothing when it
    /// does anything else with it than read it.
    fn adds_each_time(&self, frame: &Frame<'_>, body: &Rc<MethodFlow>, position: usize, depth: usize) -> Option<usize> {
        if !body.analyzed() {
            return None;
        }
        let body_frame = Frame {
            flow: body.clone(),
            caller: None,
            writing: frame.writing,
        };
        let is_return = |at: usize| (i32::from(IRETURN)..=i32::from(RETURN)).contains(&body.opcode(at));
        let slot = body.parameter_slot(position);
        let mine = |value: Option<Sources<'_>>| Origins::new(body).identity(value).parameters.contains(slot);
        let mut count = 0;
        for found in self.uses(body, &mine) {
            match found {
                Use::Read(_) => {}
                Use::Added(add) if !(0..add).any(is_return) && self.always(&body_frame, add, depth) => count += 1,
                _ => return None,
            }
        }
        Some(count)
    }
}
