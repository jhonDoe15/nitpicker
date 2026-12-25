mod held;
mod turned;

use super::built::WRAPPERS;
use super::{Bound, Limit, Queries};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use held::{Held, Side};
use std::rc::Rc;

const LONGEST_CHAIN: usize = 60;
const MOST_SPLITS: usize = 60;
const EITHER: &[&str] = &["or", "orNot", "orAllOf", "anyOf", "andAnyOf"];

pub struct Built {
    pub limit: Limit,
    pub of: usize,
}

enum Split {
    Between(usize),
    Sides(Vec<Side>),
}

impl Split {
    fn parts(&self, first: usize, second: usize) -> bool {
        let sides = match self {
            Split::Between(by) => return first.min(second) < *by && *by < first.max(second),
            Split::Sides(sides) => sides,
        };
        let side = |call: usize| sides.iter().position(|side| side.calls.contains(&call));
        match (side(first), side(second)) {
            (Some(one), Some(other)) => one != other || sides[one].mixed && first != second,
            _ => false,
        }
    }
}

fn split(flow: &MethodFlow, held: &Held, by: usize) -> Option<Split> {
    let member = flow.call(by)?;
    let query_dsl = member.owner.starts_with("com/querydsl/");
    if query_dsl && member.name.starts_with("fetch") || member.owner.starts_with(WRAPPERS) && &*member.name == "or" {
        return Some(Split::Between(by));
    }
    let criteria = member.owner.ends_with("CriteriaBuilder");
    if !EITHER.contains(&&*member.name) || !criteria && !query_dsl {
        return None;
    }
    let mut sides = match &*member.name {
        "orAllOf" => held.arguments(by).into_iter().map(|value| held.whole(value)).collect(),
        _ => held.alternatives(by),
    };
    let before = flow.receiver(by).filter(|_| !criteria && &*member.name != "andAnyOf");
    sides.extend(before.map(|value| held.whole(value)));
    Some(Split::Sides(sides))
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

    pub fn grouped(&self, flow: &Rc<MethodFlow>, mut found: Vec<Built>) -> Vec<Limit> {
        let has = |first: bool| found.iter().any(|one| (one.limit.bound == Bound::First) == first);
        if !has(true) || !has(false) {
            return Vec::new();
        }
        found.retain(|one| !self.is_turned_round(flow, one.limit.index));
        let held = Held::new(flow);
        let splits: Vec<Split> = (0..flow.len())
            .filter_map(|by| split(flow, &held, by))
            .take(MOST_SPLITS + 1)
            .collect();
        if splits.len() > MOST_SPLITS {
            return Vec::new();
        }
        let mut known: Vec<Built> = Vec::new();
        for mut one in found {
            let joins = |other: &Built| {
                let (first, second) = (other.limit.index, one.limit.index);
                other.of == one.of && !splits.iter().any(|split| split.parts(first, second))
            };
            let groups = known.iter().map(|one| one.limit.group + 1).max().unwrap_or(0);
            let fits = |group: &usize| known.iter().filter(|one| one.limit.group == *group).all(joins);
            one.limit.group = (0..groups).find(fits).unwrap_or(groups);
            known.push(one);
        }
        known.into_iter().map(|one| one.limit).collect()
    }
}
