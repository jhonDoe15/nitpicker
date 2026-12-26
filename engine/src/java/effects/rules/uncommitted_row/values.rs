//! What a value is to a row that was just saved: the row, its id, or an object of the build that holds one of them
//! in a field. Values are followed through locals, conversions, getters, constructors, setters, builders and
//! factories of the build's own classes, into the method a call binds them to.
use super::makes::{Made, Object};
use super::rows;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{
    ACONST_NULL, ARETURN, GETFIELD, ICONST_0, INVOKESPECIAL, IRETURN, LCONST_0, NEW,
};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::inheritance::state::is_this;
use crate::java::effects::kinds::summaries::Call;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

pub(super) const DEPTH: usize = 64;
/// How many values one saved row may ask about.
const STEPS: usize = 6000;
/// Calls of the JDK that give the same id in another form.
const CONVERSIONS: &[&str] = &[
    "toString",
    "valueOf",
    "longValue",
    "intValue",
    "requireNonNull",
    "parseLong",
    "parseInt",
    "fromString",
];
const FRESH: &[&str] = &["random", "generate", "next"];
/// Their `next` gives a value that was there before.
const READERS: &[&str] = &["java/util/Iterator", "java/util/Scanner"];

/// What is known of a value; a value nothing is known of is `None` wherever one is asked for.
#[derive(Clone)]
pub enum Given {
    Row,
    Id,
    /// `null`, zero, or a field nothing set.
    Nothing,
    /// A new id: the method and node that make it.
    Fresh(usize, u32),
    Object(Rc<Object>),
}

/// A method and what is known of its parameters, by local slot.
pub struct Bound {
    pub flow: Rc<MethodFlow>,
    pub slots: Vec<(u32, Given)>,
}

impl Bound {
    pub fn plain(flow: &Rc<MethodFlow>) -> Bound {
        Bound {
            flow: flow.clone(),
            slots: Vec::new(),
        }
    }
}

/// The saved row: the method that saves it, the nodes that give the object there, its class, the names of its id and
/// the id the code made for it.
pub struct Row {
    pub flow: usize,
    pub nodes: Vec<u32>,
    pub entity: String,
    pub ids: Vec<String>,
    pub id: Option<(usize, u32)>,
    /// The object is new only when no row was found or handed in.
    pub maybe: bool,
}

pub struct Tracer<'a> {
    pub program: &'a Program,
    pub row: Option<Row>,
    steps: Cell<usize>,
    /// The objects and bodies being read, by method and node or slot, so that recursive code ends.
    open: RefCell<HashSet<(usize, usize)>>,
}

fn getter_of(property: &str, name: &str) -> bool {
    let rest = name.strip_prefix("get").or_else(|| name.strip_prefix("is"));
    let same = |rest: &str| rest.len() == property.len() && rest.eq_ignore_ascii_case(property);
    name == property || rest.is_some_and(same)
}

/// Whether the name says that the call makes a new id, as `randomUUID`, `generateId` and `nextId` do.
fn makes_id(call: &Member) -> bool {
    let word = |rest: &str| rest.chars().next().is_none_or(char::is_uppercase);
    !call.desc.ends_with(")V")
        && FRESH
            .iter()
            .any(|start| call.name.strip_prefix(start).is_some_and(word))
}

fn merged(first: Option<Given>, second: Given) -> Option<Given> {
    match (first, second) {
        (None | Some(Given::Nothing), other) => Some(other),
        (Some(known), Given::Nothing) => Some(known),
        (Some(Given::Row), Given::Row) => Some(Given::Row),
        (Some(Given::Id), Given::Id) => Some(Given::Id),
        (Some(known @ Given::Fresh(..)), Given::Fresh(..)) => Some(known),
        (Some(Given::Object(known)), Given::Object(other)) if Rc::ptr_eq(&known, &other) => Some(Given::Object(known)),
        (Some(Given::Object(known)), Given::Object(other)) => {
            known.or(&other).map(|either| Given::Object(Rc::new(either)))
        }
        _ => None,
    }
}

