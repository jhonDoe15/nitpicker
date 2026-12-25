//! A small parser for the regular expression syntax `alike.rs` lets through (#4047), as `shape.rs` reads it: sets
//! of characters, anchors, groups and lookarounds, each with how often it repeats.

/// The ASCII characters a node can match, and whether it can match one beyond ASCII.
#[derive(Clone, Copy, Default)]
pub struct Chars {
    ascii: u128,
    beyond: bool,
}

impl Chars {
    fn of(char: char) -> Chars {
        Chars {
            ascii: 1u128.checked_shl(char as u32).unwrap_or(0),
            beyond: !char.is_ascii(),
        }
    }

    fn range(from: char, to: char) -> Chars {
        (from..=to).map(Chars::of).fold(Chars::default(), Chars::union)
    }

    fn named(names: &str) -> Chars {
        names.chars().map(Chars::of).fold(Chars::default(), Chars::union)
    }

    pub fn union(self, other: Chars) -> Chars {
        Chars {
            ascii: self.ascii | other.ascii,
            beyond: self.beyond || other.beyond,
        }
    }

    fn negated(self) -> Chars {
        Chars {
            ascii: !self.ascii,
            beyond: true,
        }
    }

    pub fn disjoint(self, other: Chars) -> bool {
        self.ascii & other.ascii == 0 && !(self.beyond && other.beyond)
    }
}

pub enum Node {
    Set(Chars),
    Anchor(bool),
    Group(Vec<Vec<Item>>),
    Look,
}

/// A node and how often it repeats: `max` is `None` when unbounded.
pub struct Item {
    pub node: Node,
    pub min: u32,
    pub max: Option<u32>,
}

struct Parser {
    chars: Vec<char>,
    at: usize,
}

impl Parser {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn alternation(&mut self) -> Option<Vec<Vec<Item>>> {
        let mut alternatives = vec![self.sequence()?];
        while self.peek(0) == Some('|') {
            self.at += 1;
            alternatives.push(self.sequence()?);
        }
        Some(alternatives)
    }

    fn sequence(&mut self) -> Option<Vec<Item>> {
        let mut items = Vec::new();
        while let Some(next) = self.peek(0).filter(|next| !matches!(next, '|' | ')')) {
            self.at += 1;
            let node = match next {
                '(' => self.group()?,
                '[' => Node::Set(self.class()?),
                '\\' => Node::Set(self.escape()?),
                '.' => Node::Set(Chars::default().negated()),
                '^' | '$' => Node::Anchor(next == '^'),
                literal => Node::Set(Chars::of(literal)),
            };
            let (min, max) = self.quantifier()?;
            items.push(Item { node, min, max });
        }
        Some(items)
    }

    fn group(&mut self) -> Option<Node> {
        let opening: String = self.chars[self.at..].iter().take(3).collect();
        let look = opening.starts_with("?=")
            || opening.starts_with("?!")
            || opening.starts_with("?<=")
            || opening.starts_with("?<!");
        if opening.starts_with("?:") {
            self.at += 2;
        } else if opening.starts_with("?<") && !look {
            self.at += self.chars[self.at..].iter().position(|char| *char == '>')? + 1;
        } else if look {
            self.at += if opening.starts_with("?<") { 3 } else { 2 };
        }
        let alternatives = self.alternation()?;
        (self.peek(0) == Some(')')).then_some(())?;
        self.at += 1;
        Some(if look { Node::Look } else { Node::Group(alternatives) })
    }

    fn class(&mut self) -> Option<Chars> {
        let negated = self.peek(0) == Some('^');
        self.at += usize::from(negated);
        let mut found = Chars::default();
        while let Some(next) = self.peek(0).filter(|next| *next != ']') {
            self.at += 1;
            let single = if next == '\\' { self.single_escape() } else { Some(next) };
            let ranged = single.filter(|_| self.peek(0) == Some('-') && self.peek(1).is_some_and(|end| end != ']'));
            found = found.union(match (ranged, single) {
                (Some(from), _) => {
                    self.at += 2;
                    let end = self.chars[self.at - 1];
                    Chars::range(from, if end == '\\' { self.single_escape()? } else { end })
                }
                (None, Some(char)) => Chars::of(char),
                (None, None) => self.class_escape()?,
            });
        }
        self.at += 1;
        Some(if negated { found.negated() } else { found })
    }

    /// An escape after its backslash, as the characters it matches.
    fn escape(&mut self) -> Option<Chars> {
        self.single_escape().map(Chars::of).or_else(|| self.class_escape())
    }

    /// An escape that stands for one character, consumed when it does.
    fn single_escape(&mut self) -> Option<char> {
        let next = self.peek(0)?;
        let digits = match next {
            'x' => 2,
            'u' => 4,
            _ => 0,
        };
        let char = match next {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'f' => '\u{c}',
            _ if digits > 0 => {
                let hex: String = self.chars.get(self.at + 1..self.at + 1 + digits)?.iter().collect();
                char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
            }
            _ if next.is_ascii_punctuation() => next,
            _ => return None,
        };
        self.at += 1 + digits;
        Some(char)
    }

    /// `\d \D \w \W` after the backslash, consumed.
    fn class_escape(&mut self) -> Option<Chars> {
        let digit = Chars::range('0', '9');
        let word = digit
            .union(Chars::range('a', 'z'))
            .union(Chars::range('A', 'Z'))
            .union(Chars::named("_"));
        let found = match self.peek(0)? {
            'd' => digit,
            'D' => digit.negated(),
            'w' => word,
            'W' => word.negated(),
            _ => return None,
        };
        self.at += 1;
        Some(found)
    }

    fn quantifier(&mut self) -> Option<(u32, Option<u32>)> {
        let found = match self.peek(0) {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                let close = self.chars[self.at..].iter().position(|char| *char == '}')?;
                let inside: String = self.chars[self.at + 1..self.at + close].iter().collect();
                self.at += close;
                match inside.split_once(',') {
                    Some((low, "")) => (low.parse().ok()?, None),
                    Some((low, high)) => (low.parse().ok()?, Some(high.parse().ok()?)),
                    None => (inside.parse().ok()?, inside.parse().ok()),
                }
            }
            _ => return Some((1, Some(1))),
        };
        self.at += 1;
        // A lazy or possessive quantifier leaves the pattern unparsed, so undecided.
        (!matches!(self.peek(0), Some('?' | '+'))).then_some(found)
    }
}

/// The alternatives of a pattern text in the syntax `alike.rs` allows; `None` when it does not parse.
pub fn parse(text: &str) -> Option<Vec<Vec<Item>>> {
    let mut parser = Parser {
        chars: text.chars().collect(),
        at: 0,
    };
    let top = parser.alternation()?;
    (parser.at == parser.chars.len()).then_some(top)
}
