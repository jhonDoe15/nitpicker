//! The widths of whole numbers that wrap around, on the nodes whose type gives one.
pub mod go;
pub mod jvm;

use super::node::Width;

/// The whole number types of the JVM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Label {
    Byte,
    Short,
    Char,
    Int,
    Long,
}

impl Label {
    pub fn of_type(name: &str) -> Option<Label> {
        Some(match name {
            "byte" | "Byte" => Label::Byte,
            "short" | "Short" => Label::Short,
            "char" | "Char" | "Character" => Label::Char,
            "int" | "Int" | "Integer" => Label::Int,
            "long" | "Long" => Label::Long,
            _ => return None,
        })
    }

    pub fn width(self) -> Width {
        let (bits, signed) = match self {
            Label::Byte => (8, true),
            Label::Short => (16, true),
            Label::Char => (16, false),
            Label::Int => (32, true),
            Label::Long => (64, true),
        };
        Width { bits, signed }
    }

    pub fn of(width: Width) -> Option<Label> {
        [Label::Byte, Label::Short, Label::Char, Label::Int, Label::Long]
            .into_iter()
            .find(|label| label.width() == width)
    }

    /// The type of an operation on two values: a `long` makes it one.
    pub fn promoted(self, other: Label) -> Label {
        if self == Label::Long || other == Label::Long {
            Label::Long
        } else {
            Label::Int
        }
    }
}

impl Width {
    pub fn least(self) -> i128 {
        if self.signed { -(1 << (self.bits - 1)) } else { 0 }
    }

    pub fn most(self) -> i128 {
        (1 << (self.bits - u32::from(self.signed))) - 1
    }
}

/// The digits of a radix without the `_` between them, or nothing when another character is among them. A number too
/// large for 127 bits reads as the largest one, which fits no type either.
fn digits_of(text: &str, radix: u32) -> Option<i128> {
    let is_digits = !text.is_empty()
        && text
            .chars()
            .all(|character| character == '_' || character.is_digit(radix));
    is_digits.then(|| i128::from_str_radix(&text.replace('_', ""), radix).unwrap_or(i128::MAX))
}

/// `strip_prefix` for a prefix like `0x`, in either case.
fn after_prefix<'t>(text: &'t str, letter: char) -> Option<&'t str> {
    text.strip_prefix('0')?
        .strip_prefix([letter, letter.to_ascii_uppercase()])
}

struct Whole {
    value: i128,
    /// Whether it is written in another base than ten.
    radix: bool,
}

fn whole_number(text: &str, has_octal_letter: bool) -> Option<Whole> {
    let prefixed = after_prefix(text, 'x')
        .and_then(|digits| digits_of(digits, 16))
        .or_else(|| after_prefix(text, 'b').and_then(|digits| digits_of(digits, 2)))
        .or_else(|| {
            after_prefix(text, 'o')
                .filter(|_| has_octal_letter)
                .and_then(|digits| digits_of(digits, 8))
        })
        .or_else(|| text.strip_prefix('0').and_then(|digits| digits_of(digits, 8)));
    if let Some(value) = prefixed {
        return Some(Whole { value, radix: true });
    }
    let starts_with_digit = text.starts_with(|first: char| first.is_ascii_digit());
    let value = digits_of(text, 10).filter(|_| starts_with_digit)?;
    Some(Whole { value, radix: false })
}
