//! A regular expression as `@eslint-community/regexpp` 4.12 parses it, the tree the eslint-plugin-regexp rules read:
//! the same node kinds, children and UTF-16 offsets into the pattern, built from oxc's parse. Nodes sit in one list in
//! the order the regexpp visitor enters them, each with its parent, so a rule written against regexpp reads alike.
mod build;
mod groups;
#[cfg(test)]
mod tests;

pub use build::parse;

pub type Id = usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Pattern,
    Alternative,
    Group,
    CapturingGroup,
    Quantifier,
    CharacterClass,
    CharacterClassRange,
    ExpressionCharacterClass,
    ClassIntersection,
    ClassSubtraction,
    ClassStringDisjunction,
    StringAlternative,
    Assertion(Look),
    CharacterSet(SetKind),
    Character,
    Backreference,
}

impl Kind {
    pub fn is_boundary(self) -> bool {
        matches!(self, Kind::Pattern | Kind::Assertion(_))
    }

    pub fn is_group(self) -> bool {
        matches!(self, Kind::Group | Kind::CapturingGroup)
    }

    pub fn is_one_character(self) -> bool {
        matches!(
            self,
            Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass
        )
    }
}

/// The `kind` of an `Assertion`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Start,
    End,
    Word,
    Lookahead,
    Lookbehind,
}

/// The `kind` of a `CharacterSet`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetKind {
    Any,
    Digit,
    Space,
    Word,
    Property,
}

/// A node. `children` are what regexpp names `alternatives`, `elements`, `element`, `left` and `right`, `min` and
/// `max`, or `expression`, in that order of visit.
#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
    pub negate: bool,
    /// The code point of a `Character`.
    pub value: u32,
    /// A quantifier's bounds as JavaScript numbers, `max` infinite when open.
    pub min: f64,
    pub max: f64,
    pub greedy: bool,
    /// The name of a capturing group, or of the group a named backreference names.
    pub name: Option<String>,
    /// The capturing groups a backreference refers to: one, or more for a duplicated group name.
    pub resolved: Vec<Id>,
    pub unicode_sets: bool,
    /// Whether a property escape can match strings, as `\p{RGI_Emoji}`.
    pub strings: bool,
    /// The key and value of a property escape.
    pub property: Option<(String, Option<String>)>,
}

impl Node {
    pub fn is_plain_class(&self) -> bool {
        self.kind == Kind::CharacterClass && !self.negate
    }

    fn new(kind: Kind, start: u32, end: u32) -> Node {
        Node {
            kind,
            start,
            end,
            parent: None,
            children: Vec::new(),
            negate: false,
            value: 0,
            min: 0.0,
            max: 0.0,
            greedy: false,
            name: None,
            resolved: Vec::new(),
            unicode_sets: false,
            strings: false,
            property: None,
        }
    }

    pub fn is_lookaround(&self) -> bool {
        matches!(self.kind, Kind::Assertion(Look::Lookahead | Look::Lookbehind))
    }
}

/// A parsed pattern: its nodes, the first being the `Pattern`, and its text as UTF-16 code units.
pub struct Pattern {
    pub nodes: Vec<Node>,
    pub units: Vec<u16>,
}

impl Pattern {
    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id]
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        self.nodes[id].parent
    }

    pub fn children(&self, id: Id) -> &[Id] {
        &self.nodes[id].children
    }

    /// The single child of a quantifier, its quantified element.
    pub fn element(&self, quantifier: Id) -> Id {
        self.nodes[quantifier].children[0]
    }

    /// `node.raw`, `None` when it would split a surrogate pair or hold a lone surrogate.
    pub fn raw(&self, id: Id) -> Option<String> {
        let node = &self.nodes[id];
        self.text(node.start, node.end)
    }

    pub fn text(&self, start: u32, end: u32) -> Option<String> {
        String::from_utf16(&self.units[start as usize..end as usize]).ok()
    }

    /// The pattern's ancestors of `id`, nearest first.
    pub fn ancestors(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors(self.parent(id), |at| self.parent(*at))
    }

    /// Every node below `id`, itself included, in visit order: the ids that follow it up to its end.
    pub fn descendants(&self, id: Id) -> std::ops::Range<Id> {
        let mut end = id + 1;
        while end < self.nodes.len() && self.ancestors(end).any(|ancestor| ancestor == id) {
            end += 1;
        }
        id..end
    }

    /// `hasSomeDescendant(node, d => d.type === kind)`.
    pub fn has_descendant(&self, id: Id, kind: Kind) -> bool {
        self.descendants(id).any(|at| self.nodes[at].kind == kind)
    }
}
