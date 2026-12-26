//! Reports the steps of a body that dereference or unbox what may be null.
use super::super::{DEREFERENCED, Flow, Seen};
use crate::engine::source::{children, named_children};
use crate::java::flow::cfg::Exit;
use tree_sitter::Node;

/// Where a step dereferences: `tray.tag = tag` writes through `tray`: the field access on the left is no step of its
/// own, the assignment is, and the write dereferences `tray` as a read would.
fn site(step: Node) -> Node {
    if step.kind() != "assignment_expression" {
        return step;
    }
    let left = step.child_by_field_name("left");
    left.filter(|left| left.kind() == "field_access").unwrap_or(step)
}

/// The object a site dereferences, and the sign after it.
fn dereferenced(site: Node) -> Option<(Node, &'static str)> {
    let (object, mark) = match site.kind() {
        "field_access" | "method_invocation" => (site.child_by_field_name("object"), "."),
        "array_access" => (site.child_by_field_name("array"), "["),
        "method_reference" => (named_children(site).into_iter().next(), "::"),
        _ => return None,
    };
    Some((object?, mark))
}

impl<'a, 't> Flow<'a, 't> {
    pub fn report_steps(&mut self, unit: Node<'t>, reported: &mut Seen) {
        for block in 0..self.cfg.blocks.len() {
            self.copy = self.cfg.blocks[block].copy;
            for position in 0..self.cfg.blocks[block].steps.len() {
                let step = self.cfg.blocks[block].steps[position];
                self.sites(step, unit, reported);
                if self.unboxes(step) {
                    self.unboxing(step, reported);
                }
                self.report_dereference(site(step), reported);
            }
        }
    }

    fn report_dereference(&mut self, site: Node, reported: &mut Seen) {
        let Some((object, mark)) = dereferenced(site) else {
            return;
        };
        if !self.may_be_null(object) || !reported.insert((site.id(), DEREFERENCED)) {
            return;
        }
        let after = |part: &Node| part.kind() == mark && part.start_byte() >= object.end_byte();
        let sign = children(site).into_iter().find(after);
        let at = sign
            .filter(|_| mark != "::")
            .map_or(site.start_byte(), |sign| sign.start_byte());
        let message = format!("dereferenced expression '{}' is @Nullable", self.text(object));
        self.context.report("NullAway", site, at, &message);
    }

    pub fn report_tests(&mut self, reported: &mut Seen) {
        for block in 0..self.cfg.blocks.len() {
            if let Exit::Branch(test, _, _) = &self.cfg.blocks[block].exit {
                let test = *test;
                self.copy = self.cfg.blocks[block].copy;
                if self.unboxed_test(test) {
                    self.unboxing_test(test, reported);
                }
            }
        }
    }
}
