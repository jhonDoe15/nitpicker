//! Ported from `keyed/owners/elsewhere/`: whether every place in the program that creates the owner of a map keeps
//! it inside the function that made it. Read from the compiler's trees, in whichever file the places are.
mod calls;
mod creation_sites;
mod local_names;
mod value_paths;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use creation_sites::creations_of;
use local_names::LocalNames;
use std::collections::HashMap;
use std::rc::Rc;
use value_paths::holders_of;

/// `isMadePerOperation`.
pub fn is_made_per_operation(types: &mut Types, owner: At) -> bool {
    let mut makers = vec![owner];
    let mut files: HashMap<Rc<str>, LocalNames> = HashMap::new();
    let mut next = 0;
    while let Some(maker) = makers.get(next).cloned() {
        next += 1;
        let Some(creations) = creations_of(types, &maker) else { return false };
        for creation in creations {
            let Some(holders) = holders_of(&creation, files.entry(Rc::clone(&creation.path)).or_default()) else { return false };
            for holder in holders {
                if !makers.iter().any(|known| known.same(&holder)) {
                    makers.push(holder);
                }
            }
        }
    }
    true
}
