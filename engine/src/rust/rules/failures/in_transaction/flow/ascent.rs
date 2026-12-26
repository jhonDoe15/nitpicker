use super::super::scope::Kind;
use super::walk::target;
use super::{Flow, Walker};
use crate::rust::rules::support::LOOPS;

impl Walker<'_, '_> {
    pub fn from(&self, call: u32) -> Flow {
        let view = &self.file.view;
        let mut flow = Flow::default();
        let mut at = call;
        while at != self.scope.end {
            let Some(outer) = view.parent(at) else { break };
            flow = flow.then(self.after(at, outer));
            let sometimes = flow.jump.filter(|_| !flow.stops && !flow.is_final());
            if let Some(target) = sometimes {
                let before = Flow {
                    unless: std::mem::take(&mut flow.before_the_jump),
                    ..Flow::default()
                };
                let is_out = self.file.covers(target, self.scope.end);
                let away = if is_out {
                    Flow {
                        stops: true,
                        ..Flow::default()
                    }
                } else {
                    before.then(self.from(target))
                };
                flow.jump = None;
                let onward = flow.then(self.from(outer));
                return self.either(&[away, onward]);
            }
            if let Some(target) = flow.jump.take().filter(|_| flow.commit.is_none() && !flow.returns) {
                if self.file.covers(target, self.scope.end) {
                    return Flow {
                        stops: true,
                        ..Flow::default()
                    };
                }
                flow.stops = false;
                at = target;
                continue;
            }
            if flow.is_final() {
                return flow;
            }
            at = outer;
        }
        flow.then(self.at_the_end())
    }

    fn at_the_end(&self) -> Flow {
        match self.scope.kind {
            Kind::Named => Flow {
                stops: true,
                ..Flow::default()
            },
            Kind::Closure { begin } => Flow {
                commit: Some(begin),
                stops: true,
                ..Flow::default()
            },
            Kind::Parameter => Flow {
                returns: true,
                stops: true,
                ..Flow::default()
            },
        }
    }

    fn after(&self, at: u32, outer: u32) -> Flow {
        let view = &self.file.view;
        let is = |name: &str| self.file.is_field(at, name);
        match view.kind(outer) {
            "if_expression" if is("condition") => self.branches(outer, false),
            "match_expression" if is("value") => self.branches(outer, false),
            "let_declaration" if is("value") => self.branches(outer, false),
            "if_expression" | "match_expression" | "match_block" | "match_arm" | "else_clause" | "let_declaration" => {
                Flow::default()
            }
            "loop_expression" if is("body") && self.is_only_left_when_it_worked(outer) => Flow {
                stops: true,
                ..Flow::default()
            },
            kind if LOOPS.contains(&kind) => {
                if is("body") {
                    Flow::default()
                } else {
                    self.body_of(outer, false)
                }
            }
            "return_expression" => self.leaving(Some(at)),
            "break_expression" => Flow {
                stops: true,
                jump: target(view, outer),
                ..Flow::default()
            },
            _ => {
                let siblings = view.children(outer);
                let next = siblings
                    .iter()
                    .position(|sibling| *sibling == at)
                    .map_or(siblings.len(), |place| place + 1);
                self.in_order(&siblings[next..], false)
            }
        }
    }

    fn is_only_left_when_it_worked(&self, around: u32) -> bool {
        let view = &self.file.view;
        let worked: Vec<u32> = self
            .choices
            .values()
            .flat_map(|choice| choice.worked.iter().flatten().copied())
            .collect();
        let is_a_way_out = |node: &u32| view.kind(*node) == "break_expression" && target(view, *node) == Some(around);
        let mut ways_out = view.below(around).filter(is_a_way_out);
        self.has_failed && ways_out.all(|node| worked.iter().any(|branch| self.file.covers(*branch, node)))
    }
}
