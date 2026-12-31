//! The regular expression source of a read segment.
use super::super::class::{Class, class_at};
use super::{Part, Source, Tree, regex_escaped};

const NO_TRAVERSAL: &str = "(?!(?:^|/)\\.\\.?(?:$|/))";
const ANY: &str = "[^/]*?";
const ANY_NOT_EMPTY: &str = "[^/]+?";

impl Tree {
    fn is_start(&self, node: usize) -> bool {
        let Some(parent) = self.nodes[node].parent else {
            return true;
        };
        let is_negation = |part: &Part| matches!(part, Part::Node(id) if self.nodes[*id].kind == Some('!'));
        let place = self.nodes[node].place;
        self.is_start(parent) && {
            let before = &self.nodes[parent].parts;
            place <= before.len() && before[..place].iter().all(is_negation)
        }
    }

    fn is_end(&self, node: usize) -> bool {
        let Some(parent) = self.nodes[node].parent else {
            return true;
        };
        self.nodes[parent].kind == Some('!')
            || self.is_end(parent)
                && (self.nodes[node].kind.is_none() || self.nodes[node].place + 1 == self.nodes[parent].parts.len())
    }

    pub(super) fn source(&mut self, node: usize) -> Source {
        match self.nodes[node].kind {
            None => self.run_source(node),
            Some(kind) => self.group_source(node, kind),
        }
    }

    fn run_source(&mut self, node: usize) -> Source {
        let (is_start, is_end) = (self.is_start(node), self.is_end(node));
        let is_alone = is_start && is_end && self.nodes[node].parts.iter().all(|part| matches!(part, Part::Text(_)));
        let mut body = String::new();
        for part in self.nodes[node].parts.clone() {
            let source = match part {
                Part::Text(text) => text_source(&text, is_alone),
                Part::Node(id) => self.source(id),
            };
            self.nodes[node].is_magic |= source.is_magic;
            self.nodes[node].needs_unicode |= source.needs_unicode;
            body += &source.text;
        }
        let read = &self.nodes[node];
        let could_traverse = |from: usize| matches!(body.as_bytes().get(from), Some(b'[' | b'.'));
        let is_guarded = match &read.parts[..] {
            [Part::Text(only)] if is_start && matches!(only.as_str(), "." | "..") => false,
            [Part::Text(_), ..] => {
                is_start
                    && (could_traverse(0)
                        || body.starts_with("\\.") && could_traverse(2)
                        || body.starts_with("\\.\\.") && could_traverse(4))
            }
            _ => false,
        };
        let is_tail = is_end && read.parent.is_some_and(|parent| self.nodes[parent].kind == Some('!'));
        Source {
            text: format!(
                "{}{body}{}",
                if is_guarded { NO_TRAVERSAL } else { "" },
                if is_tail { "(?:$|\\/)" } else { "" }
            ),
            is_magic: read.is_magic,
            needs_unicode: read.needs_unicode,
        }
    }

    fn group_source(&mut self, node: usize, kind: char) -> Source {
        let is_whole = self.is_start(node) && self.is_end(node);
        let mut members = Vec::new();
        for part in self.nodes[node].parts.clone() {
            if let Part::Node(id) = part {
                let source = self.source(id);
                self.nodes[node].needs_unicode |= source.needs_unicode;
                members.push(source.text);
            }
        }
        members.retain(|member| !(is_whole && member.is_empty()));
        let body = members.join("|");
        if is_whole && body.is_empty() && kind != '!' {
            let text = self.text(node);
            let node = &mut self.nodes[node];
            (node.kind, node.is_magic, node.parts) = (None, false, vec![Part::Text(text.clone())]);
            return Source {
                text,
                is_magic: false,
                needs_unicode: false,
            };
        }
        let text = match kind {
            '!' if self.nodes[node].is_empty_group => ANY_NOT_EMPTY.to_string(),
            '!' => format!("(?:(?!(?:{body})){ANY})"),
            '@' => format!("(?:{body})"),
            _ => format!("(?:{body}){kind}"),
        };
        Source {
            text,
            is_magic: self.nodes[node].is_magic,
            needs_unicode: self.nodes[node].needs_unicode,
        }
    }

    /// The glob a node was read from, or would be after its groups were flattened.
    fn text(&self, node: usize) -> String {
        let part = |part: &Part| match part {
            Part::Text(text) => text.clone(),
            Part::Node(id) => self.text(*id),
        };
        let parts: Vec<String> = self.nodes[node].parts.iter().map(part).collect();
        match self.nodes[node].kind {
            None => parts.concat(),
            Some(kind) => format!("{kind}({})", parts.join("|")),
        }
    }
}

fn text_source(glob: &str, is_alone: bool) -> Source {
    let chars: Vec<char> = glob.chars().collect();
    let only_stars = !glob.is_empty() && glob.bytes().all(|byte| byte == b'*');
    let (mut source, mut at, mut in_star) = (String::new(), 0, false);
    let (mut is_magic, mut needs_unicode) = (false, false);
    while let Some(&c) = chars.get(at) {
        at += 1;
        if c == '*' {
            if !in_star {
                source += if is_alone && only_stars { ANY_NOT_EMPTY } else { ANY };
            }
            (in_star, is_magic) = (true, true);
            continue;
        }
        if c == '\\' {
            match chars.get(at) {
                None => source += "\\\\",
                Some(next) => {
                    if "().*{}+?[]^$\\!".contains(*next) {
                        source.push('\\');
                    }
                    source.push(*next);
                    in_star = false;
                    at += 1;
                }
            }
            continue;
        }
        in_star = false;
        let class = if c == '[' { class_at(&chars, at - 1) } else { None };
        if let Some(Class {
            source: class,
            needs_unicode: unicode,
            length,
            is_magic: magic,
        }) = class
        {
            source += &class;
            needs_unicode |= unicode;
            is_magic |= magic;
            at += length - 1;
        } else if c == '?' {
            source += "[^/]";
            is_magic = true;
        } else {
            source += &regex_escaped(c);
        }
    }
    Source {
        text: source,
        is_magic,
        needs_unicode,
    }
}
