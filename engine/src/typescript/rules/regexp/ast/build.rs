//! The regexpp tree of a pattern from oxc's parse of it. oxc counts bytes and gives a character class with set
//! operations as one flat list; regexpp counts UTF-16 code units and nests the operations to the left.
use super::{Id, Kind, Look, Node, Pattern, SetKind};
use oxc_allocator::Allocator;
use oxc_regular_expression::ast::{
    BoundaryAssertionKind, CharacterClass, CharacterClassContents, CharacterClassContentsKind,
    CharacterClassEscapeKind, Disjunction, LookAroundAssertionKind, Term,
};
use oxc_regular_expression::{LiteralParser, Options};
use oxc_span::Span;

/// `new RegExpParser().parsePattern(source, 0, source.length, { unicode, unicodeSets })`, `None` where it throws.
pub fn parse(source: &str, unicode: bool, unicode_sets: bool) -> Option<Pattern> {
    if unicode && unicode_sets {
        return None;
    }
    let units: Vec<u16> = source.encode_utf16().collect();
    let mut tree = Tree {
        nodes: Vec::new(),
        offsets: utf16_offsets(source),
        unicode_sets,
    };
    if source.is_empty() {
        let pattern = tree.push(Node::new(Kind::Pattern, 0, 0), None);
        tree.push(Node::new(Kind::Alternative, 0, 0), Some(pattern));
    } else {
        let allocator = Allocator::default();
        let flags = if unicode_sets {
            "v"
        } else if unicode {
            "u"
        } else {
            ""
        };
        let parsed = LiteralParser::new(&allocator, source, Some(flags), Options::default())
            .parse()
            .ok()?;
        let pattern = tree.push(Node::new(Kind::Pattern, 0, units.len() as u32), None);
        tree.disjunction(&parsed.body, pattern)?;
    }
    let mut pattern = Pattern {
        nodes: tree.nodes,
        units,
    };
    super::groups::resolve(&mut pattern)?;
    Some(pattern)
}

/// For each byte offset of `source` that starts a character, and its end, the UTF-16 offset.
fn utf16_offsets(source: &str) -> Vec<u32> {
    let mut offsets = vec![0; source.len() + 1];
    let mut unit = 0;
    for (at, character) in source.char_indices() {
        offsets[at] = unit;
        unit += character.len_utf16() as u32;
    }
    offsets[source.len()] = unit;
    offsets
}

struct Tree {
    nodes: Vec<Node>,
    offsets: Vec<u32>,
    unicode_sets: bool,
}

impl Tree {
    fn push(&mut self, mut node: Node, parent: Option<Id>) -> Id {
        let id = self.nodes.len();
        node.parent = parent;
        self.nodes.push(node);
        if let Some(parent) = parent {
            self.nodes[parent].children.push(id);
        }
        id
    }

    fn node(&mut self, kind: Kind, span: Span, parent: Id) -> Id {
        let node = Node::new(kind, self.offsets[span.start as usize], self.offsets[span.end as usize]);
        self.push(node, Some(parent))
    }

    fn disjunction(&mut self, disjunction: &Disjunction, parent: Id) -> Option<()> {
        for alternative in &disjunction.body {
            let at = self.node(Kind::Alternative, alternative.span, parent);
            for term in &alternative.body {
                self.term(term, at)?;
            }
            let children = self.nodes[at].children.clone();
            if let (Some(first), Some(last)) = (children.first(), children.last()) {
                self.nodes[at].start = self.nodes[*first].start;
                self.nodes[at].end = self.nodes[*last].end;
            }
        }
        Some(())
    }

    fn term(&mut self, term: &Term, parent: Id) -> Option<Id> {
        Some(match term {
            Term::BoundaryAssertion(assertion) => {
                let (look, negate) = match assertion.kind {
                    BoundaryAssertionKind::Start => (Look::Start, false),
                    BoundaryAssertionKind::End => (Look::End, false),
                    BoundaryAssertionKind::Boundary => (Look::Word, false),
                    BoundaryAssertionKind::NegativeBoundary => (Look::Word, true),
                    _ => return None,
                };
                let at = self.node(Kind::Assertion(look), assertion.span, parent);
                self.nodes[at].negate = negate;
                at
            }
            Term::LookAroundAssertion(assertion) => {
                let (look, negate) = match assertion.kind {
                    LookAroundAssertionKind::Lookahead => (Look::Lookahead, false),
                    LookAroundAssertionKind::NegativeLookahead => (Look::Lookahead, true),
                    LookAroundAssertionKind::Lookbehind => (Look::Lookbehind, false),
                    LookAroundAssertionKind::NegativeLookbehind => (Look::Lookbehind, true),
                };
                let at = self.node(Kind::Assertion(look), assertion.span, parent);
                self.nodes[at].negate = negate;
                self.disjunction(&assertion.body, at)?;
                at
            }
            Term::Quantifier(quantifier) => {
                let at = self.node(Kind::Quantifier, quantifier.span, parent);
                let element = self.term(&quantifier.body, at)?;
                let node = &mut self.nodes[at];
                node.min = quantifier.min as f64;
                node.max = quantifier.max.map_or(f64::INFINITY, |max| max as f64);
                node.greedy = quantifier.greedy;
                self.nodes[at].start = self.nodes[element].start;
                at
            }
            Term::Character(character) => self.character(character.span, character.value, parent),
            Term::Dot(dot) => self.node(Kind::CharacterSet(SetKind::Any), dot.span, parent),
            Term::CharacterClassEscape(escape) => self.escape(escape.span, escape.kind, parent),
            Term::UnicodePropertyEscape(escape) => {
                let at = self.node(Kind::CharacterSet(SetKind::Property), escape.span, parent);
                let node = &mut self.nodes[at];
                node.negate = escape.negative;
                node.strings = escape.strings;
                node.property = Some((escape.name.to_string(), escape.value.map(|value| value.to_string())));
                at
            }
            Term::CharacterClass(class) => self.class(class, parent)?,
            Term::CapturingGroup(group) => {
                let at = self.node(Kind::CapturingGroup, group.span, parent);
                self.nodes[at].name = group.name.map(|name| name.to_string());
                self.disjunction(&group.body, at)?;
                at
            }
            Term::IgnoreGroup(group) => {
                let at = self.node(Kind::Group, group.span, parent);
                self.disjunction(&group.body, at)?;
                at
            }
            Term::IndexedReference(reference) => {
                let at = self.node(Kind::Backreference, reference.span, parent);
                self.nodes[at].value = reference.index;
                at
            }
            Term::NamedReference(reference) => {
                let at = self.node(Kind::Backreference, reference.span, parent);
                self.nodes[at].name = Some(reference.name.to_string());
                at
            }
        })
    }

