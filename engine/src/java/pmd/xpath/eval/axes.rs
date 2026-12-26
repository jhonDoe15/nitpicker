//! Steps along the axes of the tree.
use super::super::parse::{Axis, Test};
use super::super::quick::predicates::Predicates;
use super::super::value::{Env, Item, Seq, Xml};
use super::{Machine, in_order};
use crate::java::pmd::tree::ROOT;
use std::ops::ControlFlow;
use std::sync::Arc;

impl Machine<'_, '_> {
    pub fn step(&self, from: &[Item], axis: Axis, test: &Test, predicates: &Predicates, env: &mut Env) -> Seq {
        let mut all = Vec::new();
        let backwards = matches!(
            axis,
            Axis::Ancestor | Axis::AncestorOrSelf | Axis::PrecedingSibling | Axis::Preceding
        );
        for item in from {
            if let Some(mut kept) = self.reach_in_turn(item, (axis, test), predicates, env) {
                all.append(&mut kept);
                continue;
            }
            if predicates.is_empty() {
                self.reach(item, (axis, test), &mut all);
                continue;
            }
            let mut reached = Vec::new();
            self.reach(item, (axis, test), &mut reached);
            for predicate in predicates.iter() {
                reached = self.filter(reached, predicate, env);
            }
            all.append(&mut reached);
        }
        if backwards && from.len() == 1 {
            all.reverse();
        }
        Seq::from(in_order(all))
    }

    fn matches(&self, item: &Item, test: &Test, attribute: bool) -> bool {
        match (test, item) {
            (Test::Any, _) => true,
            (Test::Nothing, _) => false,
            (Test::Wild, Item::Attr(..)) => attribute,
            (Test::Wild, Item::Node(_) | Item::Xml(_)) => !attribute,
            (Test::Wild, _) => false,
            (Test::Named(name), Item::Node(id)) => !attribute && self.tree.numbers[*id as usize] == name.number,
            (Test::Named(name), Item::Attr(_, key)) => attribute && *key == name.as_ref(),
            (Test::Named(name), Item::Xml(xml)) => name.rsplit(':').next() == Some(xml.name),
            (Test::Named(_), _) => false,
        }
    }

    /// The nodes an axis reaches from one item, nearest first on the axes that look backwards.
    pub fn reach(&self, from: &Item, (axis, test): (Axis, &Test), out: &mut Vec<Item>) {
        let is_attribute = axis == Axis::Attribute;
        if is_attribute && let Item::Node(id) = from {
            self.note_attribute(*id, test);
        }
        if let (Item::Node(id), Axis::Descendant | Axis::DescendantOrSelf, Test::Any | Test::Wild) = (from, axis, test)
        {
            let first = if axis == Axis::Descendant { *id + 1 } else { *id };
            out.extend((first..=self.tree.last[*id as usize]).map(Item::Node));
            return;
        }
        let direct = self.visit(from, (axis, test), |id| {
            out.push(Item::Node(id));
            ControlFlow::Continue(())
        });
        if direct.is_some() {
            return;
        }
        let start = out.len();
        match (from, axis) {
            (_, Axis::Own) | (Item::Attr(..), Axis::DescendantOrSelf) => out.push(from.clone()),
            (Item::Node(id), _) => self.reach_from_node(*id, axis, test, out),
            (Item::Doc, _) => self.reach_from_document(axis, test, out),
            (Item::Attr(id, _), Axis::Parent) => out.push(Item::Node(*id)),
            (Item::Attr(id, _), Axis::Ancestor | Axis::AncestorOrSelf) => {
                if axis == Axis::AncestorOrSelf {
                    out.push(from.clone());
                }
                self.reach_from_node(*id, Axis::AncestorOrSelf, &Test::Any, out);
            }
            (Item::Xml(xml), Axis::Attribute) => {
                if matches!(test, Test::Named(name) if name.as_ref() == "nr") {
                    out.extend(xml.number.map(Item::Whole));
                }
                return;
            }
            (Item::Xml(xml), _) => reach_in_xml(xml, axis, out),
            _ => {}
        }
        if matches!(test, Test::Any) {
            return;
        }
        let mut kept = start;
        for at in start..out.len() {
            if self.matches(&out[at], test, is_attribute) {
                out.swap(kept, at);
                kept += 1;
            }
        }
        out.truncate(kept);
    }

    /// Notes on a watched rule which attribute it asks for.
    fn note_attribute(&self, id: u32, test: &Test) {
        if let Some(seen) = self.seen.borrow_mut().as_mut() {
            if let Test::Named(name) = test {
                seen.pairs
                    .insert((self.tree.nodes[id as usize].name, name.text.0.clone()));
            } else {
                seen.wild = true;
            }
        }
    }

    fn reach_from_node(&self, id: u32, axis: Axis, test: &Test, out: &mut Vec<Item>) {
        let tree = self.tree;
        let parent = |id: u32| tree.nodes[id as usize].parent;
        match axis {
            Axis::Parent => out.push(if parent(id) == ROOT {
                Item::Doc
            } else {
                Item::Node(parent(id))
            }),
            Axis::Ancestor | Axis::AncestorOrSelf => {
                let mut current = if axis == Axis::Ancestor { parent(id) } else { id };
                while current != ROOT {
                    out.push(Item::Node(current));
                    current = parent(current);
                }
                out.push(Item::Doc);
            }
            Axis::Following => {
                out.extend((tree.last[id as usize] + 1..tree.nodes.len() as u32).map(Item::Node));
            }
            Axis::Preceding => {
                let before = (0..id).rev().filter(|before| tree.last[*before as usize] < id);
                out.extend(before.map(Item::Node));
            }
            Axis::Attribute => match test {
                Test::Named(name) => out.extend(tree.attribute_key(id, name).map(|key| Item::Attr(id, key))),
                _ => out.extend(tree.attribute_names(id).into_iter().map(|key| Item::Attr(id, key))),
            },
            _ => {}
        }
    }

    fn reach_from_document(&self, axis: Axis, test: &Test, out: &mut Vec<Item>) {
        let tree = self.tree;
        match axis {
            Axis::Child if !tree.nodes.is_empty() => out.push(Item::Node(0)),
            Axis::Descendant | Axis::DescendantOrSelf => {
                if let Test::Named(name) = test {
                    let named = tree.named.numbered(name.number);
                    out.extend(named.iter().map(|found| Item::Node(*found)));
                    return;
                }
                if axis == Axis::DescendantOrSelf {
                    out.push(Item::Doc);
                }
                out.extend((0..tree.nodes.len() as u32).map(Item::Node));
            }
            _ => {}
        }
    }
}

/// The elements of made XML, as `analyze-string` gives it, along an axis.
fn reach_in_xml(xml: &Arc<Xml>, axis: Axis, out: &mut Vec<Item>) {
    if axis == Axis::DescendantOrSelf {
        out.push(Item::Xml(xml.clone()));
    }
    match axis {
        Axis::Child => out.extend(xml.children.iter().cloned().map(Item::Xml)),
        Axis::Descendant | Axis::DescendantOrSelf => {
            for kid in &xml.children {
                reach_in_xml(kid, Axis::DescendantOrSelf, out);
            }
        }
        _ => {}
    }
}
