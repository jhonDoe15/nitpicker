//! The names of a file that hold numbers.
use crate::java::review::source::{At, Source};
use rustc_hash::FxHashSet;

pub type Names<'a> = FxHashSet<&'a str>;

fn is_numeric_type(text: &str) -> bool {
    matches!(
        text,
        "int"
            | "long"
            | "short"
            | "byte"
            | "double"
            | "float"
            | "boolean"
            | "Integer"
            | "Long"
            | "Short"
            | "Byte"
            | "Double"
            | "Float"
            | "Boolean"
            | "Int"
    )
}

fn typed_name<'a>(source: &Source<'a>, index: At) -> Option<&'a str> {
    if source.kotlin {
        let typed = source.text(index + 1) == ":" && is_numeric_type(source.text(index + 2)) && source.is_name(index);
        typed.then(|| source.text(index))
    } else {
        (is_numeric_type(source.text(index)) && source.is_name(index + 1)).then(|| source.text(index + 1))
    }
}

/// The names declared with a type of numbers or truth values.
pub fn numeric<'a>(source: &Source<'a>) -> Names<'a> {
    (0..source.len())
        .filter_map(|index| typed_name(source, index))
        .collect()
}
