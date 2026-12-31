//! Imports: the unused ones go, and the others are put in order.
mod mentions;
mod order;
mod unused;

use super::input::Input;
use super::syntax;

/// The laid out text with its imports cleaned; nothing when it is not certain what the original does.
pub fn cleaned(text: &str, is_aosp: bool) -> Option<String> {
    let input = Input::new(text)?;
    let tree = syntax::parse(&input)?;
    let kept = unused::removed(&input, &tree)?;
    if kept == text {
        order::ordered(&input, is_aosp)
    } else {
        order::ordered(&Input::new(&kept)?, is_aosp)
    }
}
