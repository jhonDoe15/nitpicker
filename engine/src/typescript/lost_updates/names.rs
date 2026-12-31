//! What the name of a column or table says about it.

/// A column or table name without case and underscores.
pub fn plain(name: &str) -> String {
    name.chars().filter(|c| *c != '_').collect::<String>().to_lowercase()
}

pub fn same_table(left: &str, right: &str) -> bool {
    let singular = |name: &str| {
        let name = plain(name);
        name.strip_suffix('s').unwrap_or(&name).to_string()
    };
    singular(left) == singular(right)
}

const NUMBERS: [&str; 24] = [
    "balance", "credit", "count", "amount", "total", "stock", "sold", "quantity", "revenue", "point", "score", "view",
    "like", "hit", "usage", "token", "member", "seat", "left", "used", "vote", "coin", "sale", "reserved",
];

/// The name says that the column holds a number.
pub fn is_number(column: &str) -> bool {
    let column = plain(column);
    let more = [
        "request",
        "processed",
        "attempt",
        "review",
        "use",
        "visit",
        "earning",
        "spent",
        "remaining",
        "karma",
    ];
    NUMBERS
        .iter()
        .chain(&more)
        .any(|number| column.ends_with(number) || column.ends_with(&format!("{number}s")))
}

/// The words of a camel case or snake case name.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for c in name.chars() {
        if (c.is_uppercase() || c == '_') && !words.last().is_some_and(String::is_empty) {
            words.push(String::new());
        }
        if c != '_' {
            words.last_mut().expect("word").extend(c.to_lowercase());
        }
    }
    words
}

/// Numbers where adding twice would be wrong, or means nothing.
pub fn is_left_alone(column: &str, shown: &str, table: &str) -> bool {
    let named = plain(column);
    let is_date = [
        "At",
        "_at",
        "Date",
        "_date",
        "Time",
        "Timestamp",
        "Ends",
        "Expiry",
        "Until",
    ]
    .iter()
    .any(|end| column.ends_with(end));
    let words = words(column);
    let ordinals = [
        "position", "step", "level", "streak", "retry", "retries", "turn", "price", "index",
    ];
    let stocked = words.iter().any(|word| word == "stock" || word == "inventory");
    let ordinal = words
        .iter()
        .any(|word| ordinals.contains(&word.as_str()) || ordinals.contains(&word.trim_end_matches('s')))
        && !stocked
        || words.last().is_some_and(|word| word == "question");
    let ordered = named == "order" || named.ends_with("order") || named.contains("sortorder");
    let against_a_person = || {
        let around = format!("{named} {} {}", plain(shown), plain(table));
        ["login", "signin", "otp", "code", "password", "pin", "verif"]
            .iter()
            .any(|word| around.contains(word))
    };
    let attempts = named.contains("attempt") && !against_a_person();
    is_date || ordinal || ordered || attempts || named.contains("version") || named == "best"
}

/// Rows that one worker holds at a time.
pub fn is_queue(table: &str) -> bool {
    let table = plain(table);
    ["job", "queue", "import"].iter().any(|word| table.contains(word))
}

pub fn is_lock(name: &str) -> bool {
    let name = name.to_lowercase();
    let lock = name.contains("lock") && !name.contains("block") && !name.contains("clock") && !name.contains("unlock");
    lock || name.contains("mutex") || name.contains("semaphore") || name == "runexclusive" || name == "acquire"
}
