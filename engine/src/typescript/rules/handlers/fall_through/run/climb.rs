//! The way of one answer: from the start of the function to the answer, and from the answer to the end.
use super::state::State;
use super::{Exit, Flow, Run};
use crate::typescript::rules::handlers::walk::is_function;
use crate::typescript::rules::support::view::Node;

const LOOPS: [&str; 5] = ["WhileStatement", "DoWhileStatement", "ForStatement", "ForInStatement", "ForOfStatement"];

impl<'s> Run<'_, '_, 's> {
    /// What the ways that reach a statement of the function know.
    pub fn arrive(&mut self, target: Node<'s>, start: State) -> Vec<State> {
        let around = target.ancestors().take_while(|parent| !is_function(*parent) && !parent.is("Program"));
        let mut path: Vec<Node> = std::iter::once(target).chain(around).collect();
        path.reverse();
        let mut states = vec![start.clone()];
        for (holder, inner) in path.iter().zip(&path[1..]) {
            states = self.descend(*holder, *inner, states);
        }
        if states.is_empty() { vec![start] } else { states }
    }

    fn descend(&mut self, holder: Node<'s>, inner: Node<'s>, states: Vec<State>) -> Vec<State> {
        let before =
            |field: &str| holder.nodes(field).into_iter().take_while(|sibling| *sibling != inner).collect::<Vec<_>>();
        match holder.kind() {
            "BlockStatement" => self.list(&before("body"), states).next,
            "SwitchCase" => self.list(&before("consequent"), states).next,
            "SwitchStatement" => self.into_case(holder, inner, &states),
            "IfStatement" => {
                let Some(test) = holder.node("test") else { return states };
                let states = self.pass(test, states);
                let (held, failed) = self.split(holder, test, &states);
                if holder.node("consequent") == Some(inner) { held } else { failed }
            }
            "TryStatement" if holder.node("handler") == Some(inner) => self.into_handler(holder, states),
            kind if LOOPS.contains(&kind) => {
                let written = self.file.written(holder);
                let enter = |mut state: State| {
                    state.forget(&written);
                    state
                };
                states.into_iter().map(enter).collect()
            }
            _ => states,
        }
    }

    /// Follows the ways from a statement to the end of its function. Work counts once they have left the branch.
    pub fn climb(&mut self, from: Node<'s>, states: Vec<State>) -> Vec<Exit<'s>> {
        let mut flow = Flow::to(states);
        let mut link = from;
        self.counting = self.counting || self.branch.node == from;
        while let Some(holder) = link.parent().filter(|_| !is_function(link)) {
            self.counting = self.counting || link == self.branch.arm;
            self.follow(holder, link, &mut flow);
            link = holder;
        }
        flow.exits.extend(flow.next.into_iter().map(|state| Exit { state, value: None }));
        flow.exits
    }

    fn follow(&mut self, holder: Node<'s>, link: Node<'s>, flow: &mut Flow<'s>) {
        let after = |field: &str| {
            holder.nodes(field).into_iter().skip_while(|sibling| *sibling != link).skip(1).collect::<Vec<_>>()
        };
        match holder.kind() {
            "BlockStatement" | "Program" => self.go_on(&after("body"), flow),
            "SwitchCase" => self.go_on(&after("consequent"), flow),
            "SwitchStatement" => {
                for case in after("cases") {
                    self.go_on(&case.nodes("consequent"), flow);
                }
                let caught = self.caught(holder, flow, false);
                flow.next.extend(caught);
            }
            "TryStatement" if holder.node("finalizer") != Some(link) => {
                let done = self.finish(holder, std::mem::take(flow));
                *flow = done;
            }
            "LabeledStatement" => *flow = self.after_label(holder, std::mem::take(flow)),
            kind if LOOPS.contains(&kind) => {
                let ended = std::mem::take(&mut flow.next);
                flow.next = self.after_loop(holder, flow, ended);
            }
            _ => {}
        }
    }

    fn go_on(&mut self, statements: &[Node<'s>], flow: &mut Flow<'s>) {
        let states = std::mem::take(&mut flow.next);
        let left = self.list(statements, states);
        flow.next = flow.leave(left);
    }
}
