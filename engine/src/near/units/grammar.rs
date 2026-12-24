//! The table a tree-sitter language fills in to get near-duplicate units: which node kinds become which tree nodes,
//! which ones a unit skips, and which ones declare names. The walker reads nothing else of the grammar.

/// A set of node kinds: these kinds, and every kind that ends with one of the suffixes.
pub struct Kinds {
    pub exact: &'static [&'static str],
    pub suffixes: &'static [&'static str],
}

impl Kinds {
    #[cfg(test)]
    pub const NONE: Kinds = Kinds { exact: &[], suffixes: &[] };

    pub fn holds(&self, kind: &str) -> bool {
        self.exact.contains(&kind) || self.suffixes.iter().any(|suffix| kind.ends_with(suffix))
    }
}

/// A child of a tree node, read from the syntax node.
pub enum Part {
    /// The expression in a field; `none` when the field is missing.
    Field(&'static str),
    /// The block of statements in a field; an empty block when the field is missing.
    Body(&'static str),
    /// The type in a field, as its folded text.
    Type(&'static str),
    /// The expression of the n-th child that is not skipped; `none` past the last.
    Child(usize),
    /// Each child of the node in a field that is not skipped, as an expression: the arguments of a call.
    Each(&'static str),
    /// `this` at the syntax node.
    This,
    /// A missing part.
    Absent,
}

/// The value of a tree node.
pub enum Value {
    None,
    Fixed(&'static str),
    /// The kind of the node in a field, such as the operator; empty when there is none.
    Operator(&'static str),
    /// The folded text of a field; empty when the field is missing.
    Text(&'static str),
}

/// What a node kind becomes.
pub enum Shape {
    /// A name: `bound` when the unit declares it, `free` otherwise.
    Name,
    /// A name that is never declared in a unit, such as a path.
    FreeName,
    This,
    Literal(&'static str),
    Type,
    /// The first child that is not skipped, as it converts; `none` when there is none.
    Inner,
    /// The node's kind and folded text as one `expression` value.
    Opaque,
    /// A tree node of `kind` with a value and parts; `snippet` adds the start of the source text.
    Node { kind: &'static str, value: Value, parts: &'static [Part], snippet: bool },
}

/// How the source text of a node is folded into a value.
pub enum Fold {
    /// Words joined by one space, the ends trimmed; snippets are cut in characters.
    Words,
    /// Each white space run one space, as a JavaScript `\s+` replacement does; snippets are cut in UTF-16 code units
    /// and end with an ellipsis, as the Node analyzers cut them.
    #[cfg_attr(not(test), allow(dead_code))]
    Runs,
}

/// The nodes that are units and where their parts are.
pub struct Functions {
    pub kinds: &'static [&'static str],
    pub name: &'static str,
    pub parameters: &'static str,
    pub result: &'static str,
    pub body: &'static str,
    /// The kind of the child whose folded text is the function's value (`async`, `const`...).
    pub modifiers: Option<&'static str>,
}

pub struct Grammar {
    pub functions: Functions,
    /// Kinds a unit does not read: comments, attributes.
    pub skipped: &'static [&'static str],
    pub wildcard: Option<&'static str>,
    /// What each kind becomes where an expression is read.
    pub expressions: &'static [(&'static str, Shape)],
    /// Kinds read as types where no other shape is listed.
    pub types: Kinds,
    /// What each kind becomes where a statement is read; any other kind is evaluated as an expression.
    pub statements: &'static [(&'static str, Shape)],
    /// Statement kinds whose first named child is the statement.
    pub wrappers: &'static [&'static str],
    /// Statement kinds a block leaves out.
    pub ignored: &'static [&'static str],
    /// Statement kinds kept as an opaque `statement`: nested items, for instance.
    pub opaque_statements: Kinds,
    /// Kinds that give no value as the last statement of a function body; any other is returned.
    pub no_value: &'static [&'static str],
    /// The field of a parameter that holds its type.
    pub parameter_type: &'static str,
    /// What each parameter kind binds; another kind is read as an expression.
    pub parameters: &'static [(&'static str, Part)],
    /// Kinds that declare names, with the field that holds the pattern (`""`: the whole node).
    pub declares: &'static [(&'static str, &'static str)],
    /// The fields of a pattern whose names it reads: the type it matches, the guard of an arm.
    pub pattern_reads: &'static [&'static str],
    /// Whether a name that starts with an upper case letter is a constant the pattern compares with.
    pub upper_case_constants: bool,
    /// The kind of a plain name.
    pub identifier: &'static str,
    pub fold: Fold,
    /// The characters that open and close a string for the token count.
    pub quotes: &'static [char],
    /// How many characters of the folded text a snippet keeps.
    pub snippet: usize,
}
