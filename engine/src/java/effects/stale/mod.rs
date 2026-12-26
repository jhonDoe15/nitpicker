//! `EntityReloadedAfterBulkUpdate`: a transaction loads an entity, changes its row with a `@Modifying` query, and loads
//! it again by the same identifier. The persistence context still holds the entity and hands back that object, so the
//! code after the second load reads the values from before the query.
//!
//! Silent when the context is emptied or the entity read again in between, when the query does (`clearAutomatically`),
//! when the code sets the same fields on the entity itself, and when only fields the query leaves alone are read.
pub(super) mod bulk;
mod events;
mod keys;
mod paths;
pub(super) mod value;

use super::flow::method::MethodFlow;
use super::flow::program::Program;
use super::jpa::entities::Entities;
use super::report::Report;
use super::scopes::Scopes;
use bulk::Bulks;
use events::{Bulk, Events, Finder, Form, Load};
use keys::Key;
use std::collections::HashSet;

pub const RULE: &str = "EntityReloadedAfterBulkUpdate";
const MODIFYING: &str = "org/springframework/data/jpa/repository/Modifying";
const DYNAMIC_UPDATE: &str = "Lorg/hibernate/annotations/DynamicUpdate;";

struct Stale<'a> {
    program: &'a Program,
    finder: Finder<'a>,
}

pub fn run(program: &Program, entities: &Entities, scopes: &Scopes, report: &mut Report) {
    if program.index.library(MODIFYING).is_none() {
        return;
    }
    let rule = Stale {
        program,
        finder: Finder::new(program, Bulks { program, entities }),
    };
    for scope in scopes.transactions() {
        let flow = &scope.flow;
        let whole = scope.label == "@Transactional" && events::opens(program, &flow.owner.class, flow.def());
        if whole && !flow.external && !program.imported(flow) {
            rule.check(flow, report);
        }
    }
}

/// The identifier in one form: that of the load an entity came from, when a getter reads it from the entity.
fn plain(finder: &Finder, events: &Events, key: &Key) -> Key {
    let Key::Getter(inner, getter) = key else {
        return key.clone();
    };
    let Key::Made(made) = &**inner else { return key.clone() };
    let load = events
        .loads
        .iter()
        .find(|load| load.at == *made && finder.is_id(&load.entity, getter));
    match load {
        Some(Load { id: Some(id), .. }) if id != key => plain(finder, events, id),
        _ => key.clone(),
    }
}

/// A second load that gives back the object of the first, and the field whose old value the code gets.
struct Found<'e> {
    first: &'e Load,
    property: String,
}

impl Stale<'_> {
    fn check(&self, flow: &MethodFlow, report: &mut Report) {
        let events = self.finder.of(flow);
        if events.bulks.is_empty() || events.loads.len() < 2 {
            return;
        }
        let mut told = HashSet::new();
        for again in &events.loads {
            let earlier: Vec<(&Bulk, Found)> = events
                .bulks
                .iter()
                .filter(|bulk| !told.contains(&bulk.at) && (bulk.form == Form::Apart || !bulk.update.clears))
                .filter_map(|bulk| self.first(flow, &events, bulk, again).map(|first| (bulk, first)))
                .collect();
            let Some((bulk, found)) = earlier.first() else { continue };
            told.extend(earlier.iter().map(|(bulk, _)| bulk.at));
            let detail = format!("{}|{}|{}", flow.name(), bulk.label, again.label);
            let entity = again
                .entity
                .rsplit('/')
                .next()
                .unwrap_or(&again.entity)
                .replace('$', ".");
            let extra = vec![
                ("form", bulk.form.text().into()),
                ("entity", entity.into()),
                ("first", found.first.label.clone().into()),
                ("query", bulk.label.clone().into()),
                ("again", again.label.clone().into()),
                ("property", found.property.clone().into()),
            ];
            report.add(RULE, flow, again.at, detail, extra);
        }
    }

    /// The load before the update that put the row into the context, when the second load gives that object back and
    /// the code uses what the update changed.
    fn first<'e>(&self, flow: &MethodFlow, events: &'e Events, bulk: &Bulk, again: &Load) -> Option<Found<'e>> {
        let row = plain(&self.finder, events, &bulk.id);
        let read = again.id.as_ref().map(|id| plain(&self.finder, events, id));
        if read.as_ref() != Some(&row) || !self.same_entity(&bulk.update.entity, &again.entity) {
            return None;
        }
        let of_row = |load: &&Load| {
            let own = matches!(&row, Key::Getter(inner, getter)
                if **inner == Key::Made(load.at) && self.finder.is_id(&load.entity, getter));
            let named = own
                || load
                    .id
                    .as_ref()
                    .is_some_and(|id| plain(&self.finder, events, id) == row);
            named && self.same_entity(&load.entity, &again.entity)
        };
        let property = self.old_value(&bulk.update.sets, again, events.loads.iter().filter(of_row))?;
        let barred = |index: usize| events.clears.contains(&index) || row.made() == Some(index);
        let before = |load: &&Load| {
            let closed = paths::nothing_found(self.program, flow, load.at);
            paths::leads(flow, load.at, bulk.at, &barred, &closed)
                && paths::leads(flow, bulk.at, again.at, &barred, &closed)
        };
        let other = |load: &&Load| load.at != again.at && load.at != bulk.at && bulk.at != again.at;
        let first = events.loads.iter().filter(other).filter(of_row).find(before)?;
        Some(Found { first, property })
    }

    /// A field the update sets, that the code does not set on the object as well, and whose old value the code gets
    /// from the second load. An entity with any other field changed is written back whole, old values included.
    fn old_value<'e>(&self, sets: &[String], again: &Load, loads: impl Iterator<Item = &'e Load>) -> Option<String> {
        let mut old: Vec<&String> = sets.iter().collect();
        for load in loads {
            old.retain(|set| !load.seen.rewritten && !load.seen.writes.contains(*set));
        }
        let seen = &again.seen;
        let used = old
            .iter()
            .find(|set| seen.reads.contains(**set) || seen.carries.contains(**set));
        let written_back = !seen.writes.is_empty() && !self.program.index.annotated(&again.entity, DYNAMIC_UPDATE);
        let whole = seen.escapes || seen.returned || written_back;
        used.or_else(|| old.first().filter(|_| whole)).map(ToString::to_string)
    }

    fn same_entity(&self, left: &str, right: &str) -> bool {
        self.program.index.is_subtype(left, right) || self.program.index.is_subtype(right, left)
    }
}
