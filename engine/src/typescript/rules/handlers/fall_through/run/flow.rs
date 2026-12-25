//! Where a statement goes on, how it leaves early, and what a run meets on the way.
use super::state::State;
use crate::typescript::rules::support::view::Node;

pub struct Jump {
    pub breaks: bool,
    pub label: Option<String>,
    pub state: State,
}

pub struct Exit<'s> {
    pub state: State,
    pub value: Option<Node<'s>>,
}

#[derive(Default)]
pub struct Flow<'s> {
    pub next: Vec<State>,
    pub jumps: Vec<Jump>,
    pub exits: Vec<Exit<'s>>,
}

impl<'s> Flow<'s> {
    pub fn to(next: Vec<State>) -> Flow<'s> {
        Flow {
            next,
            ..Flow::default()
        }
    }

    /// Takes over how the other flow leaves, and gives back where it goes on.
    pub fn leave(&mut self, other: Flow<'s>) -> Vec<State> {
        self.jumps.extend(other.jumps);
        self.exits.extend(other.exits);
        other.next
    }
}

/// What the run of one answer has met after its branch.
#[derive(Default)]
pub struct Met {
    /// The statements that hold work.
    pub works: Vec<u32>,
    pub answers_again: bool,
    /// A condition keeps a later answer from this run.
    pub keeps_an_answer_away: bool,
}
