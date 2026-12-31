mod message;

use super::after::{After, SetDay, Walk};
use super::names;
use super::paths::{apart, is_optional, repeats};
use super::place::Place;
use super::start::day::Day;
use super::start::{Dates, Origin, Start};
use super::step::{Form, Step};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

pub use message::message;

pub enum Use {
    Read,
    Late(Span),
    MonthEnd(Span),
    Due { repeated: bool },
}

pub struct Found {
    pub kind: Use,
    pub param: Option<SymbolId>,
}

struct Judge<'w, 'n, 'b> {
    dates: &'w Dates<'n, 'b>,
    step: &'w Step<'b>,
    place: Option<Place>,
    origin: Origin,
}

pub fn judge<'b>(dates: &Dates<'_, 'b>, step: &Step<'b>) -> Option<Found> {
    let origin = dates.origin(step.base);
    if !matches!(origin.start, Start::Today | Start::Any) {
        return None;
    }
    let param = origin.param;
    let judge = Judge {
        dates,
        step,
        place: step.place(dates),
        origin,
    };
    judge.kind().map(|kind| Found { kind, param })
}

impl<'b> Judge<'_, '_, 'b> {
    fn is_today(&self) -> bool {
        self.origin.start == Start::Today
    }

    fn declared(&self) -> Option<NodeId> {
        let symbol = self.place.as_ref()?.root?;
        Some(self.dates.nodes.semantic.scoping().symbol_declaration(symbol))
    }

    fn loop_around(&self) -> Option<Span> {
        let declared = self
            .declared()
            .map(|id| self.dates.nodes.semantic.nodes().kind(id).span());
        repeats(self.dates.nodes, self.step.id, declared)
    }

    fn is_local(&self) -> bool {
        match &self.place {
            None => true,
            Some(place) => {
                let nodes = self.dates.nodes;
                place.is_variable()
                    && self
                        .declared()
                        .is_some_and(|id| nodes.function(id) == nodes.function(self.step.id))
            }
        }
    }

    fn later(&self) -> Vec<NodeId> {
        let Some(place) = &self.place else { return Vec::new() };
        let nodes = self.dates.nodes;
        let around = self.loop_around();
        let mut uses = place.uses(nodes, self.step.id);
        uses.retain(|used| {
            let span = nodes.semantic.nodes().kind(*used).span();
            let again = around.is_some_and(|around| around.contains_inclusive(span));
            !self.step.span.contains_inclusive(span)
                && (span.start >= self.step.span.end || again)
                && !apart(nodes, self.step.id, *used)
        });
        uses
    }

    fn after(&self) -> Option<After<'b>> {
        let walk = Walk::new(self.dates, self.origin.held.as_ref(), self.place.clone());
        walk.from((self.step.id, self.step.span), self.later())
    }

    fn kind(&self) -> Option<Use> {
        let after = self.after()?;
        if after.corrected || after.rough {
            return None;
        }
        if let Some(set) = after
            .sets
            .iter()
            .filter(|set| self.is_set(set))
            .min_by_key(|set| set.span.start)
        {
            return self.set_later(set, &after.sets);
        }
        if self.is_month_read(&after) {
            return Some(Use::Read);
        }
        if let Some(view) = self.view(&after) {
            return Some(view);
        }
        self.is_due(&after).then(|| Use::Due {
            repeated: self.loop_around().is_some() && self.place.is_some(),
        })
    }

    fn is_set(&self, set: &SetDay<'b>) -> bool {
        !matches!(self.dates.day(set.day, 0), Day::Own(_) | Day::Counted(_))
    }

    fn is_set_either_way(&self, set: &SetDay<'b>, all: &[SetDay<'b>]) -> bool {
        let nodes = self.dates.nodes;
        let Some(branch) = nodes.semantic.nodes().ancestor_ids(set.id).find(
            |id| matches!(nodes.semantic.nodes().kind(*id), AstKind::IfStatement(found) if found.alternate.is_some()),
        ) else {
            return false;
        };
        let inside = nodes.semantic.nodes().kind(branch).span();
        let other = all.iter().any(|other| {
            other.alone && inside.contains_inclusive(other.span) && self.is_set(other) && apart(nodes, set.id, other.id)
        });
        other && !is_optional(nodes, self.step.id, branch)
    }

    fn set_later(&self, set: &SetDay<'b>, all: &[SetDay<'b>]) -> Option<Use> {
        let nodes = self.dates.nodes;
        let is_skipped = is_optional(nodes, self.step.id, set.id) && !self.is_set_either_way(set, all);
        if !set.alone || set.span.start < self.step.span.end || is_skipped {
            return None;
        }
        match self.dates.day(set.day, 0) {
            Day::Zero => {
                let function = self.dates.nodes.function(self.step.id);
                let name = function
                    .and_then(|function| self.dates.function_name(function))
                    .unwrap_or_default();
                (self.is_today() || names::is_month_end(&name)).then_some(Use::MonthEnd(set.span))
            }
            Day::Before => None,
            _ => Some(Use::Late(set.span)),
        }
    }

    fn is_month_read(&self, after: &After) -> bool {
        self.is_today()
            && self.is_local()
            && (after.strong || after.weak && !after.escaped)
            && !after.day
            && !after.whole
    }

    fn view(&self, after: &After) -> Option<Use> {
        let held = self.origin.held.as_ref().filter(|_| self.is_today())?;
        let in_place = self.place.as_ref() == Some(&held.place);
        if !after.held && !in_place {
            return None;
        }
        let shown = Walk::new(self.dates, None, None).everywhere(held.place.uses(self.dates.nodes, self.step.id));
        let shown = shown.filter(|shown| shown.strong || shown.weak)?;
        let has_day = shown.day || shown.whole;
        Some(if has_day {
            Use::Due { repeated: false }
        } else {
            Use::Read
        })
    }

    fn is_due(&self, after: &After) -> bool {
        let function = self.dates.nodes.function(self.step.id);
        let own = function
            .and_then(|function| self.dates.function_name(function))
            .unwrap_or_default();
        if names::is_helper(&own) && (after.returned || self.is_argument()) {
            return true;
        }
        if self.step.back {
            return false;
        }
        let root = self.place.as_ref().and_then(|place| {
            let symbol = place.root.filter(|_| place.path.is_empty());
            let name = symbol.map(|symbol| self.dates.nodes.semantic.scoping().symbol_name(symbol).to_string());
            name.or_else(|| place.path.last().cloned())
        });
        let mut said = after.names.iter().chain(root.as_ref());
        if said.clone().any(|name| names::is_due(name)) {
            return true;
        }
        let is_kept = !after.saved.is_empty() && said.any(|name| names::is_expiry(name));
        let is_plan = names::is_plan(&own)
            || after.saved.iter().any(|saved| {
                self.dates.nodes.within(*saved).any(|(_, kind)| match kind {
                    AstKind::IdentifierReference(name) => names::is_plan(name.name.as_str()),
                    AstKind::IdentifierName(name) => names::is_plan(name.name.as_str()),
                    _ => false,
                })
            });
        is_kept && is_plan && !names::is_reach(&own)
    }

    fn is_argument(&self) -> bool {
        self.declared()
            .is_some_and(|id| matches!(self.dates.nodes.semantic.nodes().kind(id), AstKind::FormalParameter(_)))
            && matches!(self.step.form, Form::Set { .. })
    }
}
