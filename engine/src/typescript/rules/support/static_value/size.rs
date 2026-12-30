//! How much a static value may hold. A list, an object or a text built from constants that use the one before twice
//! doubles with every step, and each use copies it, so a value past the range is not worked out.
use super::Js;
use super::calls::unsure;

/// The most a value holds: the bytes of its texts and `PART` for each of its parts.
pub const VALUE_RANGE: usize = 1 << 20;
const PART: usize = 16;

/// What is left of `room` once `value` is in it, `None` when it does not fit.
fn fit(value: &Js, room: usize) -> Option<usize> {
    let room = room.checked_sub(PART)?;
    match value {
        Js::Str(text) | Js::Regex(text) => room.checked_sub(text.len()),
        Js::Array(items) | Js::Set(items) | Js::Iterator(items) => {
            items.iter().try_fold(room, |room, item| fit(item, room))
        }
        Js::Map(entries) => entries
            .iter()
            .try_fold(room, |room, (key, value)| fit(value, fit(key, room)?)),
        Js::Object(fields) => fields
            .iter()
            .try_fold(room, |room, (key, value)| fit(value, room.checked_sub(key.len())?)),
        Js::Undefined | Js::Null | Js::Bool(_) | Js::Num(_) | Js::Function(_) => Some(room),
    }
}

/// The room left for the parts of one value as they are gathered.
pub struct Room(usize);

impl Room {
    pub fn new() -> Room {
        Room(VALUE_RANGE)
    }

    /// Takes the room `value` needs; marked unsure when there is none.
    pub fn take(&mut self, value: &Js) -> Option<()> {
        self.0 = fit(value, self.0).or_else(unsure)?;
        Some(())
    }
}

/// `value`, or none, marked unsure, when it holds more than the range.
pub fn bounded<T>(value: Js, rest: T) -> Option<(Js, T)> {
    Room::new().take(&value)?;
    Some((value, rest))
}
