//! The switch, try and label contexts of `code-path-state.js`, and the statements that leave a path: break,
//! continue, return, throw and yield.
use super::{Break, Leaving, Position, State, Switch, Try};
use crate::typescript::rules::support::code_path::segments::{Graph, SegmentId};

impl State {
    pub fn push_switch(&mut self, graph: &mut Graph, has_case: bool, label: Option<String>) {
        self.switches.push(Switch {
            has_case,
            default_segments: None,
            default_body: None,
            found_empty_default: false,
            last_is_default: false,
            fork_count: 0,
        });
        self.push_break(graph, true, label);
    }

    pub fn pop_switch(&mut self, graph: &mut Graph) {
        let context = self.switches.pop().expect("switch");
        let fork = self.fork;
        let broken = self.pop_break(graph).broken;
        if context.fork_count == 0 {
            if !graph.is_empty(broken) {
                let next = graph.make_next(fork, (-1, -1));
                graph.add(broken, next);
                let joined = graph.make_next(broken, (0, -1));
                graph.replace_head(fork, joined);
            }
            return;
        }
        let last_segments = graph.head(fork);
        self.fork_bypass_path(graph);
        let last_case_segments = graph.head(fork);
        graph.add(broken, last_segments);
        if !context.last_is_default {
            match (&context.default_segments, &context.default_body) {
                (Some(default_segments), Some(default_body)) => {
                    graph.disconnect(default_segments, default_body);
                    self.make_looped(graph, &last_case_segments, default_body);
                }
                (None, Some(default_body)) => self.make_looped(graph, &last_case_segments, default_body),
                _ => graph.add(broken, last_case_segments),
            }
        }
        for _ in 0..context.fork_count {
            self.fork = graph.upper(self.fork).expect("upper fork");
        }
        let joined = graph.make_next(broken, (0, -1));
        graph.replace_head(self.fork, joined);
    }

    pub fn make_switch_case_body(&mut self, graph: &mut Graph, empty_body: bool, default_case: bool) {
        if !self.switches.last().expect("switch").has_case {
            return;
        }
        let parent = self.fork;
        let fork = self.push_fork(graph, false);
        let next = graph.make_next(parent, (0, -1));
        graph.add(fork, next);
        let (parent_head, head) = (graph.head(parent), graph.head(fork));
        let context = self.switches.last_mut().expect("switch");
        if default_case {
            context.default_segments = Some(parent_head);
            if empty_body {
                context.found_empty_default = true;
            } else {
                context.default_body = Some(head);
            }
        } else if !empty_body && context.found_empty_default {
            context.found_empty_default = false;
            context.default_body = Some(head);
        }
        context.last_is_default = default_case;
        context.fork_count += 1;
    }

    pub fn push_try(&mut self, graph: &mut Graph, has_finalizer: bool) {
        let returned = has_finalizer.then(|| graph.new_fork(self.fork, false));
        let thrown = graph.new_fork(self.fork, false);
        self.tries.push(Try {
            has_finalizer,
            position: Position::Try,
            returned,
            thrown,
            last_of_try_reachable: false,
            last_of_catch_reachable: false,
        });
    }

    pub fn pop_try(&mut self, graph: &mut Graph) {
        let context = self.tries.pop().expect("try");
        if context.position == Position::Catch {
            self.pop_fork(graph);
            return;
        }
        let returned_empty = context.returned.is_none_or(|returned| graph.is_empty(returned));
        let thrown_empty = graph.is_empty(context.thrown);
        if returned_empty && thrown_empty {
            return;
        }
        let head = graph.head(self.fork);
        self.fork = graph.upper(self.fork).expect("upper fork");
        let (normal, leaving) = head.split_at(head.len() / 2);
        if !returned_empty {
            let target = self.return_target();
            self.leave(graph, target, true, leaving.to_vec());
        }
        if !thrown_empty {
            let target = self.throw_target();
            self.leave(graph, target, false, leaving.to_vec());
        }
        graph.replace_head(self.fork, normal.to_vec());
    }

    pub fn make_catch_block(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        let fresh = graph.new_fork(fork, false);
        let reachable = graph.is_reachable(fork);
        let context = self.tries.last_mut().expect("try");
        let original = context.thrown;
        context.position = Position::Catch;
        context.thrown = fresh;
        context.last_of_try_reachable = reachable;
        let head = graph.head(fork);
        graph.add(original, head);
        let thrown_segments = graph.make_next(original, (0, -1));
        self.push_fork(graph, false);
        self.fork_bypass_path(graph);
        graph.add(self.fork, thrown_segments);
    }

