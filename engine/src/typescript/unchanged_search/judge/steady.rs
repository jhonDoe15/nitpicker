//! Whether a search gives the same answer on every turn of a loop.
use super::Judge;
use super::loops::Turn;
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, Id, Item, Kind, Role, Symbol};
use crate::typescript::unchanged_search::flow::effects::Effects;
use crate::typescript::unchanged_search::flow::values::Root;
use crate::typescript::unchanged_search::world::calls::{Called, fills};
use std::collections::BTreeSet;

type Read = BTreeSet<(usize, Symbol)>;

fn is_made(root: &Root) -> bool {
    matches!(root, Root::Made(..))
}

impl Judge<'_> {
    /// A quick look at the names in the call: none of them is a variable of the loop itself.
    pub fn may_be_same(&self, call: Id, turn: &Turn) -> bool {
        self.code.within(call).into_iter().all(|id| match self.code.kind(id) {
            Kind::Name(symbol) => self.code.declares(call, *symbol) || !self.is_of_loop(*symbol, turn),
            _ => true,
        })
    }

    fn is_of_loop(&self, symbol: Symbol, turn: &Turn) -> bool {
        let named = &self.code.symbols[symbol];
        self.code.declares(turn.node, symbol)
            && named.role == Role::Variable
            && (!named.assigned.is_empty()
                || named.sources.is_empty()
                || named
                    .sources
                    .iter()
                    .any(|source| !matches!(source.from, From::Value(_))))
    }

    /// A piece of code that gives the same each time while what it reads stays the same.
    fn is_pure(&self, region: Id, effects: &Effects) -> bool {
        let own = |root: &Root| matches!(root, Root::Made(0, made) if self.code.holds(region, *made));
        effects.is_known()
            && !effects.logs
            && !effects.varies
            && effects.writes.iter().all(own)
            && effects
                .assigns
                .iter()
                .all(|(home, symbol)| *home == 0 && self.code.declares(region, *symbol))
    }

    /// An iterator can be gone through only once.
    fn is_used_up(&self, module: usize, symbol: Symbol) -> bool {
        let world = self.world();
        let code = world.module(module);
        let gives_iterator = |id: Id| match world.called(module, id) {
            Called::Method { name, .. } => ["keys", "values", "entries", "matchAll"].contains(&name.as_str()),
            Called::Project { module, function, .. } => world.module(module).function(function).yields,
            _ => false,
        };
        let named = &code.symbols[symbol];
        let made = named.sources.iter().any(|source| match source.from {
            From::Value(id) => source.path.is_empty() && gives_iterator(id),
            _ => false,
        });
        let is_iterator = |name: &str| name.contains("Iterator") || name.ends_with("Generator");
        made || matches!(&named.written, Some(Type::Named(name, _)) if is_iterator(name))
    }

    /// Collects what the code reads from outside itself, also through constants made in the loop.
    fn gathered(&self, region: Id, effects: &Effects, turn: &Turn, read: &mut Read) -> bool {
        if !self.is_pure(region, effects) {
            return false;
        }
        effects.reads.iter().all(|(home, symbol)| {
            if self.is_used_up(*home, *symbol) {
                return false;
            }
            if *home != 0 {
                read.insert((*home, *symbol));
                return true;
            }
            if self.code.declares(region, *symbol) || !read.insert((0, *symbol)) {
                return true;
            }
            if !self.code.declares(turn.node, *symbol) {
                return true;
            }
            let named = &self.code.symbols[*symbol];
            !self.is_of_loop(*symbol, turn)
                && named.sources.iter().all(|source| match source.from {
                    From::Value(value) => self.gathered(value, &self.flow.effects(0, value), turn, read),
                    _ => false,
                })
        })
    }

    /// New objects that the code has put where the search may find them, or handed to code that cannot be read.
    fn given_away(&self, turn: &Turn) -> BTreeSet<Root> {
        let around = self
            .code
            .above(turn.node)
            .filter(|above| matches!(self.code.kind(*above), Kind::Function(_)));
        let outer = around.last().unwrap_or(self.code.root);
        let end = self.code.nodes[turn.node].end;
        let mut found = BTreeSet::new();
        let old = |id: Id| self.flow.value(0, id).top.iter().any(|root| !is_made(root));
        let all = |items: &[Item]| -> BTreeSet<Root> {
            items
                .iter()
                .flat_map(|item| self.flow.value(0, item.value).all())
                .filter(is_made)
                .collect()
        };
        for id in self
            .code
            .within(outer)
            .into_iter()
            .filter(|id| self.code.nodes[*id].start < end)
        {
            match self.code.kind(id) {
                Kind::Assign { target, value, .. } => {
                    if let Kind::Member { object, .. } | Kind::Index { object, .. } = self.code.kind(*target)
                        && old(*object)
                    {
                        found.extend(self.flow.value(0, *value).all().into_iter().filter(is_made));
                    }
                }
                Kind::Call { given, .. } => match self.world().called(0, id) {
                    Called::Method { object, name } => {
                        if fills(&name) && old(object) {
                            found.extend(all(given));
                        }
                    }
                    Called::Global { name, .. } => {
                        if name == "Object.assign" && given.first().is_some_and(|first| old(first.value)) {
                            found.extend(all(given));
                        }
                    }
                    Called::Project { .. } => {
                        let effects = self.flow.effects(0, id);
                        if effects.is_unread || effects.writes.iter().any(|root| !is_made(root)) {
                            found.extend(all(given));
                        }
                    }
                    Called::Class { .. } => {}
                    Called::Parameter(..) | Called::Unread => found.extend(all(given)),
                },
                _ => {}
            }
        }
        found
    }

    /// Nothing that the loop does reaches what the search reads.
    fn leaves_alone(&self, turn: &Turn, search: &Effects, read: &Read) -> bool {
        let mut writes = BTreeSet::new();
        for part in &turn.parts {
            let done = self.flow.effects(0, *part);
            if !done.is_known() || done.assigns.iter().any(|symbol| read.contains(symbol)) {
                return false;
            }
            writes.extend(done.writes);
        }
        let Some(between) = self.between_turns(turn) else {
            return false;
        };
        if between.assigns.iter().any(|symbol| read.contains(symbol)) {
            return false;
        }
        writes.extend(between.writes);
        if writes.is_empty() {
            return true;
        }
        let here = read.iter().filter(|(home, _)| *home == 0);
        let mut reached: BTreeSet<Root> = here
            .flat_map(|(_, symbol)| self.flow.symbol_value(0, *symbol).all())
            .collect();
        let harmless = |root: &Root| match root {
            Root::Made(..) => true,
            Root::Field(..) => {
                let named = search.hands_on_this || reached.contains(&Root::This);
                !named && !search.fields.contains(root)
            }
            _ => false,
        };
        if !writes.iter().all(harmless) {
            return false;
        }
        if writes.iter().any(is_made) {
            reached.extend(self.given_away(turn));
        }
        writes.is_disjoint(&reached)
    }

    pub fn finds_the_same(&self, call: Id, turn: &Turn, effects: &Effects) -> bool {
        let mut read = Read::new();
        self.gathered(call, effects, turn, &mut read) && self.leaves_alone(turn, effects, &read)
    }
}
