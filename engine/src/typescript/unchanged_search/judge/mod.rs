//! Which searches a loop repeats without need.
mod answer;
mod exits;
mod gates;
mod loops;
mod steady;

use super::code::{Id, Kind, Module};
use super::flow::Flow;
use super::search::{Search, Searches, Target};
use super::world::World;
use loops::Turn;
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Repeated {
    pub call: Id,
    pub callee: Id,
    /// What the loop goes through, when it is a list.
    pub list: Option<Id>,
    /// The function that searches, when it is not the one that is called.
    pub inner: Option<String>,
}

pub struct Judge<'f> {
    flow: &'f Flow,
    code: Arc<Module>,
}

/// The function that does the search, named by the outermost one that the called function is not a part of.
fn inner_name(world: &World, called: Target, search: &Search) -> Option<String> {
    let (module, function) = search.by;
    let code = world.module(module);
    let node = code.function(function).node;
    let around = |id: Id| code.above(id).filter(|above| matches!(code.kind(*above), Kind::Function(_)));
    let same = module == called.0;
    let calling = same.then(|| code.function(called.1).node);
    if (module, function) == called || calling.is_some_and(|calling| around(node).any(|above| above == calling)) {
        return None;
    }
    let mine = |above: &Id| calling.is_none_or(|calling| !around(calling).any(|other| other == *above));
    let outer = around(node).filter(mine).last().unwrap_or(node);
    let Kind::Function(outer) = code.kind(outer) else { return None };
    code.function(*outer).name.clone().or_else(|| code.function(function).name.clone())
}

impl Judge<'_> {
    fn world(&self) -> &World {
        &self.flow.world
    }

    fn repeats(&self, call: Id, turn: &Turn, effects: &super::flow::effects::Effects) -> bool {
        self.has_many_turns(turn)
            && self.runs_often(call, turn)
            && self.finds_the_same(call, turn, effects)
            && self.can_share(call, turn)
    }
}

pub fn repeated(flow: &Flow) -> Vec<Repeated> {
    let judge = Judge { flow, code: flow.world.module(0) };
    let searches = Searches::new(flow);
    let mut found = BTreeMap::new();
    for id in 0..judge.code.nodes.len() {
        let Kind::Call { callee, makes: false, .. } = judge.code.kind(id) else { continue };
        if matches!(judge.code.kind(*callee), Kind::Global(_)) {
            continue;
        }
        let turns: Vec<Turn> = judge.turns_around(id);
        if !turns.iter().any(|turn| judge.may_be_same(id, turn)) {
            continue;
        }
        let Some((called, search)) = searches.at(0, id) else { continue };
        let effects = flow.effects(0, id);
        let outermost = turns.iter().rev().find(|turn| judge.repeats(id, turn, &effects));
        if let Some(turn) = outermost.filter(|_| !flow.world.is_spent()) {
            let inner = inner_name(&flow.world, called, &search);
            found.insert(id, Repeated { call: id, callee: *callee, list: turn.named, inner });
        }
    }
    found.into_values().collect()
}