    /// A `Character`; without `u` an astral character written as itself is two, one per surrogate half, and oxc
    /// gives the first half the span of the whole character and the second an empty span at its end.
    fn character(&mut self, span: Span, value: u32, parent: Id) -> Id {
        let at = self.node(Kind::Character, span, parent);
        let node = &mut self.nodes[at];
        node.value = value;
        if (0xd800..=0xdfff).contains(&value) {
            if span.end - span.start == 4 {
                node.start += u32::from(value >= 0xdc00);
                node.end = node.start + 1;
            } else if span.start == span.end && value >= 0xdc00 && node.start > 0 {
                node.start -= 1;
            }
        }
        at
    }

    fn escape(&mut self, span: Span, kind: CharacterClassEscapeKind, parent: Id) -> Id {
        let (set, negate) = match kind {
            CharacterClassEscapeKind::D => (SetKind::Digit, false),
            CharacterClassEscapeKind::NegativeD => (SetKind::Digit, true),
            CharacterClassEscapeKind::S => (SetKind::Space, false),
            CharacterClassEscapeKind::NegativeS => (SetKind::Space, true),
            CharacterClassEscapeKind::W => (SetKind::Word, false),
            CharacterClassEscapeKind::NegativeW => (SetKind::Word, true),
        };
        let at = self.node(Kind::CharacterSet(set), span, parent);
        self.nodes[at].negate = negate;
        at
    }

    /// A `CharacterClass`, or with `&&` or `--` an `ExpressionCharacterClass` over operations nested to the left.
    fn class(&mut self, class: &CharacterClass, parent: Id) -> Option<Id> {
        let operation = match class.kind {
            CharacterClassContentsKind::Union => None,
            CharacterClassContentsKind::Intersection => Some(Kind::ClassIntersection),
            CharacterClassContentsKind::Subtraction => Some(Kind::ClassSubtraction),
        };
        let kind = if operation.is_some() {
            Kind::ExpressionCharacterClass
        } else {
            Kind::CharacterClass
        };
        let at = self.node(kind, class.span, parent);
        self.nodes[at].negate = class.negative;
        self.nodes[at].unicode_sets = self.unicode_sets && operation.is_none();
        let Some(operation) = operation else {
            for content in &class.body {
                self.content(content, at)?;
            }
            return Some(at);
        };
        let mut operations = Vec::with_capacity(class.body.len().saturating_sub(1));
        let mut holder = at;
        for _ in 1..class.body.len() {
            holder = self.push(Node::new(operation, 0, 0), Some(holder));
            operations.push(holder);
        }
        operations.reverse();
        let first = self.content(class.body.first()?, *operations.first()?)?;
        for (index, content) in class.body.iter().enumerate().skip(1) {
            let operation_id = operations[index - 1];
            let operand = self.content(content, operation_id)?;
            self.nodes[operation_id].start = self.nodes[first].start;
            self.nodes[operation_id].end = self.nodes[operand].end;
        }
        Some(at)
    }

    fn content(&mut self, content: &CharacterClassContents, parent: Id) -> Option<Id> {
        Some(match content {
            CharacterClassContents::CharacterClassRange(range) => {
                let at = self.node(Kind::CharacterClassRange, range.span, parent);
                let min = self.character(range.min.span, range.min.value, at);
                let max = self.character(range.max.span, range.max.value, at);
                self.nodes[at].start = self.nodes[min].start;
                self.nodes[at].end = self.nodes[max].end;
                at
            }
            CharacterClassContents::CharacterClassEscape(escape) => self.escape(escape.span, escape.kind, parent),
            CharacterClassContents::UnicodePropertyEscape(escape) => {
                let at = self.node(Kind::CharacterSet(SetKind::Property), escape.span, parent);
                let node = &mut self.nodes[at];
                node.negate = escape.negative;
                node.strings = escape.strings;
                node.property = Some((escape.name.to_string(), escape.value.map(|value| value.to_string())));
                at
            }
            CharacterClassContents::Character(character) => self.character(character.span, character.value, parent),
            CharacterClassContents::NestedCharacterClass(class) => self.class(class, parent)?,
            CharacterClassContents::ClassStringDisjunction(disjunction) => {
                let at = self.node(Kind::ClassStringDisjunction, disjunction.span, parent);
                for string in &disjunction.body {
                    let alternative = self.node(Kind::StringAlternative, string.span, at);
                    for character in &string.body {
                        self.character(character.span, character.value, alternative);
                    }
                }
                at
            }
        })
    }
}
