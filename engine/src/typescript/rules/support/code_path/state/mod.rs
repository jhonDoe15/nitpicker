//! `code-path-state.js` of ESLint 10.9.1: the state of one code path while the analysis walks it, its fork contexts
//! and the contexts of the choices, loops, switches, tries and labels it is inside. Each context's `upper` is the one
//! below it on its stack.
mod jumps;
mod loops;

use super::segments::{ForkId, Graph, SegmentId};

#[derive(Clone, Copy, PartialEq)]
pub enum ChoiceKind {
    And,
    Or,
    Nullish,
    Test,
    Loop,
}

pub struct Choice {
    pub kind: ChoiceKind,
    forking: bool,
    pub yes: ForkId,
    pub no: ForkId,
    pub nullish: ForkId,
    pub processed: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum LoopKind {
    While,
    DoWhile,
    For,
    ForIn,
    ForOf,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Position {
    Try,
    Catch,
    Finally,
}

pub struct Break {
    pub breakable: bool,
    pub label: Option<String>,
    pub broken: ForkId,
}

pub struct Loop {
    pub kind: LoopKind,
    pub label: Option<String>,
    pub broken: ForkId,
    /// The constant value of the test, when it is a literal (`undefined` otherwise, as `None`).
    pub test: Option<bool>,
    pub continue_dest: Option<Vec<SegmentId>>,
    pub entry: Option<Vec<SegmentId>>,
    pub continue_fork: Option<ForkId>,
    pub end_of_init: Option<Vec<SegmentId>>,
    pub test_segments: Option<Vec<SegmentId>>,
    pub end_of_test: Option<Vec<SegmentId>>,
    pub update_segments: Option<Vec<SegmentId>>,
    pub end_of_update: Option<Vec<SegmentId>>,
    pub prev_segments: Option<Vec<SegmentId>>,
    pub left_segments: Option<Vec<SegmentId>>,
    pub end_of_left: Option<Vec<SegmentId>>,
}

pub struct Switch {
    pub has_case: bool,
    pub default_segments: Option<Vec<SegmentId>>,
    pub default_body: Option<Vec<SegmentId>>,
    pub found_empty_default: bool,
    pub last_is_default: bool,
    pub fork_count: usize,
}

pub struct Try {
    pub has_finalizer: bool,
    pub position: Position,
    pub returned: Option<ForkId>,
    pub thrown: ForkId,
    pub last_of_try_reachable: bool,
    pub last_of_catch_reachable: bool,
}

/// Where a return, throw or yield leaves to: a try statement's fork, or the end of the code path itself.
#[derive(Clone, Copy)]
pub enum Leaving {
    Path,
    Try(usize),
}

pub struct State {
    pub fork: ForkId,
    pub current: Vec<SegmentId>,
    pub choices: Vec<Choice>,
    pub switches: Vec<Switch>,
    pub tries: Vec<Try>,
    pub loops: Vec<Loop>,
    pub breaks: Vec<Break>,
    /// The chain expressions entered, each with the number of choices its optional parts opened.
    pub chains: Vec<usize>,
    /// The loops `makeLooped` linked, for the analyzer to announce.
    pub looped: Vec<(SegmentId, SegmentId)>,
    pub ends: Ends,
    /// Analyse as the older copy `eslint-plugin-react-hooks` bundles (see `walk_bundled`).
    pub bundled: bool,
}

/// What a code path keeps of its ends: `initialSegment`, the segments `returnedForkContext`, `thrownForkContext` and
/// `finalSegments` collect, and the graph's clock when it ended.
#[derive(Clone, Default)]
pub struct Ends {
    pub initial: SegmentId,
    pub returned: Vec<SegmentId>,
    pub thrown: Vec<SegmentId>,
    pub finals: Vec<SegmentId>,
    pub at: u32,
}

impl Ends {
    /// `addToReturnedOrThrown`.
    pub(crate) fn add(&mut self, returned: bool, segments: &[SegmentId]) {
        for segment in segments {
            let (dest, others) = if returned {
                (&mut self.returned, &self.thrown)
            } else {
                (&mut self.thrown, &self.returned)
            };
            dest.push(*segment);
            if !others.contains(segment) {
                self.finals.push(*segment);
            }
        }
    }
}

impl State {
    pub fn new(graph: &mut Graph, bundled: bool) -> State {
        let fork = graph.new_root_fork();
        let ends = Ends {
            initial: graph.head(fork)[0],
            ..Ends::default()
        };
        State {
            fork,
            current: Vec::new(),
            choices: Vec::new(),
            switches: Vec::new(),
            tries: Vec::new(),
            loops: Vec::new(),
            breaks: Vec::new(),
            chains: Vec::new(),
            looped: Vec::new(),
            ends,
            bundled,
        }
    }

    pub fn head(&self, graph: &Graph) -> Vec<SegmentId> {
        graph.head(self.fork)
    }

    fn parent_fork(&self, graph: &Graph) -> ForkId {
        graph.upper(self.fork).expect("parent fork")
    }

    pub(crate) fn make_looped(&mut self, graph: &mut Graph, from: &[SegmentId], to: &[SegmentId]) {
        let linked = graph.make_looped(from, to);
        self.looped.extend(linked);
    }

    pub fn push_fork(&mut self, graph: &mut Graph, fork_leaving: bool) -> ForkId {
        self.fork = graph.new_fork(self.fork, fork_leaving);
        self.fork
    }

    pub fn pop_fork(&mut self, graph: &mut Graph) -> ForkId {
        let last = self.fork;
        self.fork = graph.upper(last).expect("upper fork");
        let next = graph.make_next(last, (0, -1));
        graph.replace_head(self.fork, next);
        last
    }

    pub fn fork_path(&mut self, graph: &mut Graph) {
        let parent = self.parent_fork(graph);
        let next = graph.make_next(parent, (-1, -1));
        graph.add(self.fork, next);
    }

    pub fn fork_bypass_path(&mut self, graph: &mut Graph) {
        let head = graph.head(self.parent_fork(graph));
        graph.add(self.fork, head);
    }

    pub fn push_choice(&mut self, graph: &mut Graph, kind: ChoiceKind, forking: bool) {
        let (yes, no, nullish) = (
            graph.new_fork(self.fork, false),
            graph.new_fork(self.fork, false),
            graph.new_fork(self.fork, false),
        );
        self.choices.push(Choice {
            kind,
            forking,
            yes,
            no,
            nullish,
            processed: false,
        });
    }

    fn add_head_to_all(graph: &mut Graph, choice: &Choice, head: &[SegmentId]) {
        graph.add(choice.yes, head.to_vec());
        graph.add(choice.no, head.to_vec());
        graph.add(choice.nullish, head.to_vec());
    }

    pub fn pop_choice(&mut self, graph: &mut Graph) -> Choice {
        let popped = self.choices.pop().expect("choice");
        let head = graph.head(self.fork);
        match popped.kind {
            ChoiceKind::And | ChoiceKind::Or | ChoiceKind::Nullish => {
                if !popped.processed {
                    Self::add_head_to_all(graph, &popped, &head);
                }
                if popped.forking {
                    let parent = self.choices.last_mut().expect("parent choice");
                    graph.move_all(parent.yes, popped.yes);
                    graph.move_all(parent.no, popped.no);
                    graph.move_all(parent.nullish, popped.nullish);
                    parent.processed = true;
                    return popped;
                }
            }
            ChoiceKind::Test => {
                if popped.processed {
                    graph.clear(popped.no);
                    graph.add(popped.no, head);
                } else {
                    graph.clear(popped.yes);
                    graph.add(popped.yes, head);
                }
            }
            ChoiceKind::Loop => return popped,
        }
        graph.add_all(popped.yes, popped.no);
        let next = graph.make_next(popped.yes, (0, -1));
        graph.replace_head(self.fork, next);
        popped
    }

    pub fn make_logical_right(&mut self, graph: &mut Graph) {
        let (fork, bundled) = (self.fork, self.bundled);
        let choice = self.choices.last_mut().expect("choice");
        if choice.processed {
            let previous = match choice.kind {
                ChoiceKind::And => choice.yes,
                ChoiceKind::Or => choice.no,
                _ => choice.nullish,
            };
            let next = graph.make_next(previous, (0, -1));
            graph.replace_head(fork, next);
            graph.clear(previous);
            choice.processed = false;
        } else {
            let head = graph.head(fork);
            match choice.kind {
                ChoiceKind::And => {
                    graph.add(choice.no, head.clone());
                    if !bundled {
                        graph.add(choice.nullish, head);
                    }
                }
                ChoiceKind::Or => graph.add(choice.yes, head),
                _ => {
                    graph.add(choice.yes, head.clone());
                    graph.add(choice.no, head);
                }
            }
            let next = graph.make_next(fork, (-1, -1));
            graph.replace_head(fork, next);
        }
    }

    pub fn make_if_consequent(&mut self, graph: &mut Graph) {
        let head = graph.head(self.fork);
        let choice = self.choices.last_mut().expect("choice");
        if !choice.processed {
            Self::add_head_to_all(graph, choice, &head);
        }
        choice.processed = false;
        let next = graph.make_next(choice.yes, (0, -1));
        graph.replace_head(self.fork, next);
    }

    pub fn make_if_alternate(&mut self, graph: &mut Graph) {
        let head = graph.head(self.fork);
        let choice = self.choices.last_mut().expect("choice");
        graph.clear(choice.yes);
        graph.add(choice.yes, head);
        choice.processed = true;
        let next = graph.make_next(choice.no, (0, -1));
        graph.replace_head(self.fork, next);
    }

    pub fn push_chain(&mut self) {
        self.chains.push(0);
    }

    pub fn pop_chain(&mut self, graph: &mut Graph) {
        let count = self.chains.pop().expect("chain");
        for _ in 0..count {
            self.pop_choice(graph);
        }
    }

    pub fn make_optional_node(&mut self, graph: &mut Graph) {
        if let Some(count) = self.chains.last_mut() {
            *count += 1;
            self.push_choice(graph, ChoiceKind::Nullish, false);
        }
    }

    pub fn make_optional_right(&mut self, graph: &mut Graph) {
        if !self.chains.is_empty() {
            self.make_logical_right(graph);
        }
    }
}
