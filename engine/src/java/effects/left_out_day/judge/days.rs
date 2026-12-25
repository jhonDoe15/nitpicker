use super::super::columns::types::stored;
use super::super::eval::Eval;
use super::super::exprs::{Expr, Id};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::MethodFlow;
use rustc_hash::FxHashMap;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

const DEEPEST: usize = 100;
const MOST_STEPS: usize = 20_000;
const DAY: &str = "Ljava/time/LocalDate;";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Day {
    pub picked: bool,
    pub last: bool,
    pub today: bool,
    pub unclear: bool,
}

fn parameters(flow: &MethodFlow) -> Vec<&str> {
    descriptor::arguments(&flow.def().desc)
}

const UNCLEAR: Day = Day {
    picked: false,
    last: false,
    today: false,
    unclear: true,
};
const PICKED: Day = Day {
    picked: true,
    last: false,
    today: false,
    unclear: false,
};

impl Day {
    fn and(self, other: Day) -> Day {
        Day {
            picked: self.picked || other.picked,
            last: self.last || other.last,
            today: self.today || other.today,
            unclear: self.unclear || other.unclear,
        }
    }
}

pub struct Days<'a> {
    eval: &'a Eval<'a>,
    shared: bool,
    known: RefCell<FxHashMap<(usize, Id), Day>>,
    fields: RefCell<FxHashMap<(Arc<str>, Arc<str>), Day>>,
    depth: Cell<usize>,
    steps: Cell<usize>,
}

impl<'a> Days<'a> {
    pub fn new(eval: &'a Eval<'a>, shared: bool) -> Days<'a> {
        let (known, fields) = Default::default();
        Days {
            eval,
            shared,
            known,
            fields,
            depth: Cell::new(0),
            steps: Cell::new(0),
        }
    }

    pub fn begin(&self) {
        self.steps.set(0);
    }

    pub fn of(&self, flow: &Rc<MethodFlow>, day: Id) -> Day {
        let key = (flow.id, day);
        if let Some(known) = self.known.borrow().get(&key) {
            return *known;
        }
        self.steps.set(self.steps.get() + 1);
        if self.depth.get() > DEEPEST || self.steps.get() > MOST_STEPS {
            return UNCLEAR;
        }
        self.known.borrow_mut().insert(key, UNCLEAR);
        self.depth.set(self.depth.get() + 1);
        let found = self.find(flow, day);
        self.depth.set(self.depth.get() - 1);
        self.known.borrow_mut().insert(key, found);
        found
    }

    fn find(&self, flow: &Rc<MethodFlow>, day: Id) -> Day {
        let exprs = &self.eval.exprs;
        match exprs.get(day) {
            Expr::Nothing => Day::default(),
            Expr::Today => Day {
                today: true,
                ..Day::default()
            },
            Expr::LastDay(_) => Day {
                last: true,
                ..Day::default()
            },
            Expr::Any(ways) => ways
                .iter()
                .fold(Day::default(), |all, way| all.and(self.of(flow, *way))),
            Expr::Step { name, of } if &*name == "parse" => {
                let written = matches!(of.first().map(|text| exprs.get(*text)), Some(Expr::Text(_)) | None);
                let named = exprs.find(day, &|_, expr| matches!(expr, Expr::LeftOut(_)));
                if written || named { UNCLEAR } else { PICKED }
            }
            Expr::Parameter(slot) => self.parameter(flow, slot),
            Expr::Field { class, name, .. } => self.field(&class, &name),
            _ => UNCLEAR,
        }
    }

    fn parameter(&self, flow: &Rc<MethodFlow>, slot: u32) -> Day {
        let eval = self.eval;
        let callers = eval.callers(flow);
        let mut found = Day::default();
        for caller in callers {
            let given = eval.given_by(caller, flow).get(&slot).copied();
            found = found.and(given.map_or(UNCLEAR, |given| self.of(&caller.flow, given)));
        }
        if callers.is_empty() || eval.is_entry(flow) {
            found = found.and(self.given_from_outside(flow, slot));
        }
        found
    }

    pub fn given_from_outside(&self, flow: &Rc<MethodFlow>, slot: u32) -> Day {
        let Some(at) = (0..parameters(flow).len()).find(|at| flow.parameter_slot(*at) == slot) else {
            return UNCLEAR;
        };
        let unseen = self.shared && self.eval.may_be_called_from_outside(flow);
        let named = super::names::says_left_out(flow.def(), at);
        if parameters(flow)[at] != DAY || unseen || named {
            UNCLEAR
        } else {
            PICKED
        }
    }

    fn field(&self, class: &Arc<str>, name: &Arc<str>) -> Day {
        let key = (class.clone(), name.clone());
        if let Some(known) = self.fields.borrow().get(&key) {
            return *known;
        }
        self.fields.borrow_mut().insert(key.clone(), UNCLEAR);
        let found = self.find_field(class, name);
        self.fields.borrow_mut().insert(key, found);
        found
    }

    fn find_field(&self, class: &Arc<str>, name: &Arc<str>) -> Day {
        let eval = self.eval;
        let of_a_row = eval.lineage(class).iter().any(|loaded| stored(loaded));
        if of_a_row || eval.ask_field(class, name, |_, field| &*field.desc == DAY) != Some(true) {
            return UNCLEAR;
        }
        let writes = eval.writes(class, name);
        if writes.is_empty() {
            return PICKED;
        }
        writes.iter().fold(Day::default(), |all, (flow, index)| {
            all.and(self.of(flow, eval.written(flow, *index)))
        })
    }
}
