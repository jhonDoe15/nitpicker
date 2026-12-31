//! What `FindSqlInjection` reads in the constant texts around a value: a quote opened before it and closed after
//! it makes the finding priority 1, and a comma at either end of a text priority 2.

/// Ends with a quote that opens a literal: a `'` that no letter or digit comes before.
pub fn opens(text: &str) -> bool {
    text.trim()
        .strip_suffix('\'')
        .is_some_and(|before| !before.chars().next_back().is_some_and(char::is_alphanumeric))
}

/// Starts with a quote that closes a literal: a `'` that no letter or digit follows.
pub fn closes(text: &str) -> bool {
    text.trim()
        .strip_prefix('\'')
        .is_some_and(|after| !after.chars().next().is_some_and(char::is_alphanumeric))
}

pub fn separates(text: &str) -> bool {
    let text = text.trim();
    text.starts_with(',') || text.ends_with(',')
}

/// An operand of a text being put together: a constant javac writes into the class file, a static `String` field,
/// a number or character, or any other value with what is known of its constant parts.
pub enum Part {
    Constant(String),
    Fixed,
    Primitive,
    Other(Built),
}

/// What was appended to a text being built.
#[derive(Clone, Copy, Default)]
pub struct Built {
    /// A `String` was appended: before that the builder is one `SpotBugs` knows nothing of.
    pub tracked: bool,
    pub unsafe_part: bool,
    pub open: bool,
    closed: bool,
    pub comma: bool,
}

impl Built {
    pub fn constant(&mut self, text: &str) {
        self.closed |= self.open && closes(text);
        self.open |= opens(text);
        self.comma |= separates(text);
    }

    /// A value nothing is known of.
    pub fn unknown() -> Built {
        Built {
            tracked: true,
            unsafe_part: true,
            ..Built::default()
        }
    }

    /// What `new StringBuilder(part)` holds: `SpotBugs` does not take it as appended.
    pub fn start(&mut self, part: &Part) {
        match part {
            Part::Constant(text) => self.constant(text),
            Part::Other(held) => {
                self.merge(*held);
                self.unsafe_part = true;
            }
            Part::Fixed | Part::Primitive => {}
        }
    }

    pub fn append(&mut self, part: &Part) {
        match part {
            Part::Constant(text) => {
                self.tracked = true;
                self.constant(text);
            }
            Part::Fixed => self.tracked = true,
            Part::Primitive => {}
            Part::Other(held) => {
                self.merge(*held);
                self.tracked = true;
                self.unsafe_part = true;
            }
        }
    }

    /// The quotes and commas of a value that becomes a part of this text.
    pub fn merge(&mut self, held: Built) {
        self.open |= held.open;
        self.closed |= held.closed;
        self.comma |= held.comma;
    }

    pub fn quote(&mut self) {
        self.open = true;
        self.closed = true;
    }

    /// A quote is open and not yet closed.
    pub fn pending(self) -> bool {
        self.open && !self.closed
    }

    pub fn either(self, other: Built) -> Built {
        Built {
            tracked: self.tracked || other.tracked,
            unsafe_part: self.unsafe_part || other.unsafe_part,
            open: self.open || other.open,
            closed: self.closed || other.closed,
            comma: self.comma || other.comma,
        }
    }

    pub fn priority(self) -> u8 {
        match (self.unsafe_part && self.open && self.closed, self.comma) {
            (true, _) => 1,
            (false, true) => 2,
            (false, false) => 3,
        }
    }

    /// The priority the built text is reported at where it is run, `None` when it is taken as constant.
    pub fn reported(self) -> Option<u8> {
        (!self.tracked || self.unsafe_part || (self.open && self.closed)).then(|| self.priority())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_commas() {
        assert!(opens("a = '") && opens("'%'") && !opens("a'") && !opens("\""));
        assert!(closes(" ' x") && closes("'") && !closes("'x"));
        assert!(separates("a, ") && separates(" , b") && !separates("a,b "));
    }
}
