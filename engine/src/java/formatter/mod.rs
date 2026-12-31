//! `java-format`: google-java-format and palantir-java-format on the engine. A file that this formatter does not read
//! stays unanswered, so that the caller can hand it to the original.
mod command;
mod doc;
mod imports;
mod input;
mod javadoc;
mod modifiers;
mod strings;
mod syntax;
mod visit;

pub use command::run;
use doc::Output;
use input::{Input, newlines};
use std::borrow::Cow;

type Release = (u32, u32);

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// 1 for an indentation of two columns, 2 for one of four.
    pub unit: i32,
    pub width: usize,
    pub javadoc: bool,
    /// Whether long strings and text blocks are written again.
    pub reflows: bool,
    /// Whether the original is palantir-java-format.
    pub is_palantir: bool,
    /// The first two numbers of the original's version: 1 for google-java-format, 2 for palantir-java-format.
    pub release: Release,
    /// Whether the original runs on a JDK that reads `///` comments as Javadoc.
    pub has_markdown: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            unit: 1,
            width: 100,
            javadoc: true,
            reflows: true,
            is_palantir: false,
            release: (1, 35),
            has_markdown: true,
        }
    }
}

impl Options {
    fn for_palantir(self) -> Self {
        Options {
            unit: 2,
            width: 120,
            javadoc: false,
            is_palantir: true,
            release: (2, 90),
            ..self
        }
    }
}

/// The laid out text of a file; nothing when the formatter does not read it.
fn laid_out(text: &str, options: Options) -> Option<String> {
    let input = Input::read(text, options.is_palantir)?;
    if let Cow::Owned(ordered) = modifiers::ordered(&input, options.is_palantir)? {
        return laid_out(&ordered, options);
    }
    if !input.is_plain_end(options.is_palantir) {
        return None;
    }
    if options.has_markdown && (0..input.toks.len()).any(|tok| input.of(tok).starts_with("///")) {
        return None;
    }
    let is_ambiguous = |tok| input.is_javadoc(tok) && javadoc::is_ambiguous(input.of(tok));
    if options.javadoc && (0..input.toks.len()).any(is_ambiguous) {
        return None;
    }
    let tree = syntax::parse(&input)?;
    let mut visitor = visit::Visitor::new(&input, options);
    visitor.file(&tree);
    let mut builder = visitor.builder;
    if builder.has_failed {
        return None;
    }
    let ops = builder.finished();
    let mut layout = doc::Layout::new(&input, options, &ops, builder.tags)?;
    layout.lay_out()?;
    let mut output = Output::new(&input, &builder.blanks, &layout.taken, options.is_palantir);
    layout.write(&mut output);
    Some(output.finished(newlines::guess_separator(text)))
}

/// The text of a file as the original writes it.
fn formatted(text: &str, options: Options) -> Option<String> {
    if text.trim_matches([' ', '\t', '\n', '\r', '\u{c}']).is_empty() {
        return Some(text.to_string());
    }
    let laid_out = laid_out(text, options)?;
    let cleaned = imports::cleaned(&laid_out, options.unit == 2 && !options.is_palantir)?;
    if options.reflows && strings::is_needed(&cleaned, options.width) {
        return strings::reflowed(&cleaned, options);
    }
    Some(cleaned)
}
