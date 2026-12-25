//! The conditions a pair of the table can name for a part of its slower form, each answered from what the file and
//! the compiler show.
mod callbacks;
mod library;
mod lists;
mod objects;
mod texts;
mod values;

use super::Facts;
use super::compiled::Entry;
use super::silence::Reader;
use crate::custom::typescript::pattern::Env;
use crate::typescript::rules::support::view::Node;
pub use callbacks::{Callback, callback_of, declared_function, result_of};
pub use library::is_map_or_set;
pub use lists::is_array;
pub use objects::{has_getter, is_field, is_plain_object, is_promised_field};
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Condition {
    /// A real array by its type, not a tuple.
    Array,
    /// The library's `Map`, `Set` or their read-only views.
    MapOrSet,
    Set,
    /// An object whose own keys are all listed by `Object.keys`: no class, function, list or library type.
    PlainObject,
    /// A string by its type.
    String,
    /// A string by its type, or a missing one where `?.` asks first.
    Text,
    /// A text that is not short by its name, its value or a cut before.
    CanBeLong,
    /// A separator with a line break in it.
    LineBreak,
    /// No holes: no element type with `undefined`, and nothing in the file that makes a hole in it or in a field of
    /// its name.
    Dense,
    /// Not a list written out in the code.
    NotShort,
    /// A callback without effects that cannot throw, so it may run fewer times and in another order.
    Silent,
    /// A callback without effects, though it can throw.
    Quiet,
    /// A value worked out without effects, though that can throw.
    EffectFree,
    /// A value worked out without effects that cannot throw and does not depend on the element.
    Fixed,
    /// A callback that takes the element alone, not its index or the list.
    ElementOnly,
    /// A callback that reads the element at most once.
    ReadsOnce,
    /// A callback that is no type guard.
    NoNarrowing,
    NotNan,
    /// A value that is never `undefined`, unless `$LIST` is dense, where that makes no difference.
    NotUndefined,
}

fn is_met<'a>(facts: Facts<'a>, condition: Condition, whole: Node<'a>, part: Node<'a>, list: Option<Node<'a>>) -> bool {
    match condition {
        Condition::Array => is_array(facts, part),
        Condition::MapOrSet => is_map_or_set(facts, part),
        Condition::Set => library::is_set(facts, part),
        Condition::PlainObject => is_plain_object(facts, part),
        Condition::String => values::is_string(facts, part),
        Condition::Text => values::is_text(facts, part),
        Condition::CanBeLong => texts::can_be_long(facts, part),
        Condition::LineBreak => texts::has_line_break(facts, part),
        Condition::Dense => lists::is_dense(facts, part),
        Condition::NotShort => !lists::is_written_out(facts, part),
        Condition::Silent => Reader::strict(facts).is_silent_callback(part),
        Condition::Quiet => Reader::may_throw(facts).is_silent_callback(part),
        Condition::EffectFree => Reader::may_throw(facts).reads(part),
        Condition::Fixed => !values::names_from(facts, part, whole) && Reader::strict(facts).reads(part),
        Condition::ElementOnly => callbacks::takes_element_only(facts, part),
        Condition::ReadsOnce => callbacks::reads_once(facts, part),
        Condition::NoNarrowing => callbacks::is_no_guard(facts, part),
        Condition::NotNan => values::is_never_nan(facts, part),
        Condition::NotUndefined => values::is_never_undefined(facts, part, list),
    }
}

/// Whether every condition of the pair holds for the parts the holes took.
pub fn hold<'a>(facts: Facts<'a>, entry: &Entry, node: Node<'a>, env: &Env) -> bool {
    let part = |hole: &str| {
        env.iter()
            .find(|(name, _)| hole.trim_start_matches('$') == *name)
            .and_then(|(_, nodes)| nodes.first())
            .map(|index| node.view.at(*index))
    };
    let list = part("LIST");
    let met = entry.pair.conditions.iter().all(|(hole, conditions)| {
        part(hole).is_some_and(|part| conditions.iter().all(|condition| is_met(facts, *condition, node, part, list)))
    });
    met && entry.needs.iter().all(|(owner, method)| library::declares(facts, node, owner, method, &part))
}
