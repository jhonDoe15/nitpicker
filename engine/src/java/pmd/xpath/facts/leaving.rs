//! `nitpicker:leavesLoops()`: whether a node runs at most once for all the loops around it, because what follows it
//! always returns, throws or breaks out of them (#5831). The effects pass asks the same of bytecode
//! (`effects::flow::reach::leaving`); this reads the tree and answers no wherever it does not follow the code.
use super::super::eval::Machine;
use super::polling::{LOOPS, UNITS};
use crate::java::pmd::tree::ROOT;

const SWITCHES: &[&str] = &["SwitchStatement", "SwitchExpression"];

/// Where a statement goes when it is done.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Always out of the unit or of every loop in it.
    Leaves,
    /// Maybe to a loop, switch or label around it, by a `break`, `continue` or `yield`.
    Jumps,
    /// To the statement after it, or anywhere `Leaves` goes.
    Goes,
}

impl Machine<'_, '_> {
    /// Only the loops of the node's own method or lambda are read: with a loop or lambda around that unit, or when it
    /// is a lambda itself, the unit may run per item and the answer is no.
    pub fn leaves_loops(&self, node: u32) -> bool {
        let (mut at, mut outermost) = (node, None);
        while at != ROOT && !UNITS.contains(&self.name(at)) {
            let up = self.parent(at);
            if up != ROOT && LOOPS.contains(&self.name(up)) && self.loop_body(up) == Some(at) {
                outermost = Some(up);
            }
            at = up;
        }
        let Some(outermost) = outermost else { return false };
        while at != ROOT {
            if self.name(at) == "LambdaExpression" || LOOPS.contains(&self.name(at)) {
                return false;
            }
            at = self.parent(at);
        }
        !self.jumps_from(node, outermost) && self.climbs_out(node, outermost)
    }

    fn children(&self, node: u32) -> &[u32] {
        &self.tree.nodes[node as usize].children
    }

    fn loop_body(&self, found: u32) -> Option<u32> {
        let kids = self.children(found);
        if self.name(found) == "DoStatement" {
            kids.first().copied()
        } else {
            kids.last().copied()
        }
    }

    /// Goes up from the node to the outermost loop, one parent at a time, with where the code read so far goes.
    fn climbs_out(&self, node: u32, outermost: u32) -> bool {
        let (mut at, mut left) = (node, false);
        while at != outermost {
            let parent = self.parent(at);
            let next = match self.name(parent) {
                "ReturnStatement" | "ThrowStatement" => End::Leaves,
                "TryStatement" => self.after_part_of_try(parent, at, left, outermost),
                _ if left => End::Leaves,
                "Block" | "SwitchFallthroughBranch" => {
                    let after = self
                        .children(parent)
                        .iter()
                        .copied()
                        .skip_while(|kid| *kid != at)
                        .skip(1);
                    self.run(after, outermost)
                }
                "IfStatement" if self.children(parent).first() == Some(&at) => self.end(parent, outermost),
                name if SWITCHES.contains(&name) => self.end(parent, outermost),
                name if LOOPS.contains(&name) => End::Jumps,
                _ => End::Goes,
            };
            left = next == End::Leaves;
            at = parent;
            if next == End::Jumps {
                let Some(ended) = self.ended_switch(parent, outermost) else {
                    return false;
                };
                at = ended;
            }
        }
        left
    }

    /// The switch around the node that a `break` in it ends, when no jump in the switch goes further out: whatever the
    /// code in it does, it leaves or goes on after the switch.
    fn ended_switch(&self, node: u32, outermost: u32) -> Option<u32> {
        let mut at = node;
        while !SWITCHES.contains(&self.name(at)) {
            if at == outermost || LOOPS.contains(&self.name(at)) {
                return None;
            }
            at = self.parent(at);
        }
        (!self.jumps_from(at, outermost)).then_some(at)
    }

