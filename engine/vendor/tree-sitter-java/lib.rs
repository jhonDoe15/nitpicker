//! The Java grammar. See README.md for what differs from the published crate.

use tree_sitter_language::LanguageFn;

extern "C" {
    fn tree_sitter_java() -> *const ();
}

/// The grammar, for `tree_sitter::Parser::set_language`.
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_java) };
