//! The calls that wait for a time a constant gives.
use super::constants::{Constants, evaluate};
use crate::java::review::source::{At, Source, Span};

pub struct DelayCall<'a> {
    pub open: At,
    pub timer: String,
    pub name: &'a str,
    pub millis: f64,
}

struct Timer {
    name: String,
    open: At,
    /// The milliseconds of one; none for a scheduler, which is given its unit.
    unit: Option<f64>,
}

fn unit_millis(text: &str) -> Option<f64> {
    Some(match text {
        "NANOSECONDS" => 0.000_001,
        "MICROSECONDS" => 0.001,
        "MILLISECONDS" => 1.0,
        "SECONDS" => 1000.0,
        "MINUTES" => 60_000.0,
        "HOURS" => 3_600_000.0,
        "DAYS" => 86_400_000.0,
        _ => return None,
    })
}

fn timer_at(source: &Source, index: At) -> Option<Timer> {
    let word = source.text(index);
    let follows = |words: &[&str], from: At| (from..).zip(words).all(|(at, word)| source.text(at) == *word);
    let before = source.text(index - 1);
    match word {
        "Thread" if follows(&[".", "sleep", "("], index + 1) => Some(Timer {
            name: "Thread.sleep".into(),
            open: index + 3,
            unit: Some(1.0),
        }),
        "TimeUnit" if source.text(index + 1) == "." && follows(&[".", "sleep", "("], index + 3) => {
            let unit = source.text(index + 2);
            Some(Timer {
                name: format!("TimeUnit.{unit}.sleep"),
                open: index + 5,
                unit: Some(unit_millis(unit)?),
            })
        }
        "delay" if source.kotlin && source.text(index + 1) == "(" && !matches!(before, "." | "fun") => Some(Timer {
            name: word.into(),
            open: index + 1,
            unit: Some(1.0),
        }),
        "schedule" | "scheduleAtFixedRate" | "scheduleWithFixedDelay" | "scheduleAtFixedDelay"
            if source.text(index + 1) == "(" && before != "fun" =>
        {
            Some(Timer {
                name: word.into(),
                open: index + 1,
                unit: None,
            })
        }
        _ => None,
    }
}

pub fn find<'a>(source: &Source<'a>, constants: &Constants) -> Vec<DelayCall<'a>> {
    (0..source.len())
        .filter_map(|index| {
            let timer = timer_at(source, index)?;
            let close = source.partner(timer.open);
            if close < 0 {
                return None;
            }
            let arguments = source.split(Span::new(timer.open + 1, close));
            let (skipped, taken) = if timer.unit.is_some() { (0, 1) } else { (1, usize::MAX) };
            let unit = timer.unit.or_else(|| {
                let tokens = source.slice(Span::new(timer.open, close));
                tokens.iter().find_map(|token| unit_millis(token.text))
            });
            let (name, value) = arguments.iter().skip(skipped).take(taken).find_map(|argument| {
                let name = (argument.from..argument.to)
                    .find(|at| source.is_name(*at) && constants.contains_key(source.text(*at)))?;
                Some((source.text(name), evaluate(source, constants, *argument)?))
            })?;
            Some(DelayCall {
                open: timer.open,
                timer: timer.name,
                name,
                millis: value * unit.unwrap_or(1.0),
            })
        })
        .collect()
}
