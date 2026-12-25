//! `toCharSetSource` of eslint-plugin-regexp: refa's `JS.toLiteral` of one character class, the shortest of the
//! spellings refa tries.
use super::CharSet;
use super::env::{self, Env};
use crate::typescript::rules::regexp::analysis::Flags;

fn hex_escape(code: u32) -> String {
    match code {
        0 => "\\0".to_string(),
        1..16 => format!("\\x0{code:x}"),
        16..256 => format!("\\x{code:x}"),
        256..4096 => format!("\\u0{code:x}"),
        4096..65536 => format!("\\u{code:x}"),
        _ => format!("\\u{{{code:x}}}"),
    }
}

fn control(code: u32) -> Option<&'static str> {
    match code {
        0x0a => Some("\\n"),
        0x0c => Some("\\f"),
        0x09 => Some("\\t"),
        0x0d => Some("\\r"),
        _ => None,
    }
}

fn printed(code: u32, special: &str) -> String {
    if let Some(character) = char::from_u32(code).filter(|character| special.contains(*character)) {
        return format!("\\{character}");
    }
    if let Some(escape) = control(code) {
        return escape.to_string();
    }
    match char::from_u32(code) {
        Some(character) if (32..127).contains(&code) => character.to_string(),
        _ => hex_escape(code),
    }
}

/// A character inside a class.
fn class_char(code: u32) -> String {
    printed(code, "\\]-^")
}

/// A character outside a class.
fn lone_char(code: u32) -> String {
    printed(code, "()[]{}*+?|\\.^$/")
}

fn shorter(one: String, other: String) -> String {
    if one.len() <= other.len() { one } else { other }
}

const ALPHANUMERIC: [(u32, u32); 3] = [(48, 57), (65, 90), (97, 122)];

fn dashed((low, high): (u32, u32)) -> String {
    let within = ALPHANUMERIC.iter().any(|(from, to)| *from <= low && high <= *to);
    match (char::from_u32(low), char::from_u32(high)) {
        (Some(low), Some(high)) if within => format!("{low}-{high}"),
        _ => format!("{}-{}", hex_escape(low), hex_escape(high)),
    }
}

fn range((low, high): (u32, u32)) -> String {
    if low == high {
        return class_char(low);
    }
    if low + 1 == high {
        return class_char(low) + &class_char(high);
    }
    if high - low < 6 {
        return shorter((low..=high).map(class_char).collect(), dashed((low, high)));
    }
    dashed((low, high))
}

fn ranges(set: &CharSet) -> String {
    set.ranges.iter().map(|each| range(*each)).collect()
}

struct Printer {
    env: &'static Env,
}

impl Printer {
    fn plain(&self, set: &CharSet) -> String {
        let listed = ranges(set);
        let Some(folding) = self.env.folding else { return listed };
        let mut covered = self.env.empty.clone();
        let mut folded = String::new();
        for each in &set.ranges {
            if !covered.contains_range(*each) {
                folded += &range(*each);
                covered = covered.union(&folding.with_variants(&CharSet::of(self.env.max, [*each])));
            }
        }
        shorter(listed, folded)
    }

    fn with_classes(&self, set: &CharSet) -> String {
        let env = self.env;
        let mut rest = set.clone();
        let mut classes = String::new();
        for (class, name) in [(&env.space, "\\s"), (&env.word, "\\w"), (&env.digit, "\\d")] {
            if rest.is_superset_of(class) {
                classes += name;
                rest = rest.without(class);
            }
        }
        if classes.is_empty() || rest.ranges.len() > 2 * set.ranges.len() + 2 {
            return self.plain(set);
        }
        shorter(self.plain(set), classes + &self.plain(&rest))
    }

    fn with_dash(&self, set: &CharSet) -> String {
        if set.has(45) && !set.has(46) {
            let rest = set.without(&CharSet::of(set.max, [(45, 45)]));
            return shorter(self.with_classes(set), format!("-{}", self.with_classes(&rest)));
        }
        self.with_classes(set)
    }

    fn inside(&self, set: &CharSet) -> String {
        if set.ranges.len() > 1 && set.has(94) && !set.has(93) {
            let rest = set.without(&CharSet::of(set.max, [(94, 94)]));
            return shorter(self.with_dash(set), self.with_dash(&rest) + "^");
        }
        self.with_dash(set)
    }

    fn print(&self, set: &CharSet, dot_all: bool) -> String {
        let env = self.env;
        if set.is_all() {
            return if dot_all { ".".into() } else { "[^]".into() };
        }
        if set.is_empty() {
            return "[]".into();
        }
        let first = set.ranges[0].0;
        if set.ranges.len() == 1 && set.ranges[0].1 == first {
            return lone_char(first);
        }
        let orbit = env.folding.and_then(|folding| folding.orbit(first));
        if orbit.is_some_and(|orbit| CharSet::of_chars(env.max, orbit.iter().copied()) == *set) {
            return lone_char(first);
        }
        let named: [(&CharSet, &str); 3] = if first == 0 {
            [(&env.non_digit, "\\D"), (&env.non_space, "\\S"), (&env.non_word, "\\W")]
        } else {
            [(&env.digit, "\\d"), (&env.space, "\\s"), (&env.word, "\\w")]
        };
        if let Some((_, name)) = named.iter().find(|(class, _)| class.ranges == set.ranges) {
            return (*name).to_string();
        }
        if first == 0 && !dot_all && env.non_line_terminator.ranges == set.ranges {
            return ".".into();
        }
        let listed = self.inside(set);
        let negated = self.inside(&set.negate());
        if listed.len() <= negated.len() {
            format!("[{listed}]")
        } else {
            format!("[^{negated}]")
        }
    }
}

/// `toCharSetSource(set, flags)`.
pub fn source(set: &CharSet, flags: Flags) -> String {
    Printer {
        env: env::of(flags.unicode || flags.unicode_sets, flags.ignore_case),
    }
    .print(set, flags.dot_all)
}

#[cfg(test)]
mod tests {
    use super::super::CharSet;
    use crate::typescript::rules::regexp::analysis::Flags;

    #[test]
    fn prints_as_refa_does() {
        let flags = Flags::default();
        let set = |ranges: &[(u32, u32)]| CharSet::of(0xffff, ranges.iter().copied());
        assert_eq!(super::source(&set(&[(0x61, 0x61)]), flags), "a");
        assert_eq!(super::source(&set(&[(0x30, 0x39)]), flags), "\\d");
        assert_eq!(super::source(&set(&[(0x61, 0x63)]), flags), "[abc]");
        assert_eq!(super::source(&set(&[(0x61, 0x7a)]), flags), "[a-z]");
        assert_eq!(super::source(&set(&[(0x2d, 0x2d), (0x61, 0x62)]), flags), "[-ab]");
        assert_eq!(super::source(&set(&[(0, 0x60), (0x62, 0xffff)]), flags), "[^a]");
    }
}
