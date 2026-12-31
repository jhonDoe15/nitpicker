//! The checks of one method at a time on how a value is guarded before it is used.
mod index_bounds;
mod negative_counts;
mod responses;
mod shifts;
mod wall_clock;

use super::source::{Frame, Source};
use super::{Check, Row, row};
use serde_json::{Value, json};

struct Found {
    line: u32,
    name: String,
    /// What else the message of the check says.
    more: Value,
}

fn found(line: u32, name: &str) -> Found {
    Found {
        line,
        name: name.to_string(),
        more: Value::Null,
    }
}

type Find = fn(&Source, &Frame) -> Vec<Found>;

const CHECKS: [(Check, Find); 6] = [
    (Check::UncheckedResponseBody, responses::unchecked),
    (Check::NanOnlyGuard, responses::nan_only),
    (Check::NegativeCountArgument, negative_counts::find),
    (Check::IndexBoundOffByOne, index_bounds::find),
    (Check::BackoffShiftOverflow, shifts::find),
    (Check::WallClockElapsed, wall_clock::find),
];

pub fn rows(display: &str, source: &Source, wanted: &[Check]) -> Vec<(Check, Row)> {
    CHECKS
        .iter()
        .filter(|(check, _)| wanted.contains(check))
        .flat_map(|(check, find)| {
            source.frames.iter().flat_map(|frame| {
                find(source, frame).into_iter().map(|found| {
                    let mut data = json!({ "name": found.name, "method": frame.name });
                    if let (Value::Object(data), Value::Object(more)) = (&mut data, found.more) {
                        data.extend(more);
                    }
                    (*check, row(display, found.line, data))
                })
            })
        })
        .collect()
}
