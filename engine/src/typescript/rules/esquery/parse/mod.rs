//! esquery 1.7.0's selector grammar, as its PEG parser reads it: ordered choices that backtrack, so a selector parses
//! to the same tree, or fails, as it does in oxlint.
use super::{AttrOp, Op, Sel};

mod literals;

/// The selector, `Some(None)` for one of spaces alone, which esquery parses to no selector; `None` when it does not
/// parse.
pub fn parse(text: &str) -> Option<Option<Sel>> {
    let mut parser = Parser {
        chars: text.chars().collect(),
        at: 0,
    };
    parser.spaces();
    let Some(mut list) = parser.selectors() else {
        return (parser.at == parser.chars.len()).then_some(None);
    };
    parser.spaces();
    (parser.at == parser.chars.len()).then(|| {
        Some(if list.len() == 1 {
            list.remove(0)
        } else {
            Sel::Matches(list)
        })
    })
}

pub(super) struct Parser {
    chars: Vec<char>,
    at: usize,
}

const NAME_STOPS: [char; 15] = [
    ' ', '[', ']', ',', '(', ')', ':', '#', '!', '=', '>', '<', '~', '+', '.',
];

impl Parser {
    pub(super) fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    pub(super) fn eat(&mut self, text: &str) -> bool {
        let wanted: Vec<char> = text.chars().collect();
        if self.chars.get(self.at..self.at + wanted.len()) == Some(&wanted[..]) {
            self.at += wanted.len();
            return true;
        }
        false
    }

    fn spaces(&mut self) {
        while self.peek() == Some(' ') {
            self.at += 1;
        }
    }

    pub(super) fn backtrack<T>(&mut self, rule: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let start = self.at;
        let found = rule(self);
        if found.is_none() {
            self.at = start;
        }
        found
    }

    pub(super) fn name(&mut self) -> Option<String> {
        let start = self.at;
        while self.peek().is_some_and(|c| !NAME_STOPS.contains(&c)) {
            self.at += 1;
        }
        (self.at > start).then(|| self.chars[start..self.at].iter().collect())
    }

    fn binary_op(&mut self) -> Option<Op> {
        for (token, op) in [('>', Op::Child), ('~', Op::Sibling), ('+', Op::Adjacent)] {
            let found = self.backtrack(|parser| {
                parser.spaces();
                if parser.peek() != Some(token) {
                    return None;
                }
                parser.at += 1;
                parser.spaces();
                Some(op)
            });
            if found.is_some() {
                return found;
            }
        }
        self.backtrack(|parser| {
            parser.eat(" ").then(|| parser.spaces())?;
            Some(Op::Descendant)
        })
    }

    fn list_of(&mut self, item: fn(&mut Self) -> Option<Sel>) -> Option<Vec<Sel>> {
        let mut found = vec![item(self)?];
        while let Some(next) = self.backtrack(|parser| {
            parser.spaces();
            parser.eat(",").then_some(())?;
            parser.spaces();
            item(parser)
        }) {
            found.push(next);
        }
        Some(found)
    }

    fn selectors(&mut self) -> Option<Vec<Sel>> {
        self.list_of(Self::selector)
    }

    fn has_selector(&mut self) -> Option<Sel> {
        self.backtrack(|parser| {
            let op = parser.binary_op();
            let right = parser.selector()?;
            Some(match op {
                None => right,
                Some(op) => Sel::Binary {
                    op,
                    left: Box::new((Sel::ExactNode, false)),
                    right: Box::new((right, false)),
                },
            })
        })
    }

    fn selector(&mut self) -> Option<Sel> {
        let mut memo = self.sequence()?;
        while let Some((op, next)) = self.backtrack(|parser| Some((parser.binary_op()?, parser.sequence()?))) {
            memo = (
                Sel::Binary {
                    op,
                    left: Box::new(memo),
                    right: Box::new(next),
                },
                false,
            );
        }
        Some(memo.0)
    }

    fn sequence(&mut self) -> Option<(Sel, bool)> {
        self.backtrack(|parser| {
            let subject = parser.eat("!");
            let mut atoms = Vec::new();
            while let Some(atom) = parser.backtrack(Self::atom) {
                atoms.push(atom);
            }
            let sel = match atoms.len() {
                0 => return None,
                1 => atoms.remove(0),
                _ => Sel::Compound(atoms),
            };
            Some((sel, subject))
        })
    }

    fn atom(&mut self) -> Option<Sel> {
        if self.eat("*") {
            return Some(Sel::Wildcard);
        }
        let rules: [fn(&mut Self) -> Option<Sel>; 6] = [
            Self::identifier,
            Self::attribute,
            Self::field,
            Self::wrapped,
            Self::child_index,
            Self::class,
        ];
        rules.into_iter().find_map(|rule| self.backtrack(rule))
    }

