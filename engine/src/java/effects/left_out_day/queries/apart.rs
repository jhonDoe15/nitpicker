use super::super::exprs::Id;
use super::built::{DSL, WRAPPERS};
use super::{Limit, Queries};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

const LONGEST_CHAIN: usize = 60;

pub struct Built {
    pub limit: Limit,
    pub of: usize,
}

impl Queries<'_> {
    pub fn wrapper_of(&self, flow: &MethodFlow, call: usize) -> usize {
        let mut at = call;
        for _ in 0..LONGEST_CHAIN {
            let from = Origins::new(flow).identity(flow.receiver(at)).terminals;
            let [only] = from.items() else { return at };
            at = *only as usize;
            if !flow.call(at).is_some_and(|member| member.owner.ends_with("Wrapper")) {
                return at;
            }
        }
        at
    }

    fn splits(&self, flow: &Rc<MethodFlow>, by: usize, first: usize, second: usize) -> bool {
        let Some(member) = flow.call(by) else { return false };
        let between = first.min(second) < by && by < first.max(second);
        if member.owner.starts_with(WRAPPERS) {
            return between && &*member.name == "or";
        }
        if between && member.owner.starts_with("com/querydsl/") && member.name.starts_with("fetch") {
            return true;
        }
        if &*member.name != "or" || !member.owner.ends_with("CriteriaBuilder") && !member.owner.starts_with(DSL) {
            return false;
        }
        let of = self.eval.operands(flow, by);
        let side = |call: usize| -> Option<usize> {
            let made: Id = self.eval.node(flow, call);
            of.iter().position(|operand| self.eval.exprs.holds(*operand, made))
        };
        matches!((side(first), side(second)), (Some(one), Some(other)) if one != other)
    }

    pub fn grouped(&self, flow: &Rc<MethodFlow>, found: Vec<Built>) -> Vec<Limit> {
        let may = |by: &usize| flow.call(*by).is_some_and(|one| &*one.name == "or" || one.name.starts_with("fetch"));
        let splitters: Vec<usize> = (0..flow.len()).filter(may).collect();
        let mut known: Vec<Built> = Vec::new();
        for mut one in found {
            let joins = |other: &Built| {
                let (first, second) = (other.limit.index, one.limit.index);
                other.of == one.of && !splitters.iter().any(|by| self.splits(flow, *by, first, second))
            };
            let groups = known.iter().map(|one| one.limit.group + 1).max().unwrap_or(0);
            let fits = |group: &usize| known.iter().filter(|one| one.limit.group == *group).all(joins);
            one.limit.group = (0..groups).find(fits).unwrap_or(groups);
            known.push(one);
        }
        known.into_iter().map(|one| one.limit).collect()
    }
}
