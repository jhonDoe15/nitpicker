//! Loops: what a loop stores holds, at its head, a value met from each pass.
use super::calls::known::{Known, open};
use super::kinds::Kind;
use super::values::{STRING, Walk};
use crate::engine::source::named_children;
use crate::java::types::model::Type;
use std::collections::HashSet;
use std::rc::Rc;
use tree_sitter::Node;

/// Names of the locals and fields a loop stores to, and whether it enters a monitor.
fn stored(context: &super::super::Context, node: Node, names: &mut HashSet<String>, monitor: &mut bool) {
    match node.kind() {
        "lambda_expression" | "class_body" => return,
        "synchronized_statement" => *monitor = true,
        "assignment_expression" => {
            let target = node.child_by_field_name("left");
            let named = target.and_then(|target| {
                if target.kind() == "field_access" {
                    target.child_by_field_name("field")
                } else {
                    Some(target)
                }
            });
            names.extend(
                named
                    .filter(|named| named.kind() == "identifier")
                    .map(|named| context.text(named).to_string()),
            );
        }
        "update_expression" => {
            names.extend(
                named_children(node)
                    .into_iter()
                    .filter(|part| part.kind() == "identifier")
                    .map(|part| context.text(part).to_string()),
            );
        }
        _ => {}
    }
    for part in named_children(node) {
        stored(context, part, names, monitor);
    }
}

/// How many loops deep a pass is walked ahead: each more doubles the walks of the code inside.
const SETTLED: usize = 2;

/// A local that is stored in a loop, where what is known of its value depends on each pass.
pub struct Head {
    pub name: Rc<str>,
    /// Its value before the loop and at the head.
    entry: u32,
    fresh: u32,
    /// What was known of the type arguments of its value before the loop.
    pub known: Known,
}

impl Walk<'_, '_> {
    /// At the head of a loop everything the loop stores holds a value merged from each pass. Returns the locals
    /// that came in with a string kind or with type arguments their type does not name.
    pub fn loop_head(&mut self, node: Node) -> Vec<Head> {
        let (mut names, mut monitor) = (HashSet::new(), false);
        stored(self.context, node, &mut names, &mut monitor);
        let mut locals = std::mem::take(&mut self.env.locals);
        let mut heads = Vec::new();
        for local in locals.iter_mut().filter(|local| names.contains(&*local.name)) {
            let entry = local.value;
            local.value = self.fresh(super::values::Origin::Plain);
            local.kind = local.declared.clone().or(local.kind.take());
            let text = |kind: &Option<Rc<Type>>| kind.as_ref().is_some_and(|kind| kind.name() == STRING);
            if self.mixed.contains(&entry) || !text(&local.kind) && self.kinds.contains_key(&entry) {
                self.mixed.insert(local.value);
            }
            let kind = self.kinds.get(&entry).copied();
            if let Some(kind) = kind {
                self.kinds.insert(local.value, kind);
            }
            if !open(self.context, local.declared.as_deref()) {
                local.known = Known::Nothing;
            }
            if kind.is_some() || local.known != Known::Nothing {
                heads.push(Head {
                    name: local.name.clone(),
                    entry,
                    fresh: local.value,
                    known: local.known.clone(),
                });
            }
        }
        self.env.locals = locals;
        if monitor {
            self.env.loads.clear();
        }
        self.env.loads.retain(|load| !names.contains(&load.2));
        heads
    }

    /// The kinds at a loop's head: what came in met with what one pass leaves, except that a literal, static or
    /// dynamic string that came in stays one unless a parameter meets it. The pass is walked once without reporting.
    pub fn settle(&mut self, heads: &[Head], pass: impl FnOnce(&mut Self)) {
        if heads.is_empty() {
            return;
        }
        if self.settling == SETTLED {
            for head in heads {
                self.holds(&head.name, Known::Nothing);
            }
            return;
        }
        self.settling += 1;
        let (head, mark, frame) = (self.env.clone(), self.found.len(), self.frame);
        let (equals, calls) = (self.equals.len(), self.calls.len());
        pass(self);
        self.settling -= 1;
        let end = std::mem::replace(&mut self.env, head);
        self.found.truncate(mark);
        self.equals.truncate(equals);
        self.calls.truncate(calls);
        self.frame = frame;
        for Head {
            name,
            entry,
            fresh,
            known,
        } in heads
        {
            let left = end.locals.iter().rev().find(|local| local.name == *name);
            if let (Some(left), Some(local)) =
                (left, self.env.locals.iter_mut().rev().find(|local| local.name == *name))
            {
                local.known = known.clone().met(left.known.clone());
            }
            if left.is_some_and(|left| left.kind.as_ref().is_some_and(|kind| kind.name() == STRING))
                && left.is_some_and(|left| !self.mixed.contains(&left.value))
                && !self.mixed.contains(entry)
            {
                self.mixed.remove(fresh);
            }
            let left = left.map_or(*fresh, |local| local.value);
            let came = self.kinds.get(entry).copied();
            if came.is_none() {
                continue;
            }
            let kept = matches!(came, Some(Kind::Literal | Kind::Dynamic | Kind::Static))
                && !matches!(self.kinds.get(&left), Some(Kind::Parameter | Kind::Blocked));
            let kind = if left == *fresh || kept {
                came
            } else {
                self.met(*entry, left)
            };
            match kind {
                Some(kind) => self.kinds.insert(*fresh, kind),
                None => self.kinds.remove(fresh),
            };
        }
    }
}
