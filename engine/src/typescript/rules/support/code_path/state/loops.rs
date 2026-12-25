//! The loop contexts of `code-path-state.js`: while, do-while, for, for-in and for-of, and `continue`.
use super::{ChoiceKind, Loop, LoopKind, State};
use crate::typescript::rules::support::code_path::segments::{Graph, SegmentId};

fn context(kind: LoopKind, label: Option<String>, broken: u32) -> Loop {
    Loop {
        kind,
        label,
        broken,
        test: None,
        continue_dest: None,
        entry: None,
        continue_fork: None,
        end_of_init: None,
        test_segments: None,
        end_of_test: None,
        update_segments: None,
        end_of_update: None,
        prev_segments: None,
        left_segments: None,
        end_of_left: None,
    }
}

impl State {
    fn current_loop(&mut self) -> &mut Loop {
        self.loops.last_mut().expect("loop")
    }

    pub fn push_loop(&mut self, graph: &mut Graph, kind: LoopKind, label: Option<String>) {
        let fork = self.fork;
        self.push_break(graph, true, label.clone());
        let broken = self.breaks.last().expect("break").broken;
        if matches!(kind, LoopKind::While | LoopKind::DoWhile | LoopKind::For) {
            self.push_choice(graph, ChoiceKind::Loop, false);
        }
        let mut pushed = context(kind, label, broken);
        if kind == LoopKind::DoWhile {
            pushed.continue_fork = Some(graph.new_fork(fork, false));
        }
        self.loops.push(pushed);
    }

    pub fn pop_loop(&mut self, graph: &mut Graph) {
        let context = self.loops.pop().expect("loop");
        let fork = self.fork;
        let broken = self.pop_break(graph).broken;
        match context.kind {
            LoopKind::While | LoopKind::For => {
                self.pop_choice(graph);
                let dest = context.continue_dest.clone().unwrap_or_default();
                let head = graph.head(fork);
                self.make_looped(graph, &head, &dest);
            }
            LoopKind::DoWhile => {
                let choice = self.pop_choice(graph);
                if !choice.processed {
                    graph.add(choice.yes, graph.head(fork));
                    graph.add(choice.no, graph.head(fork));
                }
                if context.test != Some(true) {
                    graph.add_all(broken, choice.no);
                }
                let entry = context.entry.clone().unwrap_or_default();
                for heads in graph.list(choice.yes).to_vec() {
                    self.make_looped(graph, &heads, &entry);
                }
            }
            LoopKind::ForIn | LoopKind::ForOf => {
                graph.add(broken, graph.head(fork));
                let (head, left) = (graph.head(fork), context.left_segments.clone().unwrap_or_default());
                self.make_looped(graph, &head, &left);
            }
        }
        let next = if graph.is_empty(broken) {
            graph.make_unreachable(fork, (-1, -1))
        } else {
            graph.make_next(broken, (0, -1))
        };
        graph.replace_head(fork, next);
    }

    pub fn make_while_test(&mut self, graph: &mut Graph, test: Option<bool>) {
        let fork = self.fork;
        let test_segments = graph.make_next(fork, (0, -1));
        let context = self.current_loop();
        context.test = test;
        context.continue_dest = Some(test_segments.clone());
        graph.replace_head(fork, test_segments);
    }

    pub fn make_while_body(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let choice = self.choices.last_mut().expect("choice");
        if !choice.processed {
            graph.add(choice.yes, graph.head(fork));
            graph.add(choice.no, graph.head(fork));
        }
        let (yes, no) = (choice.yes, choice.no);
        let context = self.loops.last().expect("loop");
        if context.test != Some(true) {
            graph.add_all(context.broken, no);
        }
        let next = graph.make_next(yes, (0, -1));
        graph.replace_head(fork, next);
    }

    pub fn make_do_while_body(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let body = graph.make_next(fork, (-1, -1));
        self.current_loop().entry = Some(body.clone());
        graph.replace_head(fork, body);
    }

    pub fn make_do_while_test(&mut self, graph: &mut Graph, test: Option<bool>) {
        let fork = self.fork;
        let context = self.current_loop();
        context.test = test;
        let continued = context.continue_fork.expect("continue fork");
        if !graph.is_empty(continued) {
            graph.add(continued, graph.head(fork));
            let test_segments = graph.make_next(continued, (0, -1));
            graph.replace_head(fork, test_segments);
        }
    }

    pub fn make_for_test(&mut self, graph: &mut Graph, test: Option<bool>) {
        let fork = self.fork;
        let end_of_init = graph.head(fork);
        let test_segments = graph.make_next(fork, (-1, -1));
        let context = self.current_loop();
        context.test = test;
        context.end_of_init = Some(end_of_init);
        context.continue_dest = Some(test_segments.clone());
        context.test_segments = Some(test_segments.clone());
        graph.replace_head(fork, test_segments);
    }

