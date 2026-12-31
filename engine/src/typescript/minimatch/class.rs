//! The regular expression source of a bracket expression, such as `[a-z]` or `[[:alpha:]]`.

/// A POSIX class: its regular expression source, whether that needs the `u` flag, and whether it is negated.
const POSIX: [(&str, &str, bool, bool); 14] = [
    ("[:alnum:]", "\\p{L}\\p{Nl}\\p{Nd}", true, false),
    ("[:alpha:]", "\\p{L}\\p{Nl}", true, false),
    ("[:ascii:]", "\\x00-\\x7f", false, false),
    ("[:blank:]", "\\p{Zs}\\t", true, false),
    ("[:cntrl:]", "\\p{Cc}", true, false),
    ("[:digit:]", "\\p{Nd}", true, false),
    ("[:graph:]", "\\p{Z}\\p{C}", true, true),
    ("[:lower:]", "\\p{Ll}", true, false),
    ("[:print:]", "\\p{C}", true, false),
    ("[:punct:]", "\\p{P}", true, false),
    ("[:space:]", "\\p{Z}\\t\\r\\n\\v\\f", true, false),
    ("[:upper:]", "\\p{Lu}", true, false),
    ("[:word:]", "\\p{L}\\p{Nl}\\p{Nd}\\p{Pc}", true, false),
    ("[:xdigit:]", "A-Fa-f0-9", false, false),
];
const IMPOSSIBLE: &str = "$.";

pub struct Class {
    pub source: String,
    pub needs_unicode: bool,
    /// How many characters of the glob it takes.
    pub length: usize,
    pub is_magic: bool,
}

fn escaped(c: char) -> String {
    if "[]\\-".contains(c) {
        format!("\\{c}")
    } else {
        c.to_string()
    }
}

fn starts_with(glob: &[char], at: usize, text: &str) -> bool {
    glob.get(at..)
        .is_some_and(|rest| rest.len() >= text.len() && text.chars().zip(rest).all(|(a, b)| a == *b))
}

#[derive(Default)]
struct Ranges {
    held: Vec<String>,
    negated: Vec<&'static str>,
    needs_unicode: bool,
}

/// The class that starts at the bracket at `start`; `None` when nothing closes it, so that the bracket is plain text.
pub fn class_at(glob: &[char], start: usize) -> Option<Class> {
    let impossible = || Class {
        source: IMPOSSIBLE.into(),
        needs_unicode: false,
        length: glob.len() - start,
        is_magic: true,
    };
    let is_negated = matches!(glob.get(start + 1), Some('!' | '^'));
    let first = start + 1 + usize::from(is_negated);
    let (mut at, mut ranges, mut range_start, mut is_escaped) = (first, Ranges::default(), None::<char>, false);
    let end = loop {
        let c = *glob.get(at)?;
        if c == ']' && at > first && !is_escaped {
            break at + 1;
        }
        if c == '\\' && !is_escaped {
            is_escaped = true;
            at += 1;
            continue;
        }
        let posix = POSIX
            .iter()
            .find(|(name, ..)| c == '[' && !is_escaped && starts_with(glob, at, name));
        if let Some((name, source, needs_unicode, is_negative)) = posix {
            if range_start.is_some() {
                return Some(impossible());
            }
            at += name.len();
            if *is_negative {
                ranges.negated.push(source);
            } else {
                ranges.held.push((*source).to_string());
            }
            ranges.needs_unicode |= needs_unicode;
            continue;
        }
        is_escaped = false;
        if let Some(from) = range_start.take() {
            if c > from {
                ranges.held.push(format!("{}-{}", escaped(from), escaped(c)));
            } else if c == from {
                ranges.held.push(escaped(c));
            }
            at += 1;
        } else if starts_with(glob, at + 1, "-]") {
            ranges.held.push(escaped(c) + "\\-");
            at += 2;
        } else if starts_with(glob, at + 1, "-") {
            range_start = Some(c);
            at += 2;
        } else {
            ranges.held.push(escaped(c));
            at += 1;
        }
    };
    if ranges.held.is_empty() && ranges.negated.is_empty() {
        return Some(impossible());
    }
    Some(ranges.class(is_negated, end - start))
}

impl Ranges {
    fn class(&self, is_negated: bool, length: usize) -> Class {
        let class = |source: String, is_magic: bool| Class {
            source,
            needs_unicode: self.needs_unicode && is_magic,
            length,
            is_magic,
        };
        if let ([only], [], false) = (&self.held[..], &self.negated[..], is_negated) {
            let chars: Vec<char> = only.chars().collect();
            if let [c] | ['\\', c] = chars[..] {
                return class(super::part::regex_escaped(c), false);
            }
        }
        let held = format!("[{}{}]", if is_negated { "^" } else { "" }, self.held.concat());
        let negated = format!("[{}{}]", if is_negated { "" } else { "^" }, self.negated.concat());
        let source = match (self.held.is_empty(), self.negated.is_empty()) {
            (false, false) => format!("({held}|{negated})"),
            (false, true) => held,
            _ => negated,
        };
        class(source, true)
    }
}
