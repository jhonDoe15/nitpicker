mod apart;
mod built;
pub mod compared;
mod parameters;
mod statements;
mod text;

use super::columns::Column;
use super::columns::tables::Names;
use super::eval::Eval;
use super::exprs::Id;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::races::repositories::Repositories;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    First,
    Last { included: bool },
}

#[derive(Debug, Clone)]
pub struct Limit {
    pub column: Column,
    pub bound: Bound,
    pub value: Id,
    pub index: usize,
    pub group: usize,
}

pub struct Range {
    pub flow: Rc<MethodFlow>,
    pub index: usize,
    pub column: Column,
    pub start: Id,
    pub end: Id,
    pub included: bool,
}

pub struct Queries<'a> {
    pub eval: &'a Eval<'a>,
    pub names: Names<'a>,
    pub repositories: Repositories<'a>,
}

impl<'a> Queries<'a> {
    pub fn new(eval: &'a Eval<'a>) -> Queries<'a> {
        Queries {
            eval,
            names: Names::new(eval),
            repositories: Repositories::new(eval.program),
        }
    }

    pub fn ranges(&self, flow: &Rc<MethodFlow>) -> Vec<Range> {
        let mut found = Vec::new();
        for index in (0..flow.len()).filter(|index| flow.reached(*index)) {
            let Some(member) = flow.call(index) else { continue };
            let limits = self.of_a_call(flow, index, member);
            found.extend(self.pairs(flow, limits));
        }
        found.extend(self.pairs(flow, self.set_one_by_one(flow)));
        found.extend(self.pairs(flow, self.built(flow)));
        found.extend(self.pairs(flow, self.compared(flow)));
        found
    }

    fn pairs(&self, flow: &Rc<MethodFlow>, limits: Vec<Limit>) -> Vec<Range> {
        let mut found = Vec::new();
        for last in &limits {
            let Bound::Last { included } = last.bound else { continue };
            let of_the_last = |one: &&Limit| one.group == last.group && one.column.same(&last.column);
            let starts = limits
                .iter()
                .filter(|one| one.bound == Bound::First)
                .filter(of_the_last);
            let Some(first) = starts.min_by_key(|one| one.index.abs_diff(last.index)) else {
                continue;
            };
            let goes_on = |one: &Limit| one.bound == Bound::First && one.group != last.group && one.value == last.value;
            if limits.iter().any(|one| goes_on(one) && one.column.same(&last.column)) {
                continue;
            }
            let (index, column) = (last.index, last.column.clone());
            found.push(Range {
                flow: flow.clone(),
                index,
                column,
                start: first.value,
                end: last.value,
                included,
            });
        }
        found
    }
}
