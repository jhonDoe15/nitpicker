//! A promise kept per key in a map that outlives the call, which nothing removes when it rejects.
mod failing_values;
mod function_reads;
mod hits;
mod kept_maps;
pub(crate) mod makers;
mod owners;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::runtime::lifecycles::scopes::{is_function, source_of};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::unwrap_expression;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind;
use failing_values::Failures;
use function_reads::{FunctionReads, entry_of};
use hits::Lookup;
use kept_maps::{KnownMaps, found_map, place_of};
use makers::{is_stored_after_return, static_method};
use owners::creations::function_binding;
use owners::elsewhere::is_made_per_operation;
use std::cell::RefCell;
use std::collections::HashMap;

/// The name of the method or the field that a function is the value of.
fn member_name(function: Node<'_>) -> Option<Node<'_>> {
    let member = function
        .parent()
        .filter(|parent| parent.is("MethodDefinition") || parent.is("Property") || parent.is("PropertyDefinition"))?;
    let is_value = member.node("value") == Some(function);
    member
        .node("key")
        .filter(|key| is_value && !member.flag("computed") && key.is("Identifier"))
}

pub struct KeyedCaches<'c, 'a, 'v> {
    pub source: &'c str,
    pub scopes: &'c Scopes<'a, 'v>,
    pub types: &'c RefCell<Types>,
    reads: HashMap<u32, FunctionReads>,
    maps: KnownMaps,
}

impl<'c, 'a, 'v> KeyedCaches<'c, 'a, 'v> {
    pub fn new(source: &'c str, scopes: &'c Scopes<'a, 'v>, types: &'c RefCell<Types>) -> Self {
        KeyedCaches {
            source,
            scopes,
            types,
            reads: HashMap::new(),
            maps: KnownMaps::new(),
        }
    }

    fn is_stored_once_and_served(
        &mut self,
        call: Node<'v>,
        function: Node<'v>,
        (map, key): (Node<'v>, Node<'v>),
    ) -> bool {
        let source = self.source;
        let reads = self
            .reads
            .entry(function.index)
            .or_insert_with(|| FunctionReads::of(source, function));
        Lookup {
            source,
            function,
            entry: entry_of(source, map, key),
            reads,
        }
        .is_stored_once_and_served(call)
    }

    /// `ownerKeeping`: what holds the map, when only this file adds to it and nothing removes its entries.
    fn owner_keeping(&mut self, call: Node<'v>, receiver: Node<'v>) -> Option<Node<'v>> {
        let (source, scopes) = (self.source, self.scopes);
        let place = place_of(scopes, unwrap_expression(receiver))?;
        let found = self
            .maps
            .entry((place.container.index, place.name.clone()))
            .or_insert_with(|| found_map(source, scopes, &place));
        (found.kept && is_stored_after_return(call, place.container, &found.handed_out)).then_some(place.container)
    }

    /// `isShortLivedOwner`: asked last, because it reads the other files of the program.
    fn is_short_lived(&self, container: Node<'v>) -> bool {
        let owner = if container.is("ClassBody") {
            container.parent()
        } else {
            Some(container)
        };
        let Some(name) = owner.and_then(|owner| function_binding(owner).or_else(|| member_name(owner))) else {
            return false;
        };
        let mut types = self.types.borrow_mut();
        let handle = types.handle_at(Some(kind::IDENTIFIER), name.start(), name.end());
        let declared = handle
            .and_then(|handle| At::of(&mut types, &handle))
            .and_then(|name| name.parent());
        let maker = declared.and_then(|declared| declared.child("initializer").or(Some(declared)));
        maker.is_some_and(|maker| is_made_per_operation(&mut types, maker))
    }

    /// `keptFailureOf`: the map a call stores a promise in that keeps a rejection.
    pub fn kept_failure(&mut self, call: Node<'v>) -> Option<String> {
        let (name, receiver) = static_method(call)?;
        let arguments = call.nodes("arguments");
        let (key, value) = (*arguments.first()?, *arguments.get(1)?);
        if name != "set" {
            return None;
        }
        let function = call.ancestors().find(|ancestor| is_function(*ancestor))?;
        if !self.is_stored_once_and_served(call, function, (receiver, key)) {
            return None;
        }
        let owner = self.owner_keeping(call, receiver)?;
        let value_name = name_of(Some(unwrap_expression(value)));
        let handled = |reads: &FunctionReads| value_name.is_some_and(|name| reads.handled_apart.contains(&name));
        if self.reads.get(&function.index).is_some_and(handled) {
            return None;
        }
        let map = source_of(self.source, unwrap_expression(receiver));
        let mut failures = Failures::new(self.source, self.scopes, self.types, map);
        let kept = failures.holds_promise(value) && failures.can_store_failure(value);
        (kept && !self.is_short_lived(owner)).then(|| map.to_string())
    }
}
