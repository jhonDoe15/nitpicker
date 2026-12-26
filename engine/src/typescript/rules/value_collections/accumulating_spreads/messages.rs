//! `accumulating-spread-messages.mts`: the message of each kind of accumulating spread, and the `domain/` variants.
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Reduce,
    ReduceObject,
    ReduceArray,
    LoopObject,
    LoopArray,
}

const LEAD: &str = "Spreading the accumulator copies it on every step, which is quadratic";
const NO_LOOPS: &str =
    "Spreading the accumulator copies it on every step, which is quadratic, and domain/ has no loops";
const ENTRIES: &str = "Object.fromEntries(xs.map((x) => [x.key, x.value]))";
const MERGED: &str = "Object.fromEntries(parts.flatMap((p) => Object.entries(p)))";
const ARRAYS: &str = "xs.flatMap((x) => x.items), map or filter";
const WRAPPED: &str = "map, flatMap or filter and wrap the result once (new Set, new Map)";

fn message(lead: &str, advice: &str) -> String {
    format!("{lead}: {advice}. An exception fits only when the input stays small.")
}

fn domain_object() -> String {
    format!(
        "Object.fromEntries(xs.map((x) => [x.key, x.value] as const)), new Map(xs.map((x) => [x.key, x] as const)) or {MERGED} (drop as const in JavaScript)"
    )
}

pub fn in_domain(path: &str) -> bool {
    static DOMAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|/)features/[^/]+/domain/").expect("pattern"));
    DOMAIN.is_match(&path.replace('\\', "/"))
}

/// `accumulatingSpreadMessageId` resolved to its text, for the file at `path`.
pub fn text_of(kind: Kind, path: &str) -> String {
    if in_domain(path) {
        return match kind {
            Kind::Reduce => message(LEAD, &format!("build it with {WRAPPED}")),
            Kind::ReduceObject => message(LEAD, &format!("use {}", domain_object())),
            Kind::ReduceArray => message(LEAD, &format!("use {ARRAYS}")),
            Kind::LoopObject => message(NO_LOOPS, &format!("use {}", domain_object())),
            Kind::LoopArray => message(NO_LOOPS, &format!("use {ARRAYS}")),
        };
    }
    match kind {
        Kind::Reduce => message(
            LEAD,
            &format!("build it with {WRAPPED}, or fill a const accumulator in a for...of loop"),
        ),
        Kind::ReduceObject => message(
            LEAD,
            &format!("use {ENTRIES} or {MERGED}, or fill a const object in a for...of loop"),
        ),
        Kind::ReduceArray => message(
            LEAD,
            &format!("use {ARRAYS}, or push onto a const array in a for...of loop"),
        ),
        Kind::LoopObject => message(
            LEAD,
            &format!("use {ENTRIES} or {MERGED}, or declare the object const before the loop and set its keys"),
        ),
        Kind::LoopArray => message(
            LEAD,
            &format!("use {ARRAYS}, or declare the array const before the loop and push onto it"),
        ),
    }
}

/// The message of a property that is spread into its own next value.
pub fn property_text(name: &str) -> String {
    format!(
        "Spreading `{name}` into its own next value copies it on every pass, which is quadratic: collect the new \
         entries in a const \
         array or object, and write `{name}` once after the loop. An exception fits only when the input stays small."
    )
}