    /// `finalizeTestSegmentsOfFor`.
    fn finalize_for_test(&mut self, graph: &mut Graph, head: Vec<SegmentId>) {
        let choice = self.choices.last().expect("choice");
        let (yes, no, processed) = (choice.yes, choice.no, choice.processed);
        if !processed {
            let nullish = choice.nullish;
            graph.add(yes, head.clone());
            graph.add(no, head.clone());
            graph.add(nullish, head);
        }
        let context = self.loops.last().expect("loop");
        if context.test != Some(true) {
            graph.add_all(context.broken, no);
        }
        let end_of_test = graph.make_next(yes, (0, -1));
        self.current_loop().end_of_test = Some(end_of_test);
    }

    pub fn make_for_update(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let head = graph.head(fork);
        if self.current_loop().test_segments.is_some() {
            self.finalize_for_test(graph, head);
        } else {
            self.current_loop().end_of_init = Some(head);
        }
        let update = graph.make_disconnected(fork, (-1, -1));
        let context = self.current_loop();
        context.continue_dest = Some(update.clone());
        context.update_segments = Some(update.clone());
        graph.replace_head(fork, update);
    }

    pub fn make_for_body(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let head = graph.head(fork);
        if self.current_loop().update_segments.is_some() {
            self.current_loop().end_of_update = Some(head.clone());
            if let Some(test) = self.current_loop().test_segments.clone() {
                self.make_looped(graph, &head, &test);
            }
        } else if self.current_loop().test_segments.is_some() {
            self.finalize_for_test(graph, head);
        } else {
            self.current_loop().end_of_init = Some(head);
        }
        let context = self.loops.last().expect("loop");
        let body = match &context.end_of_test {
            Some(end_of_test) => end_of_test.clone(),
            None => {
                let previous = graph.new_fork(fork, false);
                graph.add(previous, context.end_of_init.clone().unwrap_or_default());
                if let Some(end_of_update) = &context.end_of_update {
                    graph.add(previous, end_of_update.clone());
                }
                graph.make_next(previous, (0, -1))
            }
        };
        let context = self.current_loop();
        if context.continue_dest.is_none() {
            context.continue_dest = Some(body.clone());
        }
        graph.replace_head(fork, body);
    }

    pub fn make_for_in_of_left(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let left = graph.make_disconnected(fork, (-1, -1));
        let context = self.current_loop();
        context.prev_segments = Some(graph.head(fork));
        context.left_segments = Some(left.clone());
        context.continue_dest = Some(left.clone());
        graph.replace_head(fork, left);
    }

    pub fn make_for_in_of_right(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let temporary = graph.new_fork(fork, false);
        graph.add(temporary, self.current_loop().prev_segments.clone().unwrap_or_default());
        let right = graph.make_next(temporary, (-1, -1));
        self.current_loop().end_of_left = Some(graph.head(fork));
        graph.replace_head(fork, right);
    }

    pub fn make_for_in_of_body(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let temporary = graph.new_fork(fork, false);
        graph.add(temporary, self.current_loop().end_of_left.clone().unwrap_or_default());
        let body = graph.make_next(temporary, (-1, -1));
        let (head, left) = (
            graph.head(fork),
            self.current_loop().left_segments.clone().unwrap_or_default(),
        );
        self.make_looped(graph, &head, &left);
        let broken = self.current_loop().broken;
        graph.add(broken, graph.head(fork));
        graph.replace_head(fork, body);
    }

    pub fn make_continue(&mut self, graph: &mut Graph, label: Option<&str>) {
        let fork = self.fork;
        if !graph.is_reachable(fork) {
            return;
        }
        let found = match label {
            None => self.loops.len().checked_sub(1),
            Some(label) => self
                .loops
                .iter()
                .rposition(|context| context.label.as_deref() == Some(label)),
        };
        if let Some(at) = found {
            let (dest, kind, broken, continued) = {
                let context = &self.loops[at];
                (
                    context.continue_dest.clone(),
                    context.kind,
                    context.broken,
                    context.continue_fork,
                )
            };
            match dest {
                Some(dest) => {
                    let head = graph.head(fork);
                    self.make_looped(graph, &head, &dest);
                    if matches!(kind, LoopKind::ForIn | LoopKind::ForOf) {
                        graph.add(broken, graph.head(fork));
                    }
                }
                None => {
                    if let Some(continued) = continued {
                        graph.add(continued, graph.head(fork));
                    }
                }
            }
        }
        let next = graph.make_unreachable(fork, (-1, -1));
        graph.replace_head(fork, next);
    }
}
