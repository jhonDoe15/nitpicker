//! The Java syntax tree in the shape javac's `com.sun.source.tree` gives it, built from the tree-sitter tree: the
//! design facts are defined by what `javac` parses (two declarators are two variables, a record has its component
//! fields, an enum constant is a variable initialised with `new`), so they are read from this shape.
mod literal;
mod lower;
pub(super) mod text;
mod tree;

pub(super) use lower::lower_unit;
pub(super) use tree::*;
