use super::super::facts::{Act, Control, Doubt, Facts, Fate, Helper, Lent, Place, Statement, Transaction};
use super::message::Lost;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone)]
pub struct Inner {
    pub place: Place,
    pub lost: Option<Lost>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Question {
    Writes,
    Fails,
    Surfaces,
    Undoes,
}

type Dropped = HashMap<(*const Helper, bool, usize), Rc<Vec<Inner>>>;

pub struct Helpers<'a> {
    by_path: HashMap<(&'a str, usize), Vec<&'a Helper>>,
    by_name: HashMap<(&'a str, usize, usize), Vec<&'a Helper>>,
    endless: HashSet<&'a str>,
    answers: RefCell<HashMap<(Question, *const Helper, usize), bool>>,
    opened: RefCell<HashMap<(*const Helper, usize), (usize, usize)>>,
    dropped: RefCell<Dropped>,
}

impl<'a> Helpers<'a> {
    pub fn of(facts: &'a [Facts]) -> Helpers<'a> {
        let mut by_path: HashMap<(&str, usize), Vec<&Helper>> = HashMap::new();
        let mut by_name: HashMap<(&str, usize, usize), Vec<&Helper>> = HashMap::new();
        for helper in facts.iter().flat_map(|facts| &facts.helpers) {
            if let Some(path) = &helper.path {
                by_path.entry((path, helper.position)).or_default().push(helper);
            }
            by_name
                .entry((&helper.name, helper.position, helper.count))
                .or_default()
                .push(helper);
        }
        Helpers {
            by_path,
            by_name,
            endless: facts
                .iter()
                .flat_map(|facts| facts.endless.iter().map(String::as_str))
                .collect(),
            answers: RefCell::default(),
            opened: RefCell::default(),
            dropped: RefCell::default(),
        }
    }

    fn get(&self, lent: &Lent) -> Option<&'a Helper> {
        let by_path = lent
            .path
            .as_deref()
            .and_then(|path| self.by_path.get(&(path, lent.position)));
        let found = by_path.or_else(|| self.by_name.get(&(lent.name.as_str(), lent.position, lent.count)))?;
        match found.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    fn remembered(&self, question: Question, helper: &Helper, depth: usize, answer: impl Fn() -> bool) -> bool {
        let key = (question, std::ptr::from_ref(helper), depth);
        if let Some(known) = self.answers.borrow().get(&key) {
            return *known;
        }
        let found = answer();
        self.answers.borrow_mut().insert(key, found);
        found
    }

    pub fn writes(&self, one: &Statement, depth: usize) -> bool {
        match &one.act {
            Act::Run { writes } => *writes,
            Act::Lent(lent) if depth > 0 => self.get(lent).is_some_and(|helper| {
                let inside = || helper.statements.iter().any(|inner| self.writes(inner, depth - 1));
                self.remembered(Question::Writes, helper, depth, inside)
            }),
            _ => false,
        }
    }

    pub fn fails(&self, lent: &Lent, depth: usize) -> bool {
        self.get(lent)
            .filter(|helper| helper.gives_result)
            .is_some_and(|helper| {
                let is_passed_on = |inner: &Statement| match &inner.act {
                    Act::Run { .. } => inner.fate == Fate::Passed,
                    Act::Lent(lent) => inner.fate == Fate::Passed && depth > 0 && self.fails(lent, depth - 1),
                    Act::Opaque => false,
                };
                self.remembered(Question::Fails, helper, depth, || {
                    helper.statements.iter().any(is_passed_on)
                })
            })
    }

    fn surfaces(&self, lent: &Lent, depth: usize) -> bool {
        let Some(helper) = self.get(lent) else { return true };
        let is_kept = |inner: &Statement| {
            inner.fate != Fate::Dropped
                && match &inner.act {
                    Act::Lent(lent) => depth == 0 || self.surfaces(lent, depth - 1),
                    _ => true,
                }
        };
        let inside = || helper.statements.iter().any(is_kept);
        !helper.controls.is_empty() || self.remembered(Question::Surfaces, helper, depth, inside)
    }

    fn undoes(&self, lent: &Lent, depth: usize) -> bool {
        let Some(helper) = self.get(lent) else { return false };
        let is_inside = |inner: &Statement| match &inner.act {
            Act::Lent(lent) => depth > 0 && self.undoes(lent, depth - 1),
            _ => false,
        };
        helper.controls.contains(&Control::Undo)
            || self.remembered(Question::Undoes, helper, depth, || {
                helper.statements.iter().any(is_inside)
            })
    }

    pub fn ends(&self, statements: &[Statement], unless: &[Doubt<String>], depth: usize) -> bool {
        unless.iter().any(|doubt| match doubt {
            Doubt::Call(name) => self.endless.contains(name.as_str()),
            Doubt::Each(branches) => branches.iter().all(|branch| self.ends(statements, branch, depth)),
            Doubt::Statement(at) => match &statements[*at].act {
                Act::Lent(lent) => {
                    self.undoes(lent, depth) || statements[*at].fate != Fate::Dropped && self.surfaces(lent, depth)
                }
                _ => true,
            },
        })
    }

    fn opens(&self, lent: &Lent, depth: usize) -> (usize, usize) {
        let Some(helper) = self.get(lent) else { return (0, 0) };
        let key = (std::ptr::from_ref(helper), depth);
        if let Some(known) = self.opened.borrow().get(&key) {
            return *known;
        }
        let mut found = (0, 0);
        let own = |wanted: Control| helper.controls.iter().filter(|control| **control == wanted).count();
        for inner in helper.statements.iter().filter(|_| depth > 0) {
            if let Act::Lent(lent) = &inner.act {
                let (opened, closed) = self.opens(lent, depth - 1);
                found = (found.0.max(opened), found.1.max(closed));
            }
        }
        found = (found.0 + own(Control::Save), found.1 + own(Control::Release));
        self.opened.borrow_mut().insert(key, found);
        found
    }

    pub fn left_out(&self, statements: &[Statement], depth: usize) -> Vec<bool> {
        let mut open = 0usize;
        let mut found = Vec::with_capacity(statements.len());
        for one in statements {
            let is_cancelled = one
                .after_failure_of
                .iter()
                .any(|other| self.writes(&statements[*other], depth));
            found.push(open > 0 || one.is_saved || is_cancelled);
            if let Act::Lent(lent) = &one.act {
                let (opened, closed) = self.opens(lent, depth);
                open = (open + opened).saturating_sub(closed);
            }
        }
        found
    }

    pub fn dropped_in(&self, lent: &Lent, is_ignored: bool, depth: usize) -> Rc<Vec<Inner>> {
        let Some(helper) = self.get(lent).filter(|_| depth > 0) else {
            return Rc::default();
        };
        let key = (std::ptr::from_ref(helper), is_ignored, depth);
        if let Some(known) = self.dropped.borrow().get(&key) {
            return Rc::clone(known);
        }
        let found = Rc::new(self.dropped_by(helper, is_ignored, depth));
        self.dropped.borrow_mut().insert(key, Rc::clone(&found));
        found
    }

    fn dropped_by(&self, helper: &Helper, is_ignored: bool, depth: usize) -> Vec<Inner> {
        let mut found: Vec<Inner> = Vec::new();
        let mut places: HashMap<Place, usize> = HashMap::new();
        let mut add = |inner: Inner| {
            let at = *places.entry(inner.place.clone()).or_insert(found.len());
            match found.get_mut(at) {
                Some(known) => known.lost = known.lost.take().or(inner.lost),
                None => found.push(inner),
            }
        };
        let left_out = self.left_out(&helper.statements, depth);
        for (one, _) in helper.statements.iter().zip(left_out).filter(|(_, is_out)| !is_out) {
            let own = || {
                let writes = |other: &&usize| self.writes(&helper.statements[**other], depth);
                let before = one
                    .others
                    .iter()
                    .find(writes)
                    .map(|other| helper.statements[*other].place.clone());
                before
                    .map(Lost::At)
                    .or_else(|| one.passes.iter().find(writes).map(|_| Lost::OtherPasses))
            };
            let ends = |unless: &[Doubt<String>]| self.ends(&helper.statements, unless, depth);
            let is_dropped = one.fate == Fate::Dropped && one.failed.returns || one.fate == Fate::Told && is_ignored;
            let is_statement = match &one.act {
                Act::Run { .. } => true,
                Act::Lent(lent) => self.fails(lent, depth),
                Act::Opaque => false,
            };
            if is_dropped && is_statement && !ends(&one.failed.unless) {
                add(Inner {
                    place: one.place.clone(),
                    lost: own(),
                });
            }
            let Act::Lent(next) = &one.act else { continue };
            if one.worked.returns && !ends(&one.worked.unless) {
                let own = own();
                for inner in self.dropped_in(next, one.ignored, depth - 1).iter() {
                    add(Inner {
                        place: inner.place.clone(),
                        lost: inner.lost.clone().or_else(|| own.clone()),
                    });
                }
            }
        }
        found
    }

    pub fn lent_a_transaction(&self, transactions: &[&Transaction]) -> HashSet<(Place, usize)> {
        let lent = |statements: &'a [Statement]| {
            statements.iter().filter_map(|one| match &one.act {
                Act::Lent(lent) => Some(lent),
                _ => None,
            })
        };
        let mut found = HashSet::new();
        let mut waiting: Vec<&Lent> = Vec::new();
        for one in transactions.iter().flat_map(|transaction| &transaction.statements) {
            if let Act::Lent(lent) = &one.act {
                waiting.push(lent);
            }
        }
        while let Some(next) = waiting.pop() {
            let Some(helper) = self.get(next) else { continue };
            if found.insert((helper.place.clone(), helper.position)) {
                waiting.extend(lent(&helper.statements));
            }
        }
        found
    }
}
