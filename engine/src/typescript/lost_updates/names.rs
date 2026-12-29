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
    let more = ["request", "processed", "attempt", "review", "use", "visit", "earning", "spent", "remaining", "karma"];
    NUMBERS.iter().chain(&more).any(|number| column.ends_with(number) || column.ends_with(&format!("{number}s")))
}

/// Numbers where adding twice would be wrong, or means nothing.
pub fn is_left_alone(column: &str, shown: &str, table: &str) -> bool {
    let named = plain(column);
    let is_date = ["At", "_at", "Date", "_date", "Time", "Timestamp"].iter().any(|end| column.ends_with(end));
    let ordinal = ["position", "step", "level", "streak", "retry", "retrie", "turn", "price", "index", "question"]
        .iter()
        .any(|word| named.contains(word));
    let ordered = named == "order" || named.ends_with("order") || named.contains("sortorder");
    let against_a_person = || {
        let around = format!("{named} {} {}", plain(shown), plain(table));
        ["login", "signin", "otp", "code", "password", "pin", "verif"].iter().any(|word| around.contains(word))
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
