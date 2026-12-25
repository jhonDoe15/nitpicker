mod again;
mod claims;
mod random;
mod refused;
mod skipped;

use super::calls::fate::Fate;
use super::calls::{Called, Relation, inserted_table};
use super::facts::{Harm, Key, Wrong};
use super::walk::state::{Event, Ran};
use super::walk::{Calls, Outcome};
use crate::rust::rules::support::{View, bound};
use crate::wording::things::things;
use crate::wording::verbs::Act;
pub use again::is_harmless;

pub struct Judge<'a, 'f> {
    pub view: &'a View<'f>,
    pub calls: &'a Calls<'a, 'f>,
    pub function: u32,
    pub site: u32,
    pub read: &'a Called,
    pub outcome: &'a Outcome,
}

impl Judge<'_, '_> {
    fn text(&self, node: u32) -> &str {
        self.view.text(node)
    }

    fn line(&self, node: u32) -> usize {
        self.view
            .place(&self.view.file.text, self.view.nodes[node as usize].start)
            .0
    }

    fn function_name(&self) -> &str {
        self.view
            .field(self.function, "name")
            .map_or("", |name| self.view.text(name))
    }

    fn names(&self) -> Vec<String> {
        let mut outer = std::iter::successors(Some(self.site), |at| self.view.parent(*at));
        let holder = outer.find(|at| {
            matches!(
                self.view.kind(*at),
                "let_declaration" | "let_condition" | "match_expression" | "function_item"
            )
        });
        let holder = holder.filter(|holder| self.view.kind(*holder) != "function_item");
        let above = holder
            .filter(|holder| self.view.kind(*holder) == "match_expression")
            .and_then(|matched| {
                let outer = std::iter::successors(self.view.parent(matched), |at| self.view.parent(*at));
                let mut outer = outer.take_while(|at| !matches!(self.view.kind(*at), "block" | "function_item"));
                outer.find(|at| self.view.kind(*at) == "let_declaration")
            });
        let holders = holder.into_iter().chain(above);
        let patterns = holders.flat_map(|holder| match self.view.kind(holder) {
            "match_expression" => {
                let arms = self
                    .view
                    .field(holder, "body")
                    .map(|body| self.view.children(body).to_vec());
                arms.unwrap_or_default()
                    .iter()
                    .filter_map(|arm| self.view.field(*arm, "pattern"))
                    .collect()
            }
            _ => self.view.field(holder, "pattern").into_iter().collect::<Vec<u32>>(),
        });
        patterns.flat_map(|pattern| bound(self.view, pattern)).collect()
    }

    fn is_same(&self, called: &Called) -> bool {
        match self.read.relation(called) {
            Relation::Same => true,
            Relation::Different => false,
            Relation::Unsaid => self.read.is_same_store(called),
        }
    }

    fn key(&self, called: &Called) -> Option<Key> {
        (!called.is_query()).then(|| Key::of(self.view, called.call))
    }

    fn wrong(&self, called: &Called, start: u32, harm: Harm) -> Wrong {
        let table = inserted_table(self.view, called.call).or_else(|| called.table.clone());
        Wrong {
            shown: called.shown(),
            line: self.line(start),
            harm,
            target: self.key(called),
            table,
        }
    }

    fn replaces(&self, ran: &Ran) -> bool {
        let called = &ran.called;
        let is_whole = called.act == Some(Act::Store) || self.sets_what_was_read(called);
        ran.loses && is_whole && ran.fate == Fate::Passed && self.is_same(called)
    }

    fn gives_the_default_back(&self, ran: &Ran) -> bool {
        let called = &ran.called;
        let is_change = matches!(called.act, Some(Act::Store | Act::Patch)) && !called.is_query();
        let about = things(&self.read.name);
        ran.gives_default && is_change && ran.fate == Fate::Passed && !about.is_empty() && about == things(&called.name)
    }

    fn sets_what_was_read(&self, called: &Called) -> bool {
        let (Some(read), Some(change)) = (&self.read.sql, &called.sql) else {
            return false;
        };
        let (read, change) = (read.to_ascii_lowercase(), change.to_ascii_lowercase());
        let column = read.split_whitespace().nth(1).unwrap_or_default();
        let column = column
            .trim_matches(|letter: char| !letter.is_alphanumeric() && letter != '_')
            .to_string();
        let set = change
            .split_once(" set ")
            .map_or("", |(_, set)| set.split(" where ").next().unwrap_or(set));
        let mut parts = set.split(',').filter_map(|part| part.split('=').next());
        called.act == Some(Act::Patch) && !column.is_empty() && parts.any(|part| part.trim() == column)
    }

    fn of_ran(&self, path: &[Event], at: usize) -> Option<Wrong> {
        let Event::Ran(ran) = &path[at] else { return None };
        self.harm_of(&path[..at], ran)
            .filter(|_| !self.is_in_the_cancelled_transaction(&ran.called))
    }

    fn harm_of(&self, before: &[Event], ran: &Ran) -> Option<Wrong> {
        if self.replaces(ran) || self.gives_the_default_back(ran) {
            return Some(self.wrong(&ran.called, ran.called.call, Harm::Replaced));
        }
        self.is_made_again(before, ran).then(|| {
            let harm = if ran.called.act == Some(Act::Make) {
                Harm::Again
            } else {
                Harm::Replaced
            };
            self.wrong(&ran.called, ran.called.call, harm)
        })
    }

    pub fn wrongs(&self) -> Option<Wrong> {
        let each = self.outcome.paths.iter().flat_map(|path| {
            let ran = (0..path.len()).filter_map(|at| self.of_ran(path, at));
            ran.chain(self.skipped(path)).collect::<Vec<Wrong>>()
        });
        each.min_by_key(|wrong| wrong.line)
    }
}