    pub fn make_finally_block(&mut self, graph: &mut Graph) {
        let mut fork = self.fork;
        let (returned, thrown, position) = {
            let context = self.tries.last().expect("try");
            (context.returned, context.thrown, context.position)
        };
        let leaving_heads = graph.head(fork);
        if position == Position::Catch {
            self.pop_fork(graph);
            fork = self.fork;
            self.tries.last_mut().expect("try").last_of_catch_reachable = graph.is_reachable(fork);
        } else {
            self.tries.last_mut().expect("try").last_of_try_reachable = graph.is_reachable(fork);
        }
        self.tries.last_mut().expect("try").position = Position::Finally;
        let returned_list = returned
            .map(|returned| graph.list(returned).to_vec())
            .unwrap_or_default();
        let thrown_list = graph.list(thrown).to_vec();
        if returned_list.is_empty() && thrown_list.is_empty() {
            return;
        }
        let mut segments = graph.make_next(fork, (-1, -1));
        for place in 0..graph.count(fork) {
            let mut before: Vec<SegmentId> = leaving_heads.get(place).copied().into_iter().collect();
            before.extend(returned_list.iter().filter_map(|heads| heads.get(place).copied()));
            before.extend(thrown_list.iter().filter_map(|heads| heads.get(place).copied()));
            segments.push(graph.new_next(&before));
        }
        self.push_fork(graph, true);
        graph.add(self.fork, segments);
    }

    /// `getReturnContext`: the innermost try statement whose finally block a return passes through.
    pub(super) fn return_target(&self) -> Leaving {
        let found = self
            .tries
            .iter()
            .rposition(|context| context.has_finalizer && context.position != Position::Finally);
        found.map_or(Leaving::Path, Leaving::Try)
    }

    /// `getThrowContext`: the innermost try statement that catches a throw or runs a finally block after it.
    pub(super) fn throw_target(&self) -> Leaving {
        let found = self.tries.iter().rposition(|context| {
            context.position == Position::Try || (context.has_finalizer && context.position == Position::Catch)
        });
        found.map_or(Leaving::Path, Leaving::Try)
    }

    /// Adds leaving segments to the returned or thrown fork of a try statement, or to the code path's own ends.
    fn leave(&mut self, graph: &mut Graph, target: Leaving, returned: bool, segments: Vec<SegmentId>) {
        match target {
            Leaving::Try(at) => {
                let context = &self.tries[at];
                let fork = if returned {
                    context.returned.expect("returned fork")
                } else {
                    context.thrown
                };
                graph.add(fork, segments);
            }
            Leaving::Path => self.ends.add(returned, &segments),
        }
    }

    /// `makeFinal`: the reachable segments the path ends in return.
    pub fn make_final(&mut self, graph: &Graph) {
        let segments = self.current.clone();
        if segments
            .first()
            .is_some_and(|segment| graph.segment(*segment).reachable)
        {
            self.ends.add(true, &segments);
        }
    }

    pub fn make_yield(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        if graph.is_reachable(fork) {
            let leaving = graph.head(fork);
            self.leave(graph, self.return_target(), true, leaving.clone());
            self.leave(graph, self.throw_target(), false, leaving);
            let next = graph.make_next(fork, (-1, -1));
            graph.replace_head(fork, next);
        }
    }

    pub fn make_first_throwable_path_in_try_or_catch(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        if !graph.is_reachable(fork) {
            return;
        }
        let Leaving::Try(at) = self.throw_target() else { return };
        let context = &self.tries[at];
        if !graph.is_empty(context.thrown) {
            return;
        }
        if context.position != Position::Try
            && (self.bundled || context.position != Position::Catch || !context.has_finalizer)
        {
            return;
        }
        let thrown = context.thrown;
        graph.add(thrown, graph.head(fork));
        let next = graph.make_next(fork, (-1, -1));
        graph.replace_head(fork, next);
    }

    pub fn push_break(&mut self, graph: &mut Graph, breakable: bool, label: Option<String>) {
        let broken = graph.new_fork(self.fork, false);
        self.breaks.push(Break {
            breakable,
            label,
            broken,
        });
    }

    pub fn pop_break(&mut self, graph: &mut Graph) -> Break {
        let context = self.breaks.pop().expect("break");
        let fork = self.fork;
        if !context.breakable && !graph.is_empty(context.broken) {
            graph.add(context.broken, graph.head(fork));
            let next = graph.make_next(context.broken, (0, -1));
            graph.replace_head(fork, next);
        }
        context
    }

    pub fn make_break(&mut self, graph: &mut Graph, label: Option<&str>) {
        let fork = self.fork;
        if !graph.is_reachable(fork) {
            return;
        }
        let found = self.breaks.iter().rev().find(|context| match label {
            Some(label) => context.label.as_deref() == Some(label),
            None => context.breakable,
        });
        if let Some(context) = found {
            graph.add(context.broken, graph.head(fork));
        }
        let next = graph.make_unreachable(fork, (-1, -1));
        graph.replace_head(fork, next);
    }

    pub fn make_return(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        if graph.is_reachable(fork) {
            self.leave(graph, self.return_target(), true, graph.head(fork));
            let next = graph.make_unreachable(fork, (-1, -1));
            graph.replace_head(fork, next);
        }
    }

    pub fn make_throw(&mut self, graph: &mut Graph) {
        let fork = self.fork;
        if graph.is_reachable(fork) {
            self.leave(graph, self.throw_target(), false, graph.head(fork));
            let next = graph.make_unreachable(fork, (-1, -1));
            graph.replace_head(fork, next);
        }
    }
}
