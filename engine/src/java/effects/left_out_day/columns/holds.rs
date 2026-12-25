use super::super::eval::Eval;
use super::super::exprs::{Expr, Id};
use super::Column;
use super::types::{Seen, declared};
use crate::java::effects::flow::method::MethodFlow;
use rustc_hash::FxHashMap;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

const DEEPEST: usize = 60;
const MOST_STEPS: usize = 20_000;
const SMALL_STEPS: &[&str] = &["withNano", "withSecond", "withMinute"];

#[derive(Default)]
pub struct Holds {
    moments: RefCell<FxHashMap<(Arc<str>, Arc<str>), bool>>,
    columns: RefCell<FxHashMap<(Arc<str>, Arc<str>), Seen>>,
    values: RefCell<FxHashMap<(usize, Id), Seen>>,
    depth: Cell<usize>,
    steps: Cell<usize>,
    cut: Cell<bool>,
}

impl Holds {
    pub fn is_a_moment(&self, eval: &Eval, column: &Column) -> bool {
        let key = (eval.declaring(&column.class, &column.name), column.name.clone());
        if let Some(known) = self.moments.borrow().get(&key) {
            return *known;
        }
        self.columns.borrow_mut().clear();
        self.values.borrow_mut().clear();
        self.steps.set(0);
        self.cut.set(false);
        let seen = self.column(eval, &key.0, &key.1);
        let moment = seen.moment && !seen.day && !self.cut.get();
        self.moments.borrow_mut().insert(key, moment);
        moment
    }

    fn column(&self, eval: &Eval, class: &Arc<str>, name: &Arc<str>) -> Seen {
        let key = (class.clone(), name.clone());
        if let Some(known) = self.columns.borrow().get(&key) {
            return *known;
        }
        self.columns.borrow_mut().insert(key.clone(), Seen::default());
        let Some(mut seen) = eval.ask_field(class, name, declared) else {
            return Seen::default();
        };
        for (flow, index) in eval.writes(class, name) {
            if seen.day {
                break;
            }
            seen = seen.and(self.value(eval, flow, eval.written(flow, *index)));
        }
        self.columns.borrow_mut().insert(key, seen);
        seen
    }

    fn value(&self, eval: &Eval, flow: &Rc<MethodFlow>, value: Id) -> Seen {
        let key = (flow.id, value);
        if let Some(known) = self.values.borrow().get(&key) {
            return *known;
        }
        self.steps.set(self.steps.get() + 1);
        if self.depth.get() > DEEPEST || self.steps.get() > MOST_STEPS {
            self.cut.set(true);
            return Seen::default();
        }
        self.values.borrow_mut().insert(key, Seen::default());
        self.depth.set(self.depth.get() + 1);
        let found = self.found(eval, flow, value);
        self.depth.set(self.depth.get() - 1);
        self.values.borrow_mut().insert(key, found);
        found
    }

    fn found(&self, eval: &Eval, flow: &Rc<MethodFlow>, value: Id) -> Seen {
        let all = |ways: &[Id]| {
            ways.iter()
                .fold(Seen::default(), |seen, way| seen.and(self.value(eval, flow, *way)))
        };
        match eval.exprs.get(value) {
            Expr::Now => Seen {
                moment: true,
                day: false,
            },
            Expr::Midnight { .. } => Seen {
                moment: false,
                day: true,
            },
            Expr::Any(ways) => all(&ways),
            Expr::LeftOut(inner) => all(&[inner]),
            Expr::Step { name, of } if SMALL_STEPS.contains(&&*name) => all(&of[..1]),
            Expr::Step { name, of } if &*name == "withHour" && eval.exprs.get(of[1]) == Expr::Int(0) => Seen {
                moment: false,
                day: true,
            },
            Expr::Step { .. } => {
                let moved = eval.exprs.moved(value).map_or(Seen::default(), |from| all(&[from]));
                Seen { day: false, ..moved }
            }
            Expr::Field { class, name, .. } => self.column(eval, &class, &name),
            Expr::Parameter(slot) => eval.callers(flow).iter().fold(Seen::default(), |seen, caller| {
                let given = eval.given_by(caller, flow).get(&slot).copied();
                given.map_or(seen, |given| seen.and(self.value(eval, &caller.flow, given)))
            }),
            _ => Seen::default(),
        }
    }
}
