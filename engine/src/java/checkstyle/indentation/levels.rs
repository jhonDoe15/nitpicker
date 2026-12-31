use std::fmt::{Display, Formatter, Result};

/// The columns that code may start at, in order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Levels(Vec<usize>);

impl Levels {
    pub fn one(level: usize) -> Self {
        Levels(vec![level])
    }

    pub fn accepts(&self, column: usize) -> bool {
        self.0.contains(&column)
    }

    /// Whether a column is at or after the first level.
    pub fn reaches(&self, column: usize) -> bool {
        self.0.first().is_some_and(|first| column >= *first)
    }

    pub fn plus(&self, step: usize) -> Self {
        Levels(self.0.iter().map(|level| level + step).collect())
    }

    /// The levels of the statements in a block with these: one step further, and two after the first of several.
    pub fn inside(&self, step: usize, wrap: usize) -> Self {
        let levels = self.plus(step);
        if self.0.len() > 1 {
            levels.or(self.min() + step + wrap)
        } else {
            levels
        }
    }

    pub fn or(&self, level: usize) -> Self {
        self.join(&Levels::one(level))
    }

    /// Joined in one pass: an array nested deeply has hundreds of levels at each depth.
    pub fn join(&self, others: &Levels) -> Self {
        let mut levels = [self.0.as_slice(), &others.0].concat();
        levels.sort();
        levels.dedup();
        Levels(levels)
    }

    pub fn is_one(&self) -> bool {
        self.0.len() == 1
    }

    pub fn max(&self) -> usize {
        self.0.last().copied().unwrap_or(0)
    }

    pub fn min(&self) -> usize {
        self.0.first().copied().unwrap_or(0)
    }
}

impl Display for Levels {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let levels: Vec<String> = self.0.iter().map(usize::to_string).collect();
        let several = if levels.len() > 1 { "one of the following: " } else { "" };
        write!(f, "{several}{}", levels.join(", "))
    }
}