impl<'a> Tracer<'a> {
    pub fn new(program: &'a Program) -> Tracer<'a> {
        Tracer {
            program,
            row: None,
            steps: Cell::new(0),
            open: RefCell::default(),
        }
    }

    /// The tracer that knows the row, with its count of values started again.
    pub fn of(program: &'a Program, row: Row) -> Tracer<'a> {
        Tracer {
            program,
            row: Some(row),
            ..Tracer::new(program)
        }
    }

    /// Counts a value or body that is read; `false` when the row has asked about enough of them.
    pub fn step(&self) -> bool {
        self.steps.set(self.steps.get() + 1);
        self.steps.get() <= STEPS
    }

    /// What `read` gives, or `again` when that is being read already.
    pub fn once<T>(&self, key: (usize, usize), again: Option<T>, read: impl FnOnce() -> Option<T>) -> Option<T> {
        if !self.open.borrow_mut().insert(key) {
            return again;
        }
        let found = read();
        self.open.borrow_mut().remove(&key);
        found
    }

    pub fn value(&self, at: &Bound, value: Option<Sources<'_>>, depth: usize) -> Option<Given> {
        if !self.step() || depth > DEPTH || !at.flow.analyzed() {
            return None;
        }
        let identity = Origins::new(&at.flow).identity(value);
        let mut found = None;
        for slot in identity.parameters.items() {
            let (_, given) = at.slots.iter().find(|(known, _)| known == slot)?;
            found = Some(merged(found, given.clone())?);
        }
        for node in identity.terminals.items() {
            found = Some(merged(found, self.node(at, *node, depth)?)?);
        }
        found
    }

    fn node(&self, at: &Bound, node: u32, depth: usize) -> Option<Given> {
        let (flow, index) = (&at.flow, node as usize);
        if self
            .row
            .as_ref()
            .is_some_and(|row| row.flow == flow.id && row.nodes.contains(&node))
        {
            return Some(Given::Row);
        }
        let insn = flow.insn(index)?;
        match &insn.operand {
            _ if [ACONST_NULL, ICONST_0, LCONST_0].contains(&insn.opcode) => Some(Given::Nothing),
            Operand::Type(class) if insn.opcode == NEW => Made::new(self, at, depth).object(node, class),
            Operand::Field(field) if insn.opcode == GETFIELD => self.field(
                &self.value(at, flow.operands(index).first().copied(), depth + 1)?,
                field,
            ),
            Operand::Method(call) => self.result(at, index, call, depth),
            _ => None,
        }
    }

    fn field(&self, holder: &Given, field: &Member) -> Option<Given> {
        match holder {
            Given::Row => self
                .row
                .as_ref()?
                .ids
                .iter()
                .any(|id| **id == *field.name)
                .then_some(Given::Id),
            Given::Object(object) => object.field(&field.name),
            _ => None,
        }
    }

    /// An id made here; the row's own when it is the one the row was given.
    fn fresh(&self, flow: usize, node: u32) -> Given {
        let own = self.row.as_ref().is_some_and(|row| row.id == Some((flow, node)));
        if own { Given::Id } else { Given::Fresh(flow, node) }
    }

    fn converted(&self, at: &Bound, index: usize, call: &Member, depth: usize) -> Option<Given> {
        let operands = at.flow.operands(index);
        let mut known = operands
            .iter()
            .filter_map(|operand| self.value(at, Some(operand), depth + 1));
        match known.next()? {
            Given::Row if &*call.name != "requireNonNull" => None,
            given if CONVERSIONS.contains(&&*call.name) => Some(given),
            Given::Fresh(..) => Some(self.fresh(at.flow.id, index as u32)),
            _ => None,
        }
    }

    fn result(&self, at: &Bound, index: usize, call: &Arc<Member>, depth: usize) -> Option<Given> {
        let flow = &at.flow;
        if makes_id(call) && !self.program.index.is_subtype_of_any(&call.owner, READERS) {
            return Some(self.fresh(flow.id, index as u32));
        }
        if call.owner.starts_with("java/") {
            return self.converted(at, index, call, depth);
        }
        let receiver = flow
            .receiver(index)
            .and_then(|value| self.value(at, Some(value), depth + 1));
        if let (Some(Given::Row), Some(row)) = (&receiver, &self.row) {
            let inherited = self.program.declaration(&row.entity, &call.name, &call.desc).is_none();
            let reads = row.ids.iter().any(|id| getter_of(id, &call.name)) || (inherited && &*call.name == "getId");
            if reads && call.desc.starts_with("()") {
                return Some(Given::Id);
            }
        }
        if self.saved_again(at, index, call, depth) {
            return Some(Given::Row);
        }
        let body = self.bound(at, index, call, receiver.clone(), depth)?;
        self.returned(&body, receiver.as_ref(), depth)
    }

    /// Whether the call saves the row once more, which gives the same row back.
    fn saved_again(&self, at: &Bound, index: usize, call: &Arc<Member>, depth: usize) -> bool {
        let site = Call {
            flow: at.flow.clone(),
            index,
            target: call.clone(),
        };
        let saves = self.row.is_some() && rows::saves(self.program, &site);
        saves && matches!(self.value(at, at.flow.argument(index, 0), depth + 1), Some(Given::Row))
    }

    /// The body a call runs, with what is known of its arguments.
    pub fn bound(
        &self,
        at: &Bound,
        index: usize,
        call: &Member,
        receiver: Option<Given>,
        depth: usize,
    ) -> Option<Bound> {
        self.bound_with(at, index, call, receiver, depth, &|_| None)
    }

    /// `bound`, where `known` tells of some arguments what they are.
    pub fn bound_with(
        &self,
        at: &Bound,
        index: usize,
        call: &Member,
        receiver: Option<Given>,
        depth: usize,
        known: &dyn Fn(Sources<'_>) -> Option<Given>,
    ) -> Option<Bound> {
        let class = match &receiver {
            Some(Given::Object(object)) if !at.flow.is(index, INVOKESPECIAL) => &object.class,
            _ => &*call.owner,
        };
        let flow = self.body(class, call)?;
        let own = receiver.map(|given| (0, given));
        let arguments = (0..descriptor::argument_count(&call.desc)).filter_map(|position| {
            let value = at.flow.argument(index, position)?;
            let given = known(value).or_else(|| self.value(at, Some(value), depth + 1))?;
            Some((flow.parameter_slot(position), given))
        });
        let slots = own.into_iter().chain(arguments).collect();
        Some(Bound { flow, slots })
    }

    /// The method of the build a call runs: the declared one, or the only implementation of an abstract one.
    pub fn body(&self, class: &str, call: &Member) -> Option<Rc<MethodFlow>> {
        let index = &self.program.index;
        let (mut declaring, mut method) = self.program.declaration(class, &call.name, &call.desc)?;
        if program::is_abstract(declaring.method(method)) {
            let [only] = index.implementations(class) else {
                return None;
            };
            (declaring, method) = self.program.declaration(&only.class.name, &call.name, &call.desc)?;
        }
        self.program.body(&declaring, method)
    }

    pub fn returned(&self, body: &Bound, receiver: Option<&Given>, depth: usize) -> Option<Given> {
        let flow = &body.flow;
        let mut found = None;
        for index in (0..flow.len()).filter(|index| (IRETURN..=ARETURN).contains(&(flow.opcode(*index) as u8))) {
            if flow.insn(index).is_none() || !flow.reached(index) {
                continue;
            }
            let value = flow.top(index);
            let given = match (&receiver, value.is_some_and(|value| is_this(flow, value))) {
                (Some(Given::Object(object)), true) => {
                    let puts = Made::new(self, body, depth + 1).puts(0)?;
                    Given::Object(Rc::new(object.with(puts)))
                }
                _ => self.value(body, value, depth + 1)?,
            };
            found = Some(merged(found, given)?);
        }
        found
    }
}
