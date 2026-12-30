//! Whether dependency-cruiser runs a pattern at all: safe-regex refuses a repetition within a repetition and more
//! repetitions than a limit. A pattern this reading is not sure of counts as refused, and the real tool decides.

/// The most repetitions in the pattern of an option, and in one of a rule.
pub const OPTION_REPETITIONS: usize = 25;
pub const RULE_REPETITIONS: usize = 10_000;

/// How deep repetitions nest in the group or alternative read so far, and how many there are.
#[derive(Clone, Copy, Default)]
struct Repeated {
    depth: usize,
    count: usize,
}

/// The length of the quantifier that starts here, 0 for none.
fn quantifier(rest: &str) -> usize {
    let length = match rest.as_bytes().first() {
        Some(b'*' | b'+' | b'?') => 1,
        Some(b'{') => match rest.find('}') {
            Some(end)
                if end > 1
                    && rest.as_bytes()[1].is_ascii_digit()
                    && rest[1..end].bytes().all(|byte| byte.is_ascii_digit() || byte == b',') =>
            {
                end + 1
            }
            _ => 0,
        },
        _ => 0,
    };
    if length > 0 && rest.as_bytes().get(length) == Some(&b'?') {
        length + 1
    } else {
        length
    }
}

/// The length of the character, escape or class that starts here.
fn atom(rest: &str) -> usize {
    if rest.starts_with('\\') {
        return 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
    }
    if !rest.starts_with('[') {
        return rest.chars().next().map_or(0, char::len_utf8);
    }
    let mut at = 1;
    while at < rest.len() && !rest[at..].starts_with(']') {
        at += if rest[at..].starts_with('[') {
            1
        } else {
            atom(&rest[at..])
        };
    }
    (at + 1).min(rest.len())
}

fn group_start(rest: &str) -> usize {
    ["(?:", "(?=", "(?!", "(?<=", "(?<!"]
        .into_iter()
        .find(|start| rest.starts_with(start))
        .map_or(1, str::len)
}

/// Whether safe-regex lets the pattern through, with at most `limit` repetitions.
pub fn is_accepted(pattern: &str, limit: usize) -> bool {
    let mut open: Vec<Repeated> = Vec::new();
    let mut current = Repeated::default();
    let mut at = 0;
    while at < pattern.len() {
        let rest = &pattern[at..];
        let mut inner = 0;
        if rest.starts_with('(') {
            open.push(current);
            current = Repeated::default();
            at += group_start(rest);
            continue;
        }
        if rest.starts_with(')') {
            let Some(outer) = open.pop() else { return false };
            inner = current.depth;
            current = Repeated {
                depth: outer.depth.max(current.depth),
                count: outer.count + current.count,
            };
            at += 1;
        } else {
            at += atom(rest);
        }
        let repeat = quantifier(&pattern[at..]);
        if repeat > 0 {
            current.count += 1;
            current.depth = current.depth.max(inner + 1);
            at += repeat;
        }
    }
    open.is_empty() && current.depth <= 1 && current.count <= limit
}

#[cfg(test)]
mod tests {
    use super::{OPTION_REPETITIONS, RULE_REPETITIONS, is_accepted};

    #[test]
    fn a_repetition_within_a_repetition_is_refused() {
        for (pattern, accepted) in [
            ("^(?:src|lib)/[^/]*/x.*$", true),
            ("(?:a+)+", false),
            ("(?:a?b)*", false),
            ("(?:ab)*c+", true),
            ("(?:a{2,3})?", false),
            ("[a*]+", true),
            ("[\\]*]+", true),
            ("\\*+", true),
            ("a{b", true),
            ("(a", false),
            ("a)", false),
        ] {
            assert_eq!(is_accepted(pattern, OPTION_REPETITIONS), accepted, "{pattern}");
        }
    }

    #[test]
    fn an_option_takes_fewer_repetitions_than_a_rule() {
        let long = vec!["^a/[^/]*/"; 26].join("|");
        assert!(!is_accepted(&long, OPTION_REPETITIONS));
        assert!(is_accepted(&long, RULE_REPETITIONS));
    }
}
