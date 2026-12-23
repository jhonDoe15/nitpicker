use super::{Frame, Size, Sizes};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ARRAYLENGTH, GOTO, IRETURN, RETURN};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

const LISTS: &[&str] = &["java/util/ArrayList", "java/util/LinkedList"];
const ADDS: &[&str] = &["add", "addAll", "addFirst", "addLast"];
const DRAINS: &[&str] = &["clear", "remove", "removeIf", "removeAll", "retainAll", "removeFirst", "removeLast", "poll"];
const EACH: &[&str] = &["forEach", "forEachOrdered"];

fn holds(flow: &MethodFlow, value: Option<Sources<'_>>, at: usize) -> bool {
    Origins::new(flow).identity(value).terminals.contains(at as u32)
}

fn only(flow: &MethodFlow, value: Option<Sources<'_>>, at: usize) -> bool {
    let terminals = Origins::new(flow).identity(value).terminals;
    terminals.items() == [at as u32]
}

fn cut_short(flow: &MethodFlow, found: &Loop) -> bool {
    (found.start..=found.end).any(|at| {
        let leaves = flow.is(at, GOTO) && flow.jump(at).is_some_and(|target| target > found.end);
        leaves || (i32::from(IRETURN)..=i32::from(RETURN)).contains(&flow.opcode(at))
    })
}

impl Sizes<'_> {
    pub(super) fn looped(&self, frame: &Frame<'_>, found: &Loop, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let origins = Origins::new(flow);
        let mut bounds = Vec::new();
        for at in found.start..=found.end {
            let leaves = flow.jump(at).is_some_and(|target| target > found.end || target < found.start);
            if flow.is(at, GOTO) || !leaves {
                continue;
            }
            for operand in flow.operands(at) {
                for source in origins.identity(Some(operand)).terminals.items() {
                    let source = *source as usize;
                    if flow.is(source, ARRAYLENGTH) {
                        let array = flow.operands(source).first().copied();
                        bounds.push(self.value(frame, array, depth + 1));
                        continue;
                    }
                    let Some(call) = flow.call(source) else { continue };
                    if &*call.name == "size" {
                        bounds.push(self.value(frame, flow.receiver(source), depth + 1));
                    } else if &*call.name == "hasNext" {
                        let made = self.single_call(flow, flow.receiver(source));
                        let of = made.filter(|made| flow.calls_one_of(*made, &["iterator"]));
                        bounds.push(of.map_or(Size::Unknown, |made| self.value(frame, flow.receiver(made), depth + 1)));
                    }
                }
            }
        }
        (!bounds.is_empty()).then(|| Size::all(bounds))
    }

    pub(super) fn new_collection(&self, frame: &Frame<'_>, made: usize, depth: usize) -> Size {
        let flow = &frame.flow;
        let kind = match flow.insn(made).map(|insn| &insn.operand) {
            Some(Operand::Type(kind)) => &**kind,
            _ => "",
        };
        if !LISTS.contains(&kind) {
            return Size::Unknown;
        }
        let (mut copied, mut grown) = (None, None);
        for at in 0..flow.len() {
            let Some(call) = flow.call(at) else { continue };
            let arguments = descriptor::arguments(&call.desc);
            let mine = holds(flow, flow.receiver(at), made);
            if mine && &*call.name == "<init>" {
                if arguments.first().is_some_and(|kind| kind.ends_with("/Collection;")) {
                    copied = Some(self.value(frame, flow.argument(at, 0), depth + 1));
                }
                continue;
            }
            let loops = self.program.loops(flow);
            let around: Vec<&Loop> = loops.iter().filter(|found| found.contains(at) && !found.contains(made)).collect();
            let handed = (0..arguments.len()).any(|position| holds(flow, flow.argument(at, position), made));
            if handed && !around.is_empty() {
                return Size::Unknown;
            }
            if !mine {
                continue;
            }
            let drained = DRAINS.contains(&&*call.name);
            let counted = &*call.name == "size" && !around.is_empty();
            if drained || counted {
                return Size::Unknown;
            }
            if !ADDS.contains(&&*call.name) {
                continue;
            }
            if !only(flow, flow.receiver(at), made) {
                return Size::Unknown;
            }
            if &*call.name == "addAll" {
                let added = self.value(frame, flow.argument(at, arguments.len() - 1), depth + 1);
                grown = grown.or(added.is_data().then_some(added));
            }
            for found in around.iter().filter(|found| !cut_short(flow, found)) {
                let over = self.looped(frame, found, depth).filter(Size::is_data);
                grown = grown.or(over);
            }
        }
        grown = grown.or_else(|| self.appended_in_lambdas(frame, made, depth));
        match (copied, grown) {
            (_, Some(grown)) => grown,
            (Some(copied), None) => copied,
            _ => Size::Unknown,
        }
    }

    fn appended_in_lambdas(&self, frame: &Frame<'_>, made: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        self.program.lambdas(flow).iter().find_map(|lambda| {
            let consumer = lambda.consumer.filter(|at| flow.calls_one_of(*at, EACH))?;
            if !self.appends(flow, lambda, made) {
                return None;
            }
            Some(self.value(frame, flow.receiver(consumer), depth + 1)).filter(Size::is_data)
        })
    }

    fn appends(&self, flow: &MethodFlow, lambda: &Use, made: usize) -> bool {
        let captured = flow.operands(lambda.index);
        lambda.bodies.iter().any(|body| {
            let receiver = usize::from(body.def().access & ACC_STATIC == 0);
            let held = captured.iter().skip(receiver).enumerate().filter(|(_, value)| holds(flow, Some(value), made));
            let slots: Vec<u32> = held.map(|(position, _)| body.parameter_slot(position)).collect();
            body.analyzed()
                && (0..body.len()).any(|at| {
                    let adds = body.calls_one_of(at, ADDS);
                    let identity = Origins::new(body).identity(body.receiver(at));
                    adds && slots.iter().any(|slot| identity.parameters.contains(*slot))
                })
        })
    }
}
