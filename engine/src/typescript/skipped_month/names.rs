use crate::typescript::support::words::words;

#[derive(Clone, Copy, PartialEq)]
pub enum Said {
    First,
    Hidden,
    Nothing,
}

const BEGINNINGS: [&str; 4] = ["start", "first", "begin", "beginning"];
const MONTHS: [&str; 5] = ["month", "months", "quarter", "year", "yearmonth"];
const PERIODS: [&str; 6] = ["period", "cycle", "billing", "statement", "term", "anchor"];
const ACTS: [&str; 5] = ["billing", "payment", "charge", "run", "renews"];
const WHEN: [&str; 7] = ["next", "date", "at", "on", "until", "ends", "upcoming"];
const EARLIER: [&str; 9] = [
    "last", "previous", "prev", "start", "starts", "from", "begin", "past", "old",
];
const EXPIRES: [&str; 6] = ["expires", "expiry", "expiration", "expire", "expired", "expiring"];
const PLANS: [&str; 14] = [
    "subscription",
    "subscriptions",
    "subscribe",
    "subscriber",
    "plan",
    "plans",
    "premium",
    "membership",
    "memberships",
    "license",
    "licenses",
    "licence",
    "licences",
    "pro",
];

fn has(words: &[String], known: &[&str]) -> bool {
    words.iter().any(|word| known.contains(&word.as_str()))
}

pub fn start(name: &str) -> Said {
    let words = words(name);
    let begins = has(&words, &BEGINNINGS);
    if begins && (has(&words, &MONTHS) || has(&words, &["first"]) && has(&words, &["day"])) {
        return Said::First;
    }
    if has(&words, &MONTHS) || begins && has(&words, &PERIODS) || has(&words, &["day"]) {
        return Said::Hidden;
    }
    Said::Nothing
}

pub fn makes_first(function: &str) -> bool {
    let words = words(function);
    has(&words, &BEGINNINGS) && has(&words, &MONTHS)
}

pub fn is_month_end(function: &str) -> bool {
    let words = words(function);
    has(&words, &["end", "last", "eom", "ending"]) && has(&words, &["month", "months", "monthly", "eom"])
}

pub fn is_due(name: &str) -> bool {
    let words = words(name);
    if has(&words, &EARLIER) || has(&words, &["day", "days", "month", "soon"]) {
        return false;
    }
    let ends = has(&words, &["period"]) && has(&words, &["end", "ends"]);
    let acts = has(&words, &ACTS) && has(&words, &WHEN);
    let next = matches!(words.as_slice(), [next, date] if next == "next" && date == "date");
    ends || acts || next || has(&words, &["due", "renewal", "renew", "renews"])
}

pub fn is_expiry(name: &str) -> bool {
    let words = words(name);
    has(&words, &EXPIRES)
        || has(&words, &["end", "ends"])
            && (words.len() == 1 || has(&words, &["date", "at", "on"]))
            && !has(&words, &["trial", "week", "day"])
}

pub fn is_reach(function: &str) -> bool {
    has(&words(function), &["token", "cookie", "link", "session"])
}

pub fn is_plan(name: &str) -> bool {
    has(&words(name), &PLANS)
}

pub fn is_helper(function: &str) -> bool {
    let words = words(function);
    let verb = words
        .iter()
        .find(|word| *word != "date" && *word != "utc" && *word != "get");
    verb.is_some_and(|verb| ["add", "plus", "sub", "subtract", "minus"].contains(&verb.as_str()))
        && has(
            &words,
            &[
                "month",
                "months",
                "interval",
                "intervals",
                "period",
                "periods",
                "cycle",
                "cycles",
            ],
        )
}

pub fn is_day(name: &str) -> bool {
    has(&words(name), &["day", "dom"])
}

pub fn is_expected(name: &str) -> bool {
    has(
        &words(name),
        &["target", "expected", "wanted", "desired", "intended", "original"],
    )
}
