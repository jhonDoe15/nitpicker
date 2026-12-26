//! `rules/AccumulatorCopy.java`: `AccumulatorCopyInLoop`, a loop or a `reduce` that makes a new copy of the
//! collection it is building on every round.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ALOAD, ARETURN, ASTORE, GOTO, INVOKESPECIAL, INVOKESTATIC, NEW};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{Identity, Origins, Seq};
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::first_object_argument;
use crate::java::effects::report::Report;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

pub const RULE: &str = "AccumulatorCopyInLoop";

const COPIES: &[(&str, &[&str])] = &[
    ("java/util/List", &["copyOf"]),
    ("java/util/Set", &["copyOf"]),
    ("java/util/Map", &["copyOf"]),
    ("java/util/Arrays", &["copyOf"]),
    ("java/util/stream/Stream", &["concat"]),
    ("com/google/common/collect/Lists", &["newArrayList", "newLinkedList"]),
    (
        "com/google/common/collect/Sets",
        &["newHashSet", "newLinkedHashSet", "newTreeSet"],
    ),
    (
        "com/google/common/collect/Maps",
        &["newHashMap", "newLinkedHashMap", "newTreeMap"],
    ),
    (
        "kotlin/collections/CollectionsKt",
        &[
            "plus",
            "plusElement",
            "minus",
            "minusElement",
            "toMutableList",
            "toList",
            "union",
            "toSet",
            "toMutableSet",
        ],
    ),
    (
        "kotlin/collections/SetsKt",
        &["plus", "minus", "plusElement", "minusElement"],
    ),
    ("kotlin/collections/MapsKt", &["plus", "minus", "toMutableMap", "toMap"]),
    ("kotlin/collections/ArraysKt", &["plus", "plusElement", "copyOf"]),
];
const IMMUTABLE: &str = "com/google/common/collect/Immutable";

/// The copying call and the locals (or parameters) of the accumulator it copies.
struct Copy {
    index: usize,
    slots: Seq,
}

pub fn run(program: &Program, report: &mut Report) {
    for flow in program.summarised().iter().filter(|flow| flow.analyzed()) {
        for found in program.loops(flow).iter() {
            copies_in_loop(report, flow, found);
        }
        for lambda in program.lambdas(flow).iter() {
            reduce_lambda(program, report, flow, lambda);
        }
    }
}

fn copies_in_loop(report: &mut Report, flow: &Rc<MethodFlow>, found: &Loop) {
    let mut reported: HashSet<u32> = HashSet::new();
    for index in found.start..=found.end {
        let slot = flow.var(index).filter(|_| flow.is(index, ASTORE));
        let Some(slot) = slot.filter(|_| !guarded(flow, found, index)) else {
            continue;
        };
        let copy = copied(flow, flow.top(index), |identity| identity.slots.contains(slot));
        let slots = copy.as_ref().map_or(&[][..], |copy| copy.slots.items());
        if carried(flow, found, index, slot) && !slots.iter().any(|slot| reported.contains(slot)) {
            reported.extend(slots);
            record(report, flow, index, slots, "loop");
        }
    }
}

/// Whether a load of the local earlier in the loop can see what this store puts there: the value goes round.
fn carried(flow: &MethodFlow, found: &Loop, store: usize, slot: u32) -> bool {
    let sees = |index: usize| {
        let loads = flow.is(index, ALOAD) && flow.var(index) == Some(slot);
        loads && flow.local(index).is_some_and(|stores| stores.contains(&(store as u32)))
    };
    (found.start..store).any(sees)
}

/// Whether a condition earlier in the loop can jump past the store, staying in the loop.
fn guarded(flow: &MethodFlow, found: &Loop, store: usize) -> bool {
    let skips = |index: usize| {
        !flow.is(index, GOTO)
            && flow
                .jump(index)
                .is_some_and(|target| target > store && target <= found.end)
    };
    (found.start..store).any(skips)
}

fn reduce_lambda(program: &Program, report: &mut Report, flow: &MethodFlow, lambda: &Use) {
    let (Some(consumer), [body]) = (lambda.consumer, &lambda.bodies[..]) else {
        return;
    };
    let Some(call) = flow.call(consumer) else { return };
    let arguments = descriptor::argument_count(&call.desc);
    let accumulator = lambda.argument as i64 == if arguments == 3 { 1 } else { arguments as i64 - 1 };
    if &*call.name != "reduce" || !accumulator || !program.index.is_subtype(&call.owner, "java/util/stream/Stream") {
        return;
    }
    if !body.analyzed() {
        return;
    }
    let slot = body.parameter_slot(lambda.captured);
    for index in 0..body.len() {
        if body.is(index, ARETURN)
            && let Some(copy) = copied(body, body.top(index), |identity| identity.parameters.contains(slot))
        {
            record(report, body, copy.index, copy.slots.items(), "reduce");
        }
    }
}

