pub mod rewrite;
mod times;

use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

const DEEPEST: u8 = 40;
const MOST_WAYS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub u32);

pub const UNKNOWN: Id = Id(0);
pub const NOTHING: Id = Id(1);
pub const NOW: Id = Id(2);
pub const TODAY: Id = Id(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub flow: usize,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Expr {
    Unknown,
    Nothing,
    Now,
    Today,
    Parameter(u32),
    Int(i64),
    Text(Arc<str>),
    Class(Arc<str>),
    Constant(Arc<str>),
    Field { of: Id, class: Arc<str>, name: Arc<str> },
    Step { name: Arc<str>, of: Rc<[Id]> },
    Call { place: Place, of: Rc<[Id]> },
    LastDay(Id),
    Midnight { day: Id, place: Place },
    LeftOut(Id),
    Any(Rc<[Id]>),
}

impl Expr {
    fn inner(&self) -> Vec<Id> {
        match self {
            Expr::Field { of, .. } => vec![*of],
            Expr::Step { of, .. } | Expr::Call { of, .. } | Expr::Any(of) => of.to_vec(),
            Expr::LastDay(day) | Expr::Midnight { day, .. } | Expr::LeftOut(day) => vec![*day],
            _ => Vec::new(),
        }
    }
}

struct Known {
    exprs: Vec<Expr>,
    depths: Vec<u8>,
    ids: FxHashMap<Expr, Id>,
}

pub struct Exprs(RefCell<Known>);

impl Default for Exprs {
    fn default() -> Exprs {
        let made = Exprs(RefCell::new(Known {
            exprs: Vec::new(),
            depths: Vec::new(),
            ids: FxHashMap::default(),
        }));
        for expr in [Expr::Unknown, Expr::Nothing, Expr::Now, Expr::Today] {
            made.add(expr);
        }
        made
    }
}

impl Exprs {
    pub fn add(&self, expr: Expr) -> Id {
        let mut known = self.0.borrow_mut();
        if let Some(id) = known.ids.get(&expr) {
            return *id;
        }
        let depth = expr
            .inner()
            .iter()
            .map(|id| known.depths[id.0 as usize] + 1)
            .max()
            .unwrap_or(0);
        if depth > DEEPEST {
            return UNKNOWN;
        }
        let id = Id(known.exprs.len() as u32);
        known.exprs.push(expr.clone());
        known.depths.push(depth);
        known.ids.insert(expr, id);
        id
    }

    pub fn get(&self, id: Id) -> Expr {
        self.0.borrow().exprs[id.0 as usize].clone()
    }

    pub fn any(&self, ways: impl IntoIterator<Item = Id>) -> Id {
        let mut found: Vec<Id> = ways.into_iter().flat_map(|way| self.ways(way)).collect();
        found.sort_unstable();
        found.dedup();
        match found[..] {
            [] => UNKNOWN,
            [only] => only,
            _ if found.len() > MOST_WAYS => UNKNOWN,
            _ => self.add(Expr::Any(found.into())),
        }
    }

    pub fn ways(&self, id: Id) -> Vec<Id> {
        if let Expr::Any(ways) = self.get(id) {
            ways.to_vec()
        } else {
            vec![id]
        }
    }

    pub fn step(&self, name: &str, of: &[Id]) -> Id {
        self.last_day(name, of).unwrap_or_else(|| {
            self.add(Expr::Step {
                name: Arc::from(name),
                of: of.into(),
            })
        })
    }

    pub fn find(&self, id: Id, test: &dyn Fn(Id, &Expr) -> bool) -> bool {
        let (mut open, mut seen) = (vec![id], FxHashSet::default());
        while let Some(next) = open.pop() {
            if !seen.insert(next) {
                continue;
            }
            let expr = self.get(next);
            if test(next, &expr) {
                return true;
            }
            open.extend(expr.inner());
        }
        false
    }

    pub fn holds(&self, id: Id, part: Id) -> bool {
        self.find(id, &|at, _| at == part)
    }

    pub fn has_parameters(&self, id: Id) -> bool {
        self.find(id, &|_, expr| matches!(expr, Expr::Parameter(_)))
    }

    pub fn days(&self, id: Id) -> Vec<Id> {
        let day = |way| {
            if let Expr::Midnight { day, .. } = self.get(way) {
                Some(day)
            } else {
                None
            }
        };
        self.ways(id).into_iter().filter_map(day).collect()
    }
}
