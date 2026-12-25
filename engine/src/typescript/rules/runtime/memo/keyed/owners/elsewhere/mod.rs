//! Ported from `keyed/owners/elsewhere/`: whether every place in the program that creates the owner of a map keeps
//! it inside the function that made it. Read from the compiler's trees, in whichever file the places are.
mod calls;
mod creation_sites;
mod local_names;
mod plain_data;
mod value_paths;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use creation_sites::{Places, places_of};
use local_names::LocalNames;
use std::collections::HashMap;
use std::rc::Rc;
use value_paths::holders_of;

/// `makersOf`: the subclasses of a maker and all that holds what it makes; `None` when one lives on.
fn makers_of(types: &mut Types, maker: &At, files: &mut HashMap<Rc<str>, LocalNames>) -> Option<Vec<At>> {
    let Places { creations, subclasses } = places_of(types, maker)?;
    let mut makers = subclasses;
    for creation in creations {
        makers.extend(holders_of(types, &creation, files)?);
    }
    Some(makers)
}

/// `isMadePerOperation`.
pub fn is_made_per_operation(types: &mut Types, owner: At) -> bool {
    let mut makers = vec![owner];
    let mut files = HashMap::new();
    let mut next = 0;
    while let Some(maker) = makers.get(next).cloned() {
        next += 1;
        let Some(found) = makers_of(types, &maker, &mut files) else {
            return false;
        };
        for each in found {
            if !makers.iter().any(|known| known.same(&each)) {
                makers.push(each);
            }
        }
    }
    true
}