fn record(report: &mut Report, flow: &MethodFlow, index: usize, slots: &[u32], form: &str) {
    if slots.is_empty() {
        return;
    }
    let mut name: Option<&str> = None;
    for slot in slots {
        let better = |candidate: &&str| name.is_none_or(|name| name.contains('$') && !candidate.contains('$'));
        name = flow.local_name(*slot, index).filter(better).or(name);
    }
    let name = name
        .map_or("accumulator", |name| {
            name.find('$').map_or(name, |dollar| &name[..dollar])
        })
        .to_string();
    let extra = vec![("variable", name.clone().into()), ("form", form.into())];
    report.add(RULE, flow, index, format!("{}|{name}", flow.name()), extra);
}

/// The copying call a value comes from, through the receivers of the calls in between, when it copies what
/// `accumulator` accepts.
fn copied(flow: &MethodFlow, value: Option<Sources<'_>>, accumulator: impl Fn(&Identity) -> bool) -> Option<Copy> {
    let origins = Origins::new(flow);
    let mut queue: VecDeque<u32> = origins.identity(value).terminals.items().iter().copied().collect();
    let mut seen = HashSet::new();
    while seen.len() < 40 {
        let Some(next) = queue.pop_front() else { break };
        if !seen.insert(next) {
            continue;
        }
        let index = next as usize;
        if let Some(copy) = copy_call(flow, index) {
            let operands = flow.operands(copy);
            let offset = usize::from(!flow.is(copy, INVOKESTATIC)).min(operands.len());
            let mut copied = operands[offset..]
                .iter()
                .map(|source| follow_receivers(flow, &origins, source));
            if let Some(identity) = copied.find(&accumulator) {
                let is_parameter = identity.slots.is_empty();
                let slots = if is_parameter {
                    identity.parameters
                } else {
                    identity.slots
                };
                return Some(Copy { index: copy, slots });
            }
        }
        if flow.call(index).is_some() && !flow.is(index, INVOKESTATIC) {
            queue.extend(origins.identity(flow.receiver(index)).terminals.items());
        }
    }
    None
}

/// The identity of a value, with the locals and parameters of the receivers its calls were made on.
fn follow_receivers(flow: &MethodFlow, origins: &Origins<'_>, source: Sources<'_>) -> Identity {
    let mut identity = origins.identity(Some(source));
    let mut queue: VecDeque<u32> = identity.terminals.items().iter().copied().collect();
    let mut seen = HashSet::new();
    while seen.len() < 20 {
        let Some(next) = queue.pop_front() else { break };
        let index = next as usize;
        if seen.insert(next) && flow.call(index).is_some() && !flow.is(index, INVOKESTATIC) {
            let receiver = origins.identity(flow.receiver(index));
            identity.slots.add_all(&receiver.slots);
            identity.parameters.add_all(&receiver.parameters);
            queue.extend(receiver.terminals.items());
        }
    }
    identity
}

/// The node of the call that copies, when the node is such a call or makes an object a copy constructor fills.
fn copy_call(flow: &MethodFlow, index: usize) -> Option<usize> {
    let insn = flow.insn(index)?;
    if let (NEW, Operand::Type(kind)) = (insn.opcode, &insn.operand) {
        return constructor(flow, index, kind);
    }
    let call = flow.call(index)?;
    let immutable = call.owner.starts_with(IMMUTABLE);
    let builder = immutable && call.owner.contains("$Builder") && ["addAll", "putAll"].contains(&&*call.name);
    let listed = COPIES
        .iter()
        .any(|(owner, names)| *owner == &*call.owner && names.contains(&&*call.name));
    (builder || (immutable && &*call.name == "copyOf") || listed).then_some(index)
}

fn constructor(flow: &MethodFlow, created: usize, kind: &str) -> Option<usize> {
    if !kind.starts_with("java/util/") {
        return None;
    }
    for index in created + 1..flow.len() {
        let Some(call) = flow
            .call(index)
            .filter(|call| flow.is(index, INVOKESPECIAL) && &*call.name == "<init>" && &*call.owner == kind)
        else {
            continue;
        };
        let copying = descriptor::argument_count(&call.desc) == 1
            && first_object_argument(&call.desc).is_some_and(|from| from.starts_with("java/util/"));
        let receiver = Origins::new(flow).identity(flow.receiver(index)).terminals;
        if receiver.contains(created as u32) || receiver.contains(created as u32 + 1) {
            return copying.then_some(index);
        }
    }
    None
}
