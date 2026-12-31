//! `UntestedRoundTrip`: two public functions that turn values into each other, which no Java test calls together. The
//! TypeScript side asks the Kotlin tests about the pairs that are left.
mod called;
mod pairs;
#[cfg(test)]
mod tests;

use super::{Main, Row, row};
use pairs::{Function, Shown, pairs_in};
use rayon::prelude::*;
use serde_json::{Value, json};

fn side(function: &Function) -> Value {
    json!({ "name": function.name, "static": function.value.is_static })
}

fn data(pair: &Shown) -> Value {
    json!({
        "owner": pair.owner.as_deref().unwrap_or(""),
        "earlier": pair.earlier.name,
        "later": pair.later.name,
        "inner": side(&pair.inner),
        "outer": side(&pair.outer),
    })
}

/// The pairs of the production files that no test in `tests`, the texts of the Java tests, calls together.
pub fn rows(main: &[Main], tests: &[&str]) -> Vec<Row> {
    let pairs: Vec<(&Main, Shown)> = main
        .par_iter()
        .flat_map_iter(|main| pairs_in(main).into_iter().map(move |pair| (main, pair)))
        .collect();
    if pairs.is_empty() {
        return Vec::new();
    }
    let names: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(_, pair)| (pair.earlier.name.as_str(), pair.later.name.as_str()))
        .collect();
    let tested = called::tested(&names, tests);
    pairs
        .iter()
        .zip(tested)
        .filter(|(_, tested)| !tested)
        .map(|((main, pair), _)| row(main.display, pair.later.line, data(pair)))
        .collect()
}
