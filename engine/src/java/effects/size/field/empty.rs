use super::super::fill::{Use, holds};
use super::super::{Frame, Sizes};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ARETURN, INVOKESTATIC, NEW, PUTFIELD};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

const COLLECTIONS: &[&str] = &[
    "java/util/ArrayList",
    "java/util/LinkedList",
    "java/util/HashSet",
    "java/util/LinkedHashSet",
];
const DEPTH: usize = 2;

impl Sizes<'_> {
    pub(super) fn empty(&self, flow: &MethodFlow, at: usize, depth: usize) -> bool {
        if flow.is(at, NEW) {
            let kind = match flow.insn(at).map(|insn| &insn.operand) {
                Some(Operand::Type(kind)) => &**kind,
                _ => return false,
            };
            return COLLECTIONS.contains(&kind) && self.left_alone(flow, at);
        }
        let Some(call) = flow.call(at) else { return false };
        if !flow.is(at, INVOKESTATIC) || descriptor::argument_count(&call.desc) != 0 {
            return false;
        }
        let factory = matches!(&*call.owner, "java/util/List" | "java/util/Set") && &*call.name == "of"
            || &*call.owner == "java/util/Collections" && matches!(&*call.name, "emptyList" | "emptySet");
        if factory {
            return true;
        }
        let found = self.program.declaration(&call.owner, &call.name, &call.desc);
        let Some((node, method)) = found.filter(|(node, method)| node.method(*method).code.is_some()) else {
            return false;
        };
        let callee = self.program.flow(&node, method);
        let mut returns = (0..callee.len()).filter(|at| callee.is(*at, ARETURN)).peekable();
        depth < DEPTH
            && self.left_alone(flow, at)
            && returns.peek().is_some()
            && returns.all(|at| {
                let terminals = Origins::new(&callee).identity(callee.top(at)).terminals;
                terminals
                    .items()
                    .iter()
                    .all(|from| self.empty(&callee, *from as usize, depth + 1))
            })
    }

    fn left_alone(&self, flow: &MethodFlow, made: usize) -> bool {
        self.stays_empty(flow, &|value| holds(flow, value, made), 0)
    }

    fn stays_empty(&self, flow: &MethodFlow, mine: &dyn Fn(Option<Sources<'_>>) -> bool, depth: usize) -> bool {
        self.uses(flow, mine).iter().all(|found| match found {
            Use::Read(_) => true,
            Use::Constructed(at) => flow.call(*at).is_some_and(|call| &*call.desc == "()V"),
            Use::Leaves(at) => flow.is(*at, ARETURN),
            Use::Other(at) => flow.is(*at, PUTFIELD) || depth < DEPTH && self.handed_empty(flow, *at, mine, depth),
            _ => false,
        })
    }

    fn handed_empty(
        &self,
        flow: &MethodFlow,
        at: usize,
        mine: &dyn Fn(Option<Sources<'_>>) -> bool,
        depth: usize,
    ) -> bool {
        let found = self
            .target(flow, at)
            .filter(|(node, method)| node.method(*method).code.is_some());
        let Some((node, method)) = found else { return false };
        let callee = self.program.flow(&node, method);
        let skipped = usize::from(!flow.is(at, INVOKESTATIC));
        let operands = flow.operands(at);
        let mut held = (0..operands.len()).filter(|position| mine(Some(operands[*position])));
        callee.analyzed()
            && held.all(|position| {
                let Some(parameter) = position.checked_sub(skipped) else {
                    return false;
                };
                let slot = callee.parameter_slot(parameter);
                let mine = |value: Option<Sources<'_>>| Origins::new(&callee).identity(value).parameters.contains(slot);
                self.stays_empty(&callee, &mine, depth + 1)
            })
    }

    pub(super) fn nothing(&self, frame: &Frame<'_>, value: Option<Sources<'_>>) -> bool {
        let flow = &frame.flow;
        let identity = Origins::new(flow).identity(value);
        let mut terminals = identity.terminals.items().iter().map(|at| *at as usize);
        if identity.parameters.is_empty() {
            return terminals.all(|at| flow.is(at, ACONST_NULL) || self.skipped(frame, at));
        }
        terminals.next().is_none() && self.unreachable_writer(flow)
    }
}
