//! The children of a node by the value of one attribute, for steps like `MethodDeclaration[@Name = $name]`: a rule
//! that asks this for every call of a class would otherwise go through all its methods each time.
use super::super::parse::{Axis, Cmp, Expr, Test, unfocused};
use super::super::quick::names::Name;
use super::super::quick::predicates::Predicates;
use super::super::value::{Env, Item};
use super::{Machine, NOWHERE};
use crate::java::pmd::tree::{PmdTree, Value};
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// Fewer children are gone through one by one.
const MANY: usize = 16;

/// The children that have the attribute, by its text.
type ByText = FxHashMap<Arc<str>, Rc<[u32]>>;

/// By the parent and the numbers of the children's name and the attribute's name. `None` where a value is no text.
#[derive(Default)]
pub struct Kept(RefCell<FxHashMap<(u32, u32, u32), Option<Rc<ByText>>>>);

/// The attribute a predicate wants equal to a value that is the same for every node, and that value.
fn wanted(predicate: &Expr) -> Option<(&Name, &Expr)> {
    match predicate {
        Expr::And(first, _) => wanted(first),
        Expr::General(Cmp::Eq, left, value) => match left.as_ref() {
            Expr::Step(Axis::Attribute, Test::Named(name), predicates)
                if predicates.is_empty() && !PmdTree::works_out(name) && unfocused(value) =>
            {
                Some((name, value))
            }
            _ => None,
        },
        _ => None,
    }
}

impl Machine<'_, '_> {
    /// Some of the children, in document order, with every one among them that a step keeps: each predicate still has to
    /// be asked of them. `None` when the step has to go through all children, or may as well because most have the value.
    pub fn likely(
        &self,
        from: &Item,
        (axis, test): (Axis, &Test),
        predicates: &Predicates,
        env: &mut Env,
    ) -> Option<Rc<[u32]>> {
        let (Item::Node(parent), Axis::Child, Test::Named(kind)) = (from, axis, test) else {
            return None;
        };
        let children = self.tree.nodes[*parent as usize].children.len();
        if children < MANY {
            return None;
        }
        let (name, value) = wanted(predicates.first()?)?;
        let known = self.children_by(*parent, kind, name)?;
        if known.is_empty() {
            return Some(Rc::default());
        }
        let value = self.eval(value, &NOWHERE, env);
        let atoms = self.atomic(&value);
        let texts = atoms.iter().map(|atom| match atom {
            Item::Text(text) => Some(text.as_ref()),
            _ => None,
        });
        let mut texts = texts.collect::<Option<Vec<&str>>>()?;
        texts.sort_unstable();
        texts.dedup();
        let lists: Vec<&Rc<[u32]>> = texts.into_iter().filter_map(|text| known.get(text)).collect();
        if lists.iter().map(|list| list.len()).sum::<usize>() * 2 > children {
            return None;
        }
        if let [only] = lists.as_slice() {
            return Some(Rc::clone(only));
        }
        let mut found: Vec<u32> = lists.into_iter().flat_map(|list| list.iter().copied()).collect();
        found.sort_unstable();
        Some(found.into())
    }

    fn children_by(&self, parent: u32, kind: &Name, name: &Name) -> Option<Rc<ByText>> {
        let key = (parent, kind.number, name.number);
        if let Some(known) = self.children_by_attribute.0.borrow().get(&key) {
            return known.clone();
        }
        let sorted = self.sorted_children(parent, kind, name).map(Rc::new);
        self.children_by_attribute.0.borrow_mut().insert(key, sorted.clone());
        sorted
    }

    fn sorted_children(&self, parent: u32, kind: &Name, name: &Name) -> Option<ByText> {
        let tree = self.tree;
        let mut sorted: FxHashMap<Arc<str>, Vec<u32>> = FxHashMap::default();
        let children = tree.nodes[parent as usize].children.iter();
        for child in children.filter(|child| tree.numbers[**child as usize] == kind.number) {
            let attributes = &tree.nodes[*child as usize].attributes;
            match attributes.iter().find(|(key, _)| *key == name.as_ref()) {
                Some((_, Value::Text(text))) => sorted.entry(text.clone()).or_default().push(*child),
                Some(_) => return None,
                None => {}
            }
        }
        Some(sorted.into_iter().map(|(text, ids)| (text, ids.into())).collect())
    }
}
