use crate::java::formatter::doc::{Indent, ZERO};

/// What palantir-java-format does with a level that does not fit on the line. google-java-format breaks it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Manner {
    #[default]
    Break,
    /// Leaves all but the last inner level on the line, when that takes fewer lines.
    BreakLast { keeps_indent: bool },
    /// Leaves the last level but one on the line, for what stands before `::`.
    InlineSuffix,
    /// Leaves the start on the line when the rest does not fit on one line of its own.
    InlinePrefix { keeps_indent: bool },
}

/// Whether a level may be the one that breaks behind others that stay on the line.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AsLast {
    #[default]
    Never,
    Always,
    /// When its own last level may.
    Inner,
    /// Always when the levels around it are simple, or else like `Inner`.
    Simple,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Opening {
    pub indent: Indent,
    pub manner: Manner,
    pub as_last: AsLast,
    /// Whether its first level has to fit when its start is left on the line.
    pub keeps_first: bool,
    pub is_complex: bool,
    /// The last column at which a limited break may stand when the level is on one line.
    pub limit: Option<usize>,
}

impl Default for Indent {
    fn default() -> Self {
        ZERO
    }
}

impl From<Indent> for Opening {
    fn from(indent: Indent) -> Self {
        Opening {
            indent,
            ..Opening::default()
        }
    }
}

impl Opening {
    pub fn new(indent: Indent, manner: Manner, as_last: AsLast) -> Self {
        Opening {
            indent,
            manner,
            as_last,
            ..Opening::default()
        }
    }
}
