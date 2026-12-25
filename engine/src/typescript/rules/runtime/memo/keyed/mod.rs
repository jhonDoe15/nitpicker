//! A promise kept per key in a map that outlives the call, which nothing removes when it rejects.
mod failing_values;
mod hits;
mod kept_maps;
mod makers;
use crate::typescript::rules::runtime::lifecycles::close::unwrap_expression;
use crate::typescript::rules::runtime::lifecycles::scopes::{is_function, source_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use failing_values::{Failures, is_failure_handled_apart};
use hits::{AskedMaps, Lookup, is_stored_once_and_served};
use kept_maps::is_kept_map;
use makers::static_method;
use std::cell::RefCell;

pub struct KeyedCaches<'c, 'a, 'v> {
    pub source: &'c str,
    pub scopes: &'c Scopes<'a, 'v>,
    pub types: &'c RefCell<Types>,
    asked: AskedMaps,
}

impl<'c, 'a, 'v> KeyedCaches<'c, 'a, 'v> {
    pub fn new(source: &'c str, scopes: &'c Scopes<'a, 'v>, types: &'c RefCell<Types>) -> Self {
        KeyedCaches { source, scopes, types, asked: AskedMaps::default() }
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
        let map = source_of(self.source, unwrap_expression(receiver));
        let lookup = Lookup { source: self.source, function, map, key: source_of(self.source, unwrap_expression(key)) };
        let kept = is_stored_once_and_served(&lookup, &mut self.asked, call)
            && is_kept_map(self.scopes, call)
            && !is_failure_handled_apart(function, value);
        if !kept {
            return None;
        }
        let mut failures = Failures::new(self.source, self.scopes, self.types, map);
        (failures.holds_promise(value) && failures.can_store_failure(value)).then(|| map.to_string())
    }
}
