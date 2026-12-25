use crate::typescript::support::words;

fn words(name: &str) -> Vec<String> {
    if name.chars().any(|character| character.is_ascii_lowercase()) {
        words::words(name)
    } else {
        words::words(&name.to_ascii_lowercase())
    }
}

const MONEY: [&str; 38] = [
    "price", "prices", "fare", "subtotal", "salary", "dollar", "dollars", "euro", "euros", "rupee", "rupees", "naira",
    "usd", "eur", "gbp", "inr", "cad", "aud", "chf", "cny", "jpy", "ngn", "ghs", "kes", "zar", "brl", "mxn", "sgd",
    "hkd", "nzd", "sek", "nok", "dkk", "pln", "aed", "sar", "egp", "idr",
];
const GENERAL: [&str; 12] = [
    "amount", "amounts", "total", "totals", "cost", "costs", "fee", "fees", "value", "balance", "sum", "due",
];
const SOFT: [&str; 4] = ["pounds", "rand", "won", "real"];
const PERCENT: [&str; 13] = [
    "rate",
    "percent",
    "percentage",
    "pct",
    "share",
    "progress",
    "change",
    "impact",
    "ratio",
    "margin",
    "yield",
    "slippage",
    "percentile",
];
const PERIODS: [&str; 9] = [
    "hourly", "daily", "nightly", "weekly", "monthly", "flat", "shipping", "day", "hour",
];
const SMALL: [&str; 12] = [
    "kwh", "kilowatt", "token", "tokens", "call", "avg", "average", "coin", "eth", "btc", "crypto", "stock",
];
const ELSE: [&str; 7] = [
    "semitone",
    "semitones",
    "interval",
    "detune",
    "limit",
    "ceiling",
    "threshold",
];
const CENTS: [&str; 9] = [
    "cents", "cent", "paise", "paisa", "kobo", "pence", "centavos", "centimes", "pesewas",
];
const COUNTS: [&str; 10] = [
    "credits", "quantity", "qty", "count", "seats", "tickets", "units", "nights", "items", "people",
];
const OWNERS: [&str; 10] = [
    "order", "cart", "invoice", "payment", "checkout", "booking", "product", "plan", "purchase", "basket",
];
const SERVICES: [&str; 5] = ["stripe", "razorpay", "paystack", "adyen", "klarna"];
const PAID: [&str; 7] = [
    "amount_total",
    "amount_received",
    "amount_paid",
    "amount_due",
    "amount_subtotal",
    "amount_captured",
    "amount_refunded",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Money,
    Plain,
    Soft,
    Percent,
    Small,
    Else,
    Cents,
    Count,
    Unknown,
}

fn any(words: &[String], known: &[&str]) -> bool {
    words.iter().any(|word| known.contains(&word.as_str()))
}

fn cents_at(words: &[String]) -> Option<usize> {
    let unit = |word: &str| matches!(word, "unit" | "units");
    let minor_units = words.windows(2).position(|pair| pair[0] == "minor" && unit(&pair[1]));
    words
        .iter()
        .position(|word| CENTS.contains(&word.as_str()))
        .or(minor_units)
}

pub fn kind(name: &str) -> Kind {
    let words = words(name);
    let priced_rate = words
        .windows(2)
        .any(|pair| PERIODS.contains(&pair[0].as_str()) && pair[1] == "rate");
    if priced_rate {
        Kind::Money
    } else if any(&words, &SMALL) {
        Kind::Small
    } else if any(&words, &ELSE) {
        Kind::Else
    } else if any(&words, &PERCENT) {
        Kind::Percent
    } else if cents_at(&words).is_some() {
        Kind::Cents
    } else if words.last().is_some_and(|last| COUNTS.contains(&last.as_str())) {
        Kind::Count
    } else if any(&words, &MONEY) {
        Kind::Money
    } else if any(&words, &GENERAL) {
        Kind::Plain
    } else if any(&words, &SOFT) {
        Kind::Soft
    } else {
        Kind::Unknown
    }
}

pub fn is_priced(name: &str) -> bool {
    matches!(kind(name), Kind::Money | Kind::Plain)
}

pub fn is_owner(name: &str) -> bool {
    any(&words(name), &OWNERS)
}

pub fn says_cents(name: &str) -> bool {
    let words = words(name);
    let for_service = words.windows(2).any(|pair| matches!(pair[0].as_str(), "for" | "to"))
        && (any(&words, &SERVICES) || words.ends_with(&["square".to_string()]));
    let other = any(&words, &SMALL) || any(&words, &ELSE) || any(&words, &PERCENT);
    let cents = cents_at(&words);
    let from = words.iter().position(|word| word == "from");
    let out_of_cents = from.is_some_and(|from| cents.is_some_and(|at| from < at));
    !other && !out_of_cents && (cents.is_some() || for_service)
}

pub fn is_paid(name: &str) -> bool {
    PAID.contains(&name) || cents_at(&words(name)).is_some()
}
