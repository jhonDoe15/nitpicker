//! Rules about collection and promise steps that copy for nothing, collection forms with a cheaper equivalent and
//! spreads that copy an accumulator on every step. They all read the ESTree-shaped view.
mod accumulating_spreads;
pub(crate) mod costly_forms;
pub(crate) mod fixes;
pub(crate) mod growing_copies;
mod wasted_steps;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[
    ("no-wasted-collection-step", wasted_steps::no_wasted_collection_step),
    ("no-costly-collection-form", costly_forms::no_costly_collection_form),
    ("no-accumulating-spread", accumulating_spreads::no_accumulating_spread),
];
