mod across;
mod calls;
mod field;
mod fill;
mod mybatis;
mod probe;
mod sources;

use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ANEWARRAY, GETSTATIC, LCONST_0, LCONST_1, NEW, NEWARRAY};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub use probe::probe;

const DEPTH: usize = 10;
const STEPS: usize = 4000;

#[derive(Debug, Clone, PartialEq)]
pub enum Size {
    Data { from: String, filtered: bool },
    Fixed,
    Unknown,
}

impl Size {
    pub fn data(from: impl Into<String>, filtered: bool) -> Size {
        Size::Data {
            from: from.into(),
            filtered,
        }
    }

    pub fn is_data(&self) -> bool {
        matches!(self, Size::Data { .. })
    }

    fn join(self, other: Size) -> Size {
        match (self, other) {
            (Size::Data { from, filtered }, Size::Data { filtered: second, .. }) => Size::Data {
                from,
                filtered: filtered || second,
            },
            (Size::Fixed, Size::Fixed) => Size::Fixed,
            _ => Size::Unknown,
        }
    }

    fn all(found: impl IntoIterator<Item = Size>) -> Size {
        found.into_iter().reduce(Size::join).unwrap_or(Size::Unknown)
    }
}

#[derive(Clone)]
struct Frame<'f> {
    flow: Rc<MethodFlow>,
    caller: Option<(&'f Frame<'f>, usize)>,
    writing: bool,
}

impl Frame<'_> {
    fn root(flow: Rc<MethodFlow>) -> Frame<'static> {
        Frame {
            flow,
            caller: None,
            writing: false,
        }
    }

    fn writing(flow: Rc<MethodFlow>) -> Frame<'static> {
        Frame {
            flow,
            caller: None,
            writing: true,
        }
    }
}

pub struct Sizes<'a> {
    program: &'a Program,
    steps: Cell<usize>,
    places: OnceCell<across::Places>,
    roots: Vec<String>,
    mappers: OnceCell<mybatis::Mappers>,
    active: RefCell<HashSet<across::Named>>,
    fields: RefCell<HashMap<across::Named, bool>>,
}

impl<'a> Sizes<'a> {
    pub fn new(program: &'a Program, roots: Vec<String>) -> Sizes<'a> {
        let (steps, places, mappers) = (Cell::new(0), OnceCell::new(), OnceCell::new());
        let (active, fields) = (RefCell::default(), RefCell::default());
        Sizes {
            program,
            steps,
            places,
            roots,
            mappers,
            active,
            fields,
        }
    }

    pub fn of(&self, flow: &Rc<MethodFlow>, value: Option<Sources<'_>>) -> Size {
        self.steps.set(0);
        self.value(&Frame::root(flow.clone()), value, 0)
    }

    fn value(&self, frame: &Frame<'_>, value: Option<Sources<'_>>, depth: usize) -> Size {
        self.steps.set(self.steps.get() + 1);
        let flow = &frame.flow;
        if depth > DEPTH || self.steps.get() > STEPS || !flow.analyzed() || value.is_none() {
            return Size::Unknown;
        }
        let identity = Origins::new(flow).identity(value);
        let terminals = identity.terminals.items().iter().map(|at| *at as usize);
        let produced =
            terminals.filter(|at| !flow.is(*at, ACONST_NULL) && !(frame.writing && self.skipped(frame, *at)));
        let mut found: Vec<Size> = produced.map(|at| self.terminal(frame, at, depth)).collect();
        for position in 0..descriptor::argument_count(&flow.def().desc) {
            let slot = flow.parameter_slot(position);
            if identity.parameters.contains(slot) || identity.slots.contains(slot) {
                let mine = |value: Option<Sources<'_>>| Origins::new(flow).identity(value).parameters.contains(slot);
                let sent = self.parameter(frame, position, depth);
                let changed = sent.is_data() && !self.unchanged(frame, &mine);
                found.push(if changed { Size::Unknown } else { sent });
            }
        }
        Size::all(found)
    }

    fn terminal(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Size {
        let flow = &frame.flow;
        if flow.is(at, GETSTATIC) {
            let fixed = self.program.fixed_source(flow, Some(&[at as u32]), 0);
            return if fixed { Size::Fixed } else { Size::Unknown };
        }
        if flow.is(at, NEW) {
            return self.new_collection(frame, at, depth);
        }
        if flow.is(at, NEWARRAY) || flow.is(at, ANEWARRAY) {
            return if self.constant(flow, flow.top(at)) {
                Size::Fixed
            } else {
                Size::Unknown
            };
        }
        if flow.field(at).is_some() {
            return self.field(flow, at, depth);
        }
        let Some(call) = flow.call(at) else {
            return Size::Unknown;
        };
        let found = self.call(frame, at, depth);
        let kept = self.holds_elements(descriptor::returns(&call.desc));
        if found.is_data() && kept && !self.unchanged(frame, &|value| fill::holds(flow, value, at)) {
            return Size::Unknown;
        }
        found
    }

    fn holds_elements(&self, desc: &str) -> bool {
        let kind = desc.strip_prefix('L').and_then(|rest| rest.strip_suffix(';'));
        kind.is_some_and(|kind| {
            let index = &self.program.index;
            index.is_subtype(kind, "java/util/Collection") || index.is_subtype(kind, "java/util/Map")
        })
    }

    fn constant(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        let terminals = Origins::new(flow).identity(value).terminals;
        let [single] = terminals.items() else { return false };
        let at = *single as usize;
        let loaded = flow.insn(at).map(|insn| &insn.operand);
        int_constant(flow, at).is_some()
            || flow.is(at, LCONST_0)
            || flow.is(at, LCONST_1)
            || matches!(loaded, Some(Operand::Ldc(Const::Int(_) | Const::Long(_))))
    }
}
