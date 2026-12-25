use super::Judge;
use crate::rust::rules::failures::as_empty::calls::{Called, Relation};
use crate::rust::rules::failures::in_transaction::runs_on_postgres;
use crate::rust::rules::per_item::queries::behind_locals;
use crate::rust::rules::support::{arguments, callee, declaration};
use crate::wording::words;

const ANSWERS: &[&str] = &["or_else", "unwrap_or_else", "map_err"];

impl Judge<'_, '_> {
    pub fn is_made_under_the_id_asked_for(&self, called: &Called) -> bool {
        if !self.read.name.ends_with("by_id") {
            return false;
        }
        let view = self.view;
        let is_same = self.read.relation(called) == Relation::Same;
        let names_id = |given: &&String| words(given).iter().any(|word| word == "id" || word == "uuid");
        if is_same
            && self
                .read
                .given
                .iter()
                .filter(names_id)
                .any(|given| called.given.contains(given))
        {
            return true;
        }
        let mut fields = behind_locals(view, called.call)
            .into_iter()
            .flat_map(|link| view.below(link))
            .filter(|node| {
                let name = view.field(*node, "field").map_or("", |name| view.text(name));
                view.kind(*node) == "field_initializer" && name == "id"
            });
        fields.any(|field| {
            let value = view.field(field, "value");
            let mut parts = value.into_iter().flat_map(|value| view.below(value));
            parts.any(|part| self.read.given.iter().any(|given| view.text(part) == given))
        })
    }

    fn when_it_fails(&self, call: u32) -> Vec<u32> {
        let view = self.view;
        let mut found = Vec::new();
        let mut at = call;
        while let Some(outer) = view.parent(at) {
            match view.kind(outer) {
                "match_expression" if view.field(outer, "value") == Some(at) => {
                    let arms = view
                        .field(outer, "body")
                        .map(|body| view.children(body).to_vec())
                        .unwrap_or_default();
                    found.extend(arms.into_iter().filter(|arm| {
                        view.field(*arm, "pattern")
                            .is_some_and(|pattern| view.text(pattern).starts_with("Err"))
                    }));
                    return found;
                }
                "let_condition" => {
                    let is_failure = view
                        .field(outer, "pattern")
                        .is_some_and(|one| view.text(one).starts_with("Err"));
                    let side = if is_failure { "consequence" } else { "alternative" };
                    let mut above = std::iter::successors(Some(outer), |at| view.parent(*at));
                    let holder = above.find(|at| view.kind(*at) == "if_expression");
                    found.extend(holder.and_then(|holder| view.field(holder, side)));
                    return found;
                }
                "let_declaration" => {
                    found.extend(view.field(outer, "alternative"));
                    return found;
                }
                "call_expression" if callee(view, outer).is_some_and(|name| ANSWERS.contains(&name)) => {
                    found.extend(arguments(view, outer));
                }
                "block" | "arguments" | "closure_expression" | "function_item" => return found,
                _ => {}
            }
            at = outer;
        }
        found
    }

    pub fn is_answered_by_looking_again(&self, called: &Called) -> bool {
        let read = self.read;
        self.when_it_fails(called.call)
            .into_iter()
            .flat_map(|side| self.calls.inside(side))
            .any(|(_, other)| {
                let is_own = other.name == read.name && other.on == read.on;
                is_own || other.act == read.act && !other.changes_a_store() && other.relation(read) == Relation::Same
            })
    }

    fn transactions_of(&self, called: &Called) -> Vec<u32> {
        let view = self.view;
        let names = view.below(called.call).filter(|node| view.kind(*node) == "identifier");
        let begun = names.filter_map(|node| {
            let holder = declaration(view, node, view.text(node))?;
            let held = |field: &str| view.field(holder, field).map_or("", |inner| view.text(inner));
            if held("type").contains("Transaction") {
                return Some(holder);
            }
            let bare: String = held("value").split_whitespace().collect();
            (bare.contains(".begin()") || bare.contains(".transaction()")).then_some(holder)
        });
        begun.collect()
    }

    pub fn is_in_the_cancelled_transaction(&self, called: &Called) -> bool {
        if !self.read.is_query() {
            return false;
        }
        let read = self.transactions_of(self.read);
        !read.is_empty()
            && self.transactions_of(called).iter().any(|holder| read.contains(holder))
            && runs_on_postgres(self.view)
    }
}
