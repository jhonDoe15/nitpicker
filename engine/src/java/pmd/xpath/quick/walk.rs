use crate::java::pmd::tree::{PmdTree, ROOT};
use crate::java::pmd::xpath::eval::{Focus, Machine};
use crate::java::pmd::xpath::parse::{Axis, Test};
use crate::java::pmd::xpath::quick::predicates::Predicates;
use crate::java::pmd::xpath::value::{Env, Item};
use std::ops::ControlFlow;
use std::rc::Rc;

type Visit = ControlFlow<()>;

impl Machine<'_, '_> {
    fn passes(&self, id: u32, test: &Test) -> bool {
        match test {
            Test::Any | Test::Wild => true,
            Test::Named(name) => self.tree.numbers[id as usize] == name.number,
            Test::Nothing => false,
        }
    }

    /// Visits the nodes an axis reaches from one item, until a visit breaks off. `None` when the step needs the full
    /// walk.
    pub fn visit(
        &self,
        from: &Item,
        (axis, test): (Axis, &Test),
        mut visit: impl FnMut(u32) -> Visit,
    ) -> Option<Visit> {
        let tree = self.tree;
        let id = match (from, axis) {
            (Item::Doc, Axis::Descendant) => {
                let Test::Named(name) = test else { return None };
                return Some(
                    tree.named
                        .numbered(name.number)
                        .iter()
                        .try_for_each(|found| visit(*found)),
                );
            }
            (Item::Node(id), _) => *id,
            _ => return None,
        };
        let mut ask = |id: u32| {
            if self.passes(id, test) {
                visit(id)
            } else {
                Visit::Continue(())
            }
        };
        let parent = tree.nodes[id as usize].parent;
        Some(match axis {
            Axis::Own => ask(id),
            Axis::Child => tree.nodes[id as usize].children.iter().try_for_each(|kid| ask(*kid)),
            Axis::Descendant => self.visit_below(id, test, visit),
            Axis::DescendantOrSelf if ask(id).is_break() => Visit::Break(()),
            Axis::DescendantOrSelf => self.visit_below(id, test, visit),
            Axis::Parent if parent != ROOT => ask(parent),
            Axis::Ancestor if matches!(test, Test::Named(_) | Test::Wild) => ancestors(tree, parent).try_for_each(ask),
            Axis::AncestorOrSelf if matches!(test, Test::Named(_) | Test::Wild) => {
                ancestors(tree, id).try_for_each(ask)
            }
            Axis::FollowingSibling if parent != ROOT => {
                let (_, after) = siblings(tree, id);
                after.iter().try_for_each(|sibling| ask(*sibling))
            }
            Axis::PrecedingSibling if parent != ROOT => {
                let (before, _) = siblings(tree, id);
                before.iter().rev().try_for_each(|sibling| ask(*sibling))
            }
            _ => return None,
        })
    }

    fn visit_below(&self, id: u32, test: &Test, mut visit: impl FnMut(u32) -> Visit) -> Visit {
        let last = self.tree.last[id as usize];
        match test {
            Test::Nothing => Visit::Continue(()),
            Test::Any | Test::Wild => (id + 1..=last).try_for_each(visit),
            Test::Named(name) => {
                let ids = self.tree.named.numbered(name.number);
                let begin = ids.partition_point(|known| *known <= id);
                let mut below = ids[begin..].iter().take_while(|known| **known <= last);
                below.try_for_each(|found| visit(*found))
            }
        }
    }

    /// Visits the nodes of `likely`, else those the step reaches.
    fn visit_among(
        &self,
        likely: Option<Rc<[u32]>>,
        from: &Item,
        step: (Axis, &Test),
        visit: impl FnMut(u32) -> Visit,
    ) -> Option<Visit> {
        match likely {
            Some(ids) => Some(ids.iter().copied().try_for_each(visit)),
            None => self.visit(from, step, visit),
        }
    }

    fn kept(&self, id: u32, predicates: &Predicates, env: &mut Env) -> bool {
        let item = Item::Node(id);
        let focus = Focus {
            item: Some(&item),
            position: 1,
            size: 1,
        };
        predicates.iter().all(|predicate| self.test(predicate, &focus, env))
    }

    fn in_turn(&self, predicates: &Predicates) -> bool {
        predicates.one_by_one && self.seen.borrow().is_none()
    }

    /// Adds the nodes a step reaches and keeps, when each predicate can be asked of one node at a time.
    pub fn reach_in_turn(
        &self,
        from: &Item,
        (axis, test, predicates): (Axis, &Test, &Predicates),
        env: &mut Env,
        out: &mut Vec<Item>,
    ) -> bool {
        if predicates.is_empty() || !self.in_turn(predicates) {
            return false;
        }
        let likely = self.likely(from, (axis, test), predicates, env);
        let visited = self.visit_among(likely, from, (axis, test), |id| {
            if self.kept(id, predicates, env) {
                out.push(Item::Node(id));
            }
            Visit::Continue(())
        });
        visited.is_some()
    }

    pub fn any_in_turn(
        &self,
        from: &Item,
        step: (Axis, &Test),
        predicates: &Predicates,
        env: &mut Env,
    ) -> Option<bool> {
        if !self.in_turn(predicates) {
            return None;
        }
        let likely = self.likely(from, step, predicates, env);
        let visited = self.visit_among(likely, from, step, |id| {
            if self.kept(id, predicates, env) {
                Visit::Break(())
            } else {
                Visit::Continue(())
            }
        })?;
        Some(visited.is_break())
    }
}

fn ancestors<'t>(tree: &'t PmdTree<'_>, first: u32) -> impl Iterator<Item = u32> + 't {
    let node = |id: u32| Some(id).filter(|id| *id != ROOT);
    std::iter::successors(node(first), move |id| node(tree.nodes[*id as usize].parent))
}

/// The nodes beside a node, before and after it.
fn siblings<'t>(tree: &'t PmdTree<'_>, id: u32) -> (&'t [u32], &'t [u32]) {
    let all = &tree.nodes[tree.nodes[id as usize].parent as usize].children;
    let own = all.iter().position(|sibling| *sibling == id).unwrap_or(0);
    (&all[..own], &all[own + 1..])
}
