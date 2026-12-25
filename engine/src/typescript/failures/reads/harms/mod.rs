//! What goes wrong when a failed read is taken for "nothing found".
mod again;
mod asked;
mod random;

use super::drops::Entry;
use super::follow::{Event, Run, What};
use super::links::Scope;
use crate::typescript::failures::calls::{Act, Called, Relation, is_left_over};
use crate::typescript::failures::signs::done::marks_done;
use crate::typescript::support::words::words;
use oxc_ast::ast::CallExpression;
use oxc_span::Span;

pub enum Harm {
    /// A change of each item does not run, and later code relies on it.
    Skipped { shown: String, start: u32, relied: u32 },
    /// Something is made that may be there already.
    Again { shown: String, start: u32 },
    /// What is stored is replaced with what was built on the default.
    Replaced { shown: String, start: u32 },
}

impl Harm {
    pub fn start(&self) -> u32 {
        match self {
            Harm::Skipped { start, .. } | Harm::Again { start, .. } | Harm::Replaced { start, .. } => *start,
        }
    }
}

/// Removals that take back an access or a copy, and nothing that still has parts.
const LIGHT: &[&str] = &["invalidate", "expire", "detach", "block"];
const SHORT_LIVED: &[&str] = &[
    "lock",
    "temp",
    "tmp",
    "timer",
    "timeout",
    "interval",
    "heartbeat",
    "polling",
    "maintenance",
    "listener",
    "loading",
    "loader",
    "progress",
    "spinner",
    "toast",
    "overlay",
    "typing",
    "indicator",
];

/// What stands on a screen only for a while, when it is removed by itself: `statusMessage.delete()`.
const ON_SCREEN: &[&str] = &["status", "reaction", "reply", "interaction"];
const PASSING: &[&str] = &["tmp", "temp", "temporary"];

pub struct Judge<'r, 'b> {
    pub scope: &'r Scope<'r, 'b>,
    pub entry: &'r Entry,
}

impl<'b> Judge<'_, 'b> {
    /// The failed read, and the helper around it as this function calls it.
    fn reads(&self) -> impl Iterator<Item = &Called> {
        std::iter::once(&self.entry.drop.read).chain(&self.entry.drop.helper)
    }

    /// How a change relates to what was read, by the name of the read or of the helper around it.
    fn relation(&self, called: &Called) -> Relation {
        if self.reads().any(Called::is_about_quality) {
            return Relation::Unsaid;
        }
        let found: Vec<Relation> = self.reads().map(|read| read.relation(called)).collect();
        let first = [Relation::Same, Relation::Different]
            .into_iter()
            .find(|one| found.contains(one));
        first.unwrap_or(Relation::Unsaid)
    }

    fn is_same_store(&self, called: &Called) -> bool {
        self.reads().any(|read| read.is_same_store(called))
    }

    /// The change is about the thing that was read, as far as the names say.
    fn is_same(&self, called: &Called) -> bool {
        match self.relation(called) {
            Relation::Same => true,
            Relation::Different => false,
            Relation::Unsaid => self.is_same_store(called),
        }
    }

    fn is_outdated(&self) -> bool {
        self.reads().any(|read| read.is_outdated)
    }

    fn removes_what_held_them(called: &Called, text: &str) -> bool {
        let is_alone = called.is_given_nothing();
        let words_of = words;
        let words = words(if is_alone { &called.shown } else { &called.name });
        let is_passing = (is_alone && words.iter().any(|word| ON_SCREEN.contains(&word.as_str())))
            || words_of(text).iter().any(|word| PASSING.contains(&word.as_str()));
        called.act == Some(Act::Remove)
            && !LIGHT.contains(&called.first_word().as_str())
            && !is_passing
            && !words.iter().any(|word| SHORT_LIVED.contains(&word.as_str()))
    }

    fn relies(&self, event: &Event<'b>, skipped: &Called, list: Span) -> bool {
        let was_removed = skipped.act == Some(Act::Remove);
        match &event.what {
            What::Claimed => was_removed && !self.is_outdated() && !is_left_over(self.scope.nodes.text(list)),
            What::Ran { called, .. } if called.closes_down() => false,
            What::Ran { call, called, .. } => {
                let is_made = called.act == Some(Act::Make) && !again::sends(called);
                (!event.repeats && Self::removes_what_held_them(called, self.scope.nodes.text(call.span)))
                    || marks_done(called, call)
                    || (was_removed && is_made && self.is_same(called))
            }
            _ => false,
        }
    }

    /// The same things are removed by a condition of their own, or somebody looks what is left.
    fn is_made_up_for(&self, events: &[Event<'b>], event: &Event<'b>, skipped: &Called) -> bool {
        events
            .iter()
            .filter(|other| other.meets(event) || other.because)
            .any(|other| match &other.what {
                What::Ran { called, .. } => {
                    let is_elsewhere = skipped.holder().is_some_and(|holder| called.holder() != Some(holder));
                    skipped.act == Some(Act::Remove)
                        && called.act == skipped.act
                        && !called.takes_one()
                        && called.relation(skipped) == Relation::Same
                        && !is_elsewhere
                }
                What::Read { called } => other.start > event.start && called.relation(skipped) == Relation::Same,
                _ => false,
            })
    }

    fn skipped(&self, events: &[Event<'b>]) -> Option<Harm> {
        events.iter().enumerate().find_map(|(at, event)| {
            let What::Skipped { called, list } = &event.what else {
                return None;
            };
            if self.is_made_up_for(events, event, called) {
                return None;
            }
            let harm = |relied: u32| Harm::Skipped {
                shown: called.shown.clone(),
                start: event.start,
                relied,
            };
            if event.is_past {
                let left = events[..at]
                    .iter()
                    .find(|one| matches!(one.what, What::Claimed) && one.because);
                let left = left.filter(|left| left.meets(event) && self.relies(left, called, *list));
                return left.map(|left| harm(left.start));
            }
            let mut later = events[at + 1..]
                .iter()
                .filter(|one| one.meets(event) && one.start > event.start);
            later
                .find(|one| self.relies(one, called, *list))
                .map(|one| harm(one.start))
        })
    }

    fn replaced(&self, called: &Called, loses: bool) -> bool {
        loses && matches!(called.act, Some(Act::Store | Act::Patch)) && self.is_same(called)
    }

    fn ran(&self, events: &[Event<'b>], at: usize) -> Option<Harm> {
        let event = &events[at];
        let What::Ran {
            call,
            called,
            takes_place,
            loses,
        } = &event.what
        else {
            return None;
        };
        let (shown, start) = (called.shown.clone(), event.start);
        if self.replaced(called, *loses) {
            return Some(Harm::Replaced { shown, start });
        }
        let is_again = event.because && self.is_made_again(&events[..at], call, called, *takes_place);
        is_again.then_some(match called.act {
            Some(Act::Make) => Harm::Again { shown, start },
            _ => Harm::Replaced { shown, start },
        })
    }

    fn target_says(&self, call: &'b CallExpression<'b>, says: fn(&str) -> bool) -> bool {
        self.scope
            .target(&call.callee)
            .and_then(|key| self.scope.files.text(&key))
            .is_some_and(|(text, _)| says(&text))
    }

    pub fn harm(&self) -> (Option<Harm>, Vec<Event<'b>>) {
        let events = Run::of(self.scope, self.entry.function, &self.entry.site);
        let ran = (0..events.len()).filter_map(|at| self.ran(&events, at));
        let found = self.skipped(&events).into_iter().chain(ran).min_by_key(Harm::start);
        (found, events)
    }
}
