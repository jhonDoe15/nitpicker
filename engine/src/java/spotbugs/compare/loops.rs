//! Loops: what a loop stores holds, at its head, a value met from each pass.
use super::kinds::Kind;
use super::values::Walk;
use crate::engine::source::named_children;
use std::collections::HashSet;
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

impl Walk<'_, '_> {
    /// At the head of a loop everything the loop stores holds a value merged from each pass. Returns the locals
    /// that came in with a string kind: their name, value before the loop and value at the head.
    pub fn loop_head(&mut self, node: Node) -> Vec<(std::rc::Rc<str>, u32, u32)> {
        let (mut names, mut monitor) = (HashSet::new(), false);
        stored(self.context, node, &mut names, &mut monitor);
        let mut locals = std::mem::take(&mut self.env.locals);
        let mut kinded = Vec::new();
        for local in locals.iter_mut().filter(|local| names.contains(&*local.name)) {
            let entry = local.value;
            local.value = self.fresh(super::values::Origin::Plain);
            local.kind = local.declared.clone().or(local.kind.take());
            if let Some(kind) = self.kinds.get(&entry).copied() {
                self.kinds.insert(local.value, kind);
                kinded.push((local.name.clone(), entry, local.value));
            }
        }
        self.env.locals = locals;
        if monitor {
            self.env.loads.clear();
        }
        self.env.loads.retain(|load| !names.contains(&load.2));
        kinded
    }

    /// The kinds at a loop's head: what came in met with what one pass leaves, except that a literal, static or
    /// dynamic string that came in stays one unless a parameter meets it. The pass is walked once without reporting.
    pub fn settle(&mut self, kinded: &[(std::rc::Rc<str>, u32, u32)], pass: impl FnOnce(&mut Self)) {
        if kinded.is_empty() {
            return;
        }
        let (head, mark, frame) = (self.env.clone(), self.found.len(), self.frame);
        let (equals, calls) = (self.equals.len(), self.calls.len());
        pass(self);
        let end = std::mem::replace(&mut self.env, head);
        self.found.truncate(mark);
        self.equals.truncate(equals);
        self.calls.truncate(calls);
        self.frame = frame;
        for (name, entry, fresh) in kinded {
            let left = end
                .locals
                .iter()
                .rev()
                .find(|local| local.name == *name)
                .map_or(*fresh, |local| local.value);
            let came = self.kinds.get(entry).copied();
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
