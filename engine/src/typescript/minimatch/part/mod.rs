//! One path segment of a glob as a tree of `@(a|b)` groups, and the regular expression source it stands for.
mod read;
mod reshape;
mod source;

/// What a segment is compared with: a text, or a regular expression with or without the `u` flag.
#[derive(Debug, PartialEq)]
pub enum Compared {
    Text(String),
    Pattern { source: String, unicode: bool },
}

#[derive(Clone)]
enum Part {
    Text(String),
    Node(usize),
}

struct Node {
    /// `!`, `?`, `+`, `*` or `@` for a group; nothing for a run of text and groups.
    kind: Option<char>,
    parent: Option<usize>,
    /// Where it stood in its parent when it was read; flattening leaves it as it was.
    place: usize,
    parts: Vec<Part>,
    is_empty_group: bool,
    is_magic: bool,
    needs_unicode: bool,
}

struct Tree {
    nodes: Vec<Node>,
    negations: Vec<usize>,
    is_filled: bool,
}

struct Source {
    text: String,
    is_magic: bool,
    needs_unicode: bool,
}

pub fn regex_escaped(c: char) -> String {
    if "-[]{}()*+?.,\\^$|#".contains(c) || crate::typescript::js_regex::characters::is_space(u32::from(c)) {
        format!("\\{c}")
    } else {
        c.to_string()
    }
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// A text without its escapes: `[x]` and `\x` are `x`.
pub fn unescaped(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let bracketed = |at: usize| match chars.get(at..at + 3) {
        Some(['[', c, ']']) if !matches!(c, '/' | '\\') => Some(*c),
        _ => None,
    };
    let (mut plain, mut at) = (Vec::new(), 0);
    while let Some(&c) = chars.get(at) {
        let follows = (c != '\\' && !is_line_end(c)).then(|| bracketed(at + 1)).flatten();
        if let Some(inner) = follows {
            plain.extend([c, inner]);
            at += 4;
        } else if let (0, Some(inner)) = (at, bracketed(0)) {
            plain.push(inner);
            at += 3;
        } else {
            plain.push(c);
            at += 1;
        }
    }
    let (mut text, mut at) = (String::new(), 0);
    while let Some(&c) = plain.get(at) {
        let escaped = plain.get(at + 1).filter(|next| c == '\\' && **next != '/');
        text.push(*escaped.unwrap_or(&c));
        at += 1 + usize::from(escaped.is_some());
    }
    text
}

/// What a segment of a path is compared with for one segment of a glob.
pub fn compared(glob: &str) -> Compared {
    let chars: Vec<char> = glob.chars().collect();
    let mut tree = Tree {
        nodes: Vec::new(),
        negations: Vec::new(),
        is_filled: false,
    };
    let root = tree.add(None, None);
    tree.read_run(&chars, root);
    tree.flatten(root);
    tree.fill_negations();
    let source = tree.source(root);
    if source.is_magic {
        Compared::Pattern {
            source: format!("^{}$", source.text),
            unicode: source.needs_unicode,
        }
    } else {
        Compared::Text(unescaped(&source.text))
    }
}
