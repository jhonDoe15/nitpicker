//! `UninjectableDelay`: a wait on a constant in a method that callers reach but cannot give another delay.
mod calls;
mod constants;

use super::source::{At, Frame, Source, Span};
use super::{Row, row};
use serde_json::json;

const MIN_DELAY_MS: f64 = 500.0;

/// Parts of the names of parameters that can carry a delay, in lower case; a name that ends in `ms` can too.
const OPTIONS: [&str; 20] = [
    "option",
    "opts",
    "config",
    "setting",
    "delay",
    "timeout",
    "interval",
    "wait",
    "duration",
    "param",
    "override",
    "dependenc",
    "deps",
    "context",
    "ctx",
    "env",
    "clock",
    "sleeper",
    "scheduler",
    "executor",
];

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    let constants = constants::read(source);
    if constants.is_empty() {
        return Vec::new();
    }
    calls::find(source, &constants)
        .into_iter()
        .filter(|call| call.millis >= MIN_DELAY_MS)
        .filter_map(|call| {
            let frame = source.frames.iter().find(|frame| frame.body.has(call.open))?;
            let excused = !is_open_to_callers(source, frame)
                || can_carry_delay(source, frame, call.name)
                || is_shadowed(source, Span::new(frame.body.from, call.open), call.name);
            (!excused).then(|| {
                row(
                    display,
                    source.line(call.open),
                    json!({ "name": call.name, "timer": call.timer, "millis": call.millis, "method": frame.name }),
                )
            })
        })
        .collect()
}

/// The words on the line of a name before it, up to where its declaration starts.
fn words_before<'s>(source: &'s Source, index: At) -> impl Iterator<Item = &'s str> + 's {
    let line = source.line(index);
    (0..index)
        .rev()
        .take_while(move |at| !matches!(source.text(*at), ";" | "{" | "}") && source.line(*at) >= line)
        .map(|at| source.text(at))
}

fn is_hiding(word: &str) -> bool {
    matches!(word, "private" | "protected" | "internal")
}

fn is_open_to_callers(source: &Source, frame: &Frame) -> bool {
    let name = frame.open - 1;
    let open = if source.kotlin {
        !words_before(source, name).any(is_hiding)
    } else {
        words_before(source, name).any(|word| word == "public")
    };
    open && frame.name != "main" && !is_in_hidden_type(source, frame.open)
}

fn is_in_hidden_type(source: &Source, at: At) -> bool {
    (0..at)
        .filter(|index| {
            matches!(
                source.text(*index),
                "class" | "object" | "interface" | "enum" | "record"
            ) && source.text(index - 1) != "."
        })
        .any(|index| {
            let body = source.find(index + 1, |text| text == "{").filter(|body| *body < at);
            body.is_some_and(|body| source.partner(body) > at) && words_before(source, index).any(is_hiding)
        })
}

fn can_carry_delay(source: &Source, frame: &Frame, constant: &str) -> bool {
    frame.params.iter().any(|param| {
        let name = param.name.to_lowercase();
        param
            .default
            .is_some_and(|default| source.has_text(default, |text| text == constant))
            || name.ends_with("ms")
            || OPTIONS.iter().any(|option| name.contains(option))
    })
}

fn is_shadowed(source: &Source, before: Span, name: &str) -> bool {
    (before.from..before.to).any(|index| {
        source.text(index) == name
            && (matches!(source.text(index - 1), "val" | "var")
                || (source.is_name(index - 1) && source.text(index + 1) == "="))
    })
}
