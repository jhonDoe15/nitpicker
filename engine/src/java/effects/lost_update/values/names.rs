use crate::java::spotbugs::words;

const UNCOUNTED: &[&str] = &[
    "version",
    "revision",
    "priority",
    "streak",
    "seq",
    "sequence",
    "generation",
    "epoch",
    "retry",
    "expiry",
    "expire",
    "expiration",
    "expires",
    "timestamp",
    "date",
    "deadline",
    "until",
    "cursor",
    "checkpoint",
    "watermark",
    "last",
    "latest",
    "next",
    "offset",
    "depth",
    "sort",
    "price",
];
const UNCOUNTED_AT_THE_END: &[&str] = &[
    "order", "position", "index", "idx", "rank", "step", "stage", "round", "turn", "seat", "question", "page", "at",
    "time", "slot", "place", "no", "id", "phase", "row", "column", "col", "code", "type", "status", "state", "month",
    "year", "nesting", "block", "height",
];
const TRIES: &[&str] = &["attempt", "try", "trie"];
const OF_A_PERSON: &[&str] = &[
    "login",
    "logon",
    "signin",
    "sign",
    "log",
    "otp",
    "code",
    "password",
    "passwd",
    "pin",
    "verification",
    "verify",
    "auth",
    "authentication",
    "mfa",
    "totp",
    "failed",
    "failure",
    "wrong",
    "bad",
    "invalid",
];
const AMOUNTS: &[&str] = &["stock", "inventory"];
const ONE_WRITER: &[&str] = &[
    "job",
    "task",
    "queue",
    "import",
    "migration",
    "outbox",
    "worker",
    "scheduler",
    "checkpoint",
    "cursor",
];
const LOCKS: &[&str] = &[
    "lock",
    "locked",
    "locking",
    "mutex",
    "semaphore",
    "synchronized",
    "exclusive",
];
const NO_LOCK_WHEN_FIRST: &[&str] = &[
    "is", "has", "set", "un", "release", "check", "clear", "remove", "delete",
];
const VERSIONS: &[&str] = &[
    "version",
    "revision",
    "etag",
    "updated",
    "update",
    "modified",
    "modify",
    "changed",
    "timestamp",
    "date",
    "time",
];

fn single(name: &str) -> Vec<String> {
    let shortened = |word: String| match word.strip_suffix('s') {
        Some(short) if word.len() > 3 && !word.ends_with("ss") && !word.ends_with("us") => short.to_string(),
        _ => word,
    };
    words(name).into_iter().map(shortened).collect()
}

fn has(words: &[String], listed: &[&str]) -> bool {
    words.iter().any(|word| listed.contains(&word.as_str()))
}

pub fn counted(name: &str) -> bool {
    let words = single(name);
    let ends = |listed: &[&str]| words.last().is_some_and(|last| listed.contains(&last.as_str()));
    let level = has(&words, &["level"]) && !has(&words, AMOUNTS);
    let tries = has(&words, TRIES) && !has(&words, OF_A_PERSON);
    !(has(&words, UNCOUNTED) || has(&words, &["expire"]) || ends(UNCOUNTED_AT_THE_END) || level || tries)
}

pub fn one_writer(class: &str) -> bool {
    has(&single(class), ONE_WRITER)
}

pub fn lock(name: &str) -> bool {
    let words = words(name);
    let state = words
        .first()
        .is_some_and(|first| NO_LOCK_WHEN_FIRST.contains(&first.as_str()));
    has(&words, LOCKS) && !state
}

pub fn lock_type(name: &str) -> bool {
    has(&words(name), LOCKS)
}

pub fn versions_a_row(column: &str) -> bool {
    has(&words(column), VERSIONS)
}

pub fn slot(table: &str, column: &str) -> String {
    let simple = table.rsplit(['/', '$']).next().unwrap_or(table);
    format!("{}.{}", plain(simple), plain(column))
}

pub fn plain(name: &str) -> String {
    let bare = name
        .trim()
        .trim_matches(['"', '`', '[', ']'])
        .rsplit('.')
        .next()
        .unwrap_or(name);
    bare.trim_matches(['"', '`', '[', ']'])
        .chars()
        .filter(|letter| *letter != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_that_count_something() {
        let counted_names = [
            "balance",
            "stock",
            "failedLogins",
            "otpAttempts",
            "loginAttempts",
            "viewCount",
            "orderCount",
            "stockLevel",
            "failed_attempts",
            "vacationDays",
            "usedSize",
        ];
        counted_names.iter().for_each(|name| assert!(counted(name), "{name}"));
        let others = [
            "version",
            "tokenVersion",
            "sortOrder",
            "position",
            "level",
            "currentStep",
            "retryCount",
            "attempts",
            "expiresAt",
            "price",
            "seq_no",
            "currentPage",
            "lastScannedBlock",
            "nextNumber",
        ];
        others.iter().for_each(|name| assert!(!counted(name), "{name}"));
    }

    #[test]
    fn names_of_locks() {
        ["DistributedLock", "withLock", "tryLock", "RLock", "Lock4j"]
            .iter()
            .for_each(|name| assert!(lock(name), "{name}"));
        ["isLocked", "unlock", "clock", "block", "setLocked", "deadlock"]
            .iter()
            .for_each(|name| assert!(!lock(name), "{name}"));
    }
}