    fn identifier(&mut self) -> Option<Sel> {
        self.eat("#");
        self.name().map(Sel::Identifier)
    }

    fn attribute(&mut self) -> Option<Sel> {
        self.eat("[").then_some(())?;
        self.spaces();
        let found = self.attribute_value()?;
        self.spaces();
        self.eat("]").then_some(found)
    }

    fn attribute_name(&mut self) -> Option<String> {
        let mut name = self.name()?;
        while let Some(part) = self.backtrack(|parser| {
            parser.eat(".").then_some(())?;
            parser.name()
        }) {
            name.push('.');
            name.push_str(&part);
        }
        Some(name)
    }

    fn attribute_value(&mut self) -> Option<Sel> {
        let typed = self.backtrack(|parser| {
            let name = parser.attribute_name()?;
            parser.spaces();
            let op = if parser.eat("!=") {
                AttrOp::NotEqual
            } else if parser.eat("=") {
                AttrOp::Equal
            } else {
                return None;
            };
            parser.spaces();
            let value = parser
                .backtrack(Self::type_value)
                .or_else(|| parser.backtrack(Self::regex))?;
            Some(Sel::Attribute {
                name,
                op: Some(op),
                value: Some(value),
            })
        });
        typed
            .or_else(|| {
                self.backtrack(|parser| {
                    let name = parser.attribute_name()?;
                    parser.spaces();
                    let op = parser.compare_op()?;
                    parser.spaces();
                    let value = [Self::string, Self::number, Self::path]
                        .into_iter()
                        .find_map(|rule| parser.backtrack(rule))?;
                    Some(Sel::Attribute {
                        name,
                        op: Some(op),
                        value: Some(value),
                    })
                })
            })
            .or_else(|| {
                self.backtrack(|parser| {
                    Some(Sel::Attribute {
                        name: parser.attribute_name()?,
                        op: None,
                        value: None,
                    })
                })
            })
    }

    fn compare_op(&mut self) -> Option<AttrOp> {
        let ops = [
            ("!=", AttrOp::NotEqual),
            (">=", AttrOp::AtLeast),
            ("<=", AttrOp::AtMost),
            ("=", AttrOp::Equal),
        ];
        if let Some((_, op)) = ops.into_iter().find(|(token, _)| self.eat(token)) {
            return Some(op);
        }
        if self.eat(">") {
            return Some(AttrOp::Above);
        }
        self.eat("<").then_some(AttrOp::Below)
    }

    fn field(&mut self) -> Option<Sel> {
        self.eat(".").then_some(())?;
        self.attribute_name().map(Sel::Field)
    }

    fn wrapped(&mut self) -> Option<Sel> {
        for (token, make) in [
            (":not(", Sel::Not as fn(Vec<Sel>) -> Sel),
            (":matches(", Sel::Matches),
            (":is(", Sel::Matches),
        ] {
            if let Some(found) = self.backtrack(|parser| parser.inside(token, Self::selectors).map(make)) {
                return Some(found);
            }
        }
        self.backtrack(|parser| {
            parser
                .inside(":has(", |inner| inner.list_of(Self::has_selector))
                .map(Sel::Has)
        })
    }

    fn inside(&mut self, token: &str, list: impl FnOnce(&mut Self) -> Option<Vec<Sel>>) -> Option<Vec<Sel>> {
        self.eat(token).then_some(())?;
        self.spaces();
        let found = list(self)?;
        self.spaces();
        self.eat(")").then_some(found)
    }

    fn child_index(&mut self) -> Option<Sel> {
        if self.eat(":first-child") {
            return Some(Sel::Nth { index: 1, last: false });
        }
        if self.eat(":last-child") {
            return Some(Sel::Nth { index: 1, last: true });
        }
        for (token, last) in [(":nth-child(", false), (":nth-last-child(", true)] {
            let found = self.backtrack(|parser| {
                parser.eat(token).then_some(())?;
                parser.spaces();
                let start = parser.at;
                while parser.peek().is_some_and(|c| c.is_ascii_digit()) {
                    parser.at += 1;
                }
                let digits: String = parser.chars[start..parser.at].iter().collect();
                parser.spaces();
                let index = digits.parse::<f64>().ok()?;
                parser.eat(")").then_some(Sel::Nth {
                    index: index as i64,
                    last,
                })
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn class(&mut self) -> Option<Sel> {
        self.eat(":").then_some(())?;
        self.name().map(Sel::Class)
    }
}
