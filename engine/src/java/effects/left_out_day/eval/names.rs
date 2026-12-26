use crate::java::spotbugs::words;

const LEFT_OUT: &[&str] = &[
    "exclusive",
    "excl",
    "exclusively",
    "excluded",
    "until",
    "till",
    "next",
    "after",
    "before",
    "following",
    "tomorrow",
    "plus",
];

pub fn left_out(name: &str) -> bool {
    words(name).iter().any(|word| LEFT_OUT.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_ends_that_are_left_out() {
        let names = [
            "toExclusive",
            "nextDay",
            "until",
            "end_exclusive",
            "dayAfterEnd",
            "before",
            "endPlusOne",
        ];
        for name in &names {
            assert!(left_out(name), "{name}");
        }
        for name in &["to", "end", "lastDay", "endDate", "context", "upTo"] {
            assert!(!left_out(name), "{name}");
        }
    }
}
