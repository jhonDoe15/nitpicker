use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::eval::{Focus, Machine};
use crate::java::pmd::xpath::parse::{Axis, Test};
use crate::java::pmd::xpath::quick::predicates::Predicates;
use crate::java::pmd::xpath::value::{Env, Item};
use std::ops::ControlFlow;

type Visit = ControlFlow<()>;

impl<'a, 't> Machine<'a, 't> {
    fn passes(&self, id: u32, test: &Test) -> bool {
        match test {
            Test::Any | Test::Wild => true,
            Test::Named(name) => self.tree.numbers[id as usize] == name.number,
            Test::Nothing => false,
        }
    }

    pub fn visit(&self, from: &Item, axis: Axis, test: &Test, mut visit: impl FnMut(u32) -> Visit) -> Option<Visit> {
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
        let node = &tree.nodes[id as usize];
        let mut ask = |id: u32| {
            if self.passes(id, test) {
                visit(id)
            } else {
                Visit::Continue(())
            }
        };
        Some(match axis {
            Axis::Own => ask(id),
            Axis::Child => node.children.iter().try_for_each(|kid| ask(*kid)),
            Axis::Descendant | Axis::DescendantOrSelf => {
                if axis == Axis::DescendantOrSelf && ask(id).is_break() {
                    return Some(Visit::Break(()));
                }
                let last = tree.last[id as usize];
                let Test::Named(name) = test else {
                    return Some((id + 1..=last).try_for_each(ask));
                };
                let ids = tree.named.numbered(name.number);
                let begin = ids.partition_point(|known| *known <= id);
                ids[begin..]
                    .iter()
                    .take_while(|known| **known <= last)
                    .try_for_each(|found| visit(*found))
            }
            Axis::Parent if node.parent != ROOT => ask(node.parent),
            Axis::Ancestor | Axis::AncestorOrSelf if matches!(test, Test::Named(_) | Test::Wild) => {
                let mut current = if axis == Axis::Ancestor { node.parent } else { id };
                while current != ROOT {
                    if ask(current).is_break() {
                        return Some(Visit::Break(()));
                    }
                    current = tree.nodes[current as usize].parent;
                }
                Visit::Continue(())
            }
            Axis::FollowingSibling | Axis::PrecedingSibling if node.parent != ROOT => {
                let siblings = &tree.nodes[node.parent as usize].children;
                let own = siblings.iter().position(|sibling| *sibling == id).unwrap_or(0);
                if axis == Axis::FollowingSibling {
                    siblings[own + 1..].iter().try_for_each(|sibling| ask(*sibling))
                } else {
                    siblings[..own].iter().rev().try_for_each(|sibling| ask(*sibling))
                }
            }
            _ => return None,
        })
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

    pub fn reach_in_turn(
        &self,
        from: &Item,
        axis: Axis,
        test: &Test,
        predicates: &Predicates,
        env: &mut Env,
        out: &mut Vec<Item>,
    ) -> bool {
        !predicates.is_empty()
            && self.in_turn(predicates)
            && self
                .visit(from, axis, test, |id| {
                    if self.kept(id, predicates, env) {
                        out.push(Item::Node(id));
                    }
                    Visit::Continue(())
                })
                .is_some()
    }

    pub fn any_in_turn(
        &self,
        from: &Item,
        axis: Axis,
        test: &Test,
        predicates: &Predicates,
        env: &mut Env,
    ) -> Option<bool> {
        if !self.in_turn(predicates) {
            return None;
        }
        self.visit(from, axis, test, |id| {
            if self.kept(id, predicates, env) {
                Visit::Break(())
            } else {
                Visit::Continue(())
            }
        })
        .map(|visit| visit.is_break())
    }
}