    /// An exception of the node, or of what follows it in the `try`, goes to a `catch`, so each has to leave too. After
    /// a `finally` the code goes on to wherever a jump before it was going.
    fn after_part_of_try(&self, whole: u32, part: u32, left: bool, outermost: u32) -> End {
        let same = if left { End::Leaves } else { End::Goes };
        if self.name(part) == "FinallyClause" {
            return if !left && self.jumps_from(whole, outermost) {
                End::Jumps
            } else {
                same
            };
        }
        let body = self.kids_named(whole, "Block").first().copied();
        let own = match self.name(part) {
            "Block" => same,
            "ResourceList" => body.map_or(End::Goes, |body| self.end(body, outermost)),
            _ => End::Goes,
        };
        let mut ends = vec![if self.name(part) == "CatchClause" { same } else { own }];
        if matches!(self.name(part), "Block" | "ResourceList") {
            let bodies = self
                .kids_named(whole, "CatchClause")
                .into_iter()
                .filter_map(|clause| self.children(clause).last().copied());
            ends.extend(bodies.map(|body| self.end(body, outermost)));
        }
        let last = self
            .kids_named(whole, "FinallyClause")
            .into_iter()
            .any(|clause| self.jumps_from(clause, outermost));
        if last || ends.contains(&End::Jumps) {
            End::Jumps
        } else if ends.iter().all(|end| *end == End::Leaves) {
            End::Leaves
        } else {
            End::Goes
        }
    }

    fn run(&self, statements: impl Iterator<Item = u32>, outermost: u32) -> End {
        statements
            .map(|statement| self.end(statement, outermost))
            .find(|end| *end != End::Goes)
            .unwrap_or(End::Goes)
    }

    fn end(&self, statement: u32, outermost: u32) -> End {
        let kids = self.children(statement);
        match self.name(statement) {
            "ReturnStatement" | "ThrowStatement" => End::Leaves,
            "BreakStatement" if self.breaks_out(statement, outermost) => End::Leaves,
            "Block" => self.run(kids.iter().copied(), outermost),
            "IfStatement" => {
                let ends: Vec<End> = kids.iter().skip(1).map(|kid| self.end(*kid, outermost)).collect();
                if ends.contains(&End::Jumps) {
                    End::Jumps
                } else if ends.len() == 2 && ends.iter().all(|end| *end == End::Leaves) {
                    End::Leaves
                } else {
                    End::Goes
                }
            }
            _ if self.jumps_from(statement, outermost) => End::Jumps,
            _ => End::Goes,
        }
    }

    /// Whether a jump in the statement, or the statement itself, goes to something around it without leaving every
    /// loop.
    fn jumps_from(&self, statement: u32, outermost: u32) -> bool {
        std::iter::once(statement).chain(self.below(statement)).any(|jump| {
            matches!(
                self.name(jump),
                "BreakStatement" | "ContinueStatement" | "YieldStatement"
            ) && !self.breaks_out(jump, outermost)
                && self.target(jump).is_none_or(|target| target < statement)
        })
    }

    /// The loop, switch or labelled statement a jump belongs to.
    fn target(&self, jump: u32) -> Option<u32> {
        let label = self.text_of(jump, "Label").filter(|label| !label.is_empty());
        let continues = self.name(jump) == "ContinueStatement";
        let mut at = self.parent(jump);
        while at != ROOT && !UNITS.contains(&self.name(at)) {
            let found = match &label {
                Some(label) => self.name(at) == "LabeledStatement" && self.text_of(at, "Label").as_ref() == Some(label),
                None => LOOPS.contains(&self.name(at)) || (!continues && SWITCHES.contains(&self.name(at))),
            };
            if found {
                return Some(at);
            }
            at = self.parent(at);
        }
        None
    }

    fn breaks_out(&self, jump: u32, outermost: u32) -> bool {
        self.name(jump) == "BreakStatement" && self.target(jump).is_some_and(|target| target <= outermost)
    }
}
