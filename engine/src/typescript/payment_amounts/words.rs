use crate::typescript::support::words::words;

const BOUGHT: [&str; 14] = [
    "product",
    "item",
    "cart",
    "order",
    "booking",
    "reservation",
    "course",
    "ticket",
    "plan",
    "package",
    "room",
    "service",
    "sku",
    "variant",
];
const CHOSEN: [&str; 34] = [
    "donation",
    "donations",
    "donate",
    "tip",
    "tips",
    "wallet",
    "topup",
    "deposit",
    "deposits",
    "contribution",
    "contributions",
    "pledge",
    "sponsor",
    "sponsors",
    "sponsorship",
    "sponsorships",
    "coffee",
    "gratuity",
    "fundraiser",
    "fundraisers",
    "fundraising",
    "zakat",
    "tithe",
    "tithes",
    "charity",
    "charities",
    "bid",
    "bids",
    "invest",
    "investing",
    "investor",
    "investors",
    "investment",
    "investments",
];
const CHOSEN_PAIRS: [(&str, &str); 8] = [
    ("gift", "card"),
    ("gift", "cards"),
    ("top", "up"),
    ("add", "funds"),
    ("recharge", ""),
    ("giftcard", ""),
    ("card", "present"),
    ("interac", "present"),
];
const COUNTS: [&str; 24] = [
    "quantity", "qty", "seats", "nights", "count", "credits", "pieces", "units", "guests", "people", "persons", "days",
    "hours", "months", "years", "members", "users", "licenses", "copies", "distance", "miles", "km", "weight",
    "minutes",
];
const ROLES: [&str; 6] = ["admin", "staff", "merchant", "superadmin", "role", "roles"];
const ASKING: [&str; 13] = [
    "require",
    "is",
    "ensure",
    "assert",
    "check",
    "verify",
    "with",
    "only",
    "has",
    "authorize",
    "must",
    "guard",
    "protect",
];
const GATE_ENDS: [&str; 5] = ["only", "procedure", "guard", "middleware", "required"];
const PRICE_SUBJECTS: [&str; 3] = ["price", "amount", "order"];
const HARMLESS: [&str; 37] = [
    "log",
    "info",
    "warn",
    "error",
    "debug",
    "trace",
    "track",
    "capture",
    "record",
    "print",
    "create",
    "insert",
    "save",
    "add",
    "push",
    "set",
    "update",
    "upsert",
    "write",
    "store",
    "send",
    "json",
    "status",
    "redirect",
    "stringify",
    "revalidate",
    "emit",
    "publish",
    "enqueue",
    "notify",
    "sign",
    "fetch",
    "end",
    "render",
    "cookie",
    "format",
    "append",
];

fn singular(word: &str) -> &str {
    word.strip_suffix('s').unwrap_or(word)
}

pub fn names_something_bought(name: &str) -> bool {
    words(name)
        .iter()
        .any(|word| BOUGHT.contains(&word.as_str()) || BOUGHT.contains(&singular(word)))
}

const PARTIES: [&str; 8] = [
    "buyer",
    "seller",
    "sender",
    "payer",
    "recipient",
    "merchant",
    "owner",
    "creator",
];

fn is_address(found: &[String], at: usize) -> bool {
    let next = found.get(at + 1).map(String::as_str);
    let party = at > 0 && PARTIES.contains(&found[at - 1].as_str());
    found[at] == "wallet" && (next == Some("address") || (party && next.is_none()))
}

pub fn lets_the_buyer_choose(text: &str) -> bool {
    let found = words(text);
    if found == ["bid"] {
        return false;
    }
    let mut parts = text.split(|found: char| !found.is_alphanumeric());
    if parts.any(|part| part.eq_ignore_ascii_case("tpv")) {
        return true;
    }
    let single = |(at, word): (usize, &String)| CHOSEN.contains(&word.as_str()) && !is_address(&found, at);
    found.iter().enumerate().any(single)
        || CHOSEN_PAIRS.iter().any(|(first, second)| {
            if second.is_empty() {
                found.iter().any(|word| word == first)
            } else {
                found.windows(2).any(|pair| pair[0] == *first && pair[1] == *second)
            }
        })
}

pub fn writes_an_invoice(path: &str) -> bool {
    words(path)
        .windows(2)
        .any(|pair| matches!(pair[0].as_str(), "invoice" | "invoices") && matches!(pair[1].as_str(), "create" | "new"))
}

pub fn counts_pieces(name: &str) -> bool {
    words(name).last().is_some_and(|word| COUNTS.contains(&word.as_str()))
}

pub fn is_role(name: &str) -> bool {
    words(name).iter().any(|word| ROLES.contains(&word.as_str()))
}

pub fn names_a_permission(name: &str) -> bool {
    words(name)
        .iter()
        .any(|word| matches!(word.as_str(), "permission" | "permissions" | "manage"))
}

pub fn asks_for_a_role(name: &str) -> bool {
    let found = words(name);
    let first = found.first().is_some_and(|word| ASKING.contains(&word.as_str()));
    let last = found.last().is_some_and(|word| GATE_ENDS.contains(&word.as_str()));
    (is_role(name) || names_a_permission(name)) && (first || last)
}

pub fn checks_a_signature(name: &str) -> bool {
    let found = words(name);
    let signed = found.iter().any(|word| word == "signature" || word == "hmac");
    signed
        || matches!(
            name,
            "constructEvent" | "constructEventAsync" | "timingSafeEqual" | "createHmac"
        )
}

pub fn is_about_the_price(name: &str) -> bool {
    words(name)
        .iter()
        .any(|word| PRICE_SUBJECTS.contains(&word.as_str()) || PRICE_SUBJECTS.contains(&singular(word)))
}

const JUDGING: [&str; 6] = ["verify", "check", "validate", "assert", "ensure", "confirm"];

pub fn only_stores_or_answers(name: &str) -> bool {
    let found = words(name);
    let stores = found.first().is_some_and(|word| HARMLESS.contains(&word.as_str()));
    stores && !found.iter().any(|word| JUDGING.contains(&word.as_str()))
}
