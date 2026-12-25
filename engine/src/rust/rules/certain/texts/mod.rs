//! The text an expression holds when the source says all of it: literals, constants, `concat!`, and `format!` of those.
pub mod constants;
pub mod names;

use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, callee, receiver};
use names::{Constant, Named, is_optional, is_standard, named};
use std::cell::Cell;

/// How many expressions one text may be made of, so names that hold each other twice end.
const STEPS: usize = 400;
const SAME_TEXT: &[&str] = &["as_str", "to_string", "to_owned", "clone", "as_ref"];

pub enum Text {
    Known(String),
    /// A constant of a module, whose file may not be read yet.
    Constant(Constant),
    Joined(Vec<Text>),
}

pub struct Reader<'v, 'f> {
    view: &'v View<'f>,
    left: Cell<usize>,
}

/// The character an escape after a backslash stands for, and its length.
fn escape(rest: &str) -> Option<(char, usize)> {
    let first = rest.chars().next()?;
    match first {
        'n' => Some(('\n', 1)),
        'r' => Some(('\r', 1)),
        't' => Some(('\t', 1)),
        '0' => Some(('\0', 1)),
        '\\' | '"' | '\'' => Some((first, 1)),
        'x' => Some((char::from(u8::from_str_radix(rest.get(1..3)?, 16).ok()?), 3)),
        'u' => {
            let close = rest.find('}')?;
            let digits = rest.get(2..close)?.replace('_', "");
            Some((char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?, close + 1))
        }
        _ => None,
    }
}

/// The text of a string literal as the program sees it.
fn unquoted(written: &str) -> Option<String> {
    let (open, close) = (written.find('"')? + 1, written.rfind('"')?);
    let mut rest = written.get(open..close)?;
    if written.starts_with('r') {
        return Some(rest.to_string());
    }
    let mut text = String::new();
    while let Some(at) = rest.find('\\') {
        text.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if rest.starts_with(['\n', '\r']) {
            rest = rest.trim_start_matches([' ', '\t', '\n', '\r']);
            continue;
        }
        let (letter, length) = escape(rest)?;
        text.push(letter);
        rest = &rest[length..];
    }
    text.push_str(rest);
    Some(text)
}

/// A piece of a format string: text, or the bytes of what stands between two braces.
enum Piece {
    Plain(String),
    Place(usize, usize),
}

/// The pieces of the inside of a format string.
fn pieces(inside: &str) -> Option<Vec<Piece>> {
    let (mut found, mut plain, mut at) = (Vec::new(), String::new(), 0);
    while let Some(brace) = inside[at..].find(['{', '}']).map(|next| at + next) {
        plain.push_str(&inside[at..brace]);
        let same = &inside[brace..brace + 1];
        if inside[brace + 1..].starts_with(same) {
            plain.push_str(same);
            at = brace + 2;
            continue;
        }
        let close = brace + inside[brace..].find('}').filter(|_| same == "{")?;
        found.extend([Piece::Plain(std::mem::take(&mut plain)), Piece::Place(brace + 1, close)]);
        at = close + 1;
    }
    plain.push_str(&inside[at..]);
    found.push(Piece::Plain(plain));
    Some(found)
}

impl<'v, 'f> Reader<'v, 'f> {
    pub fn new(view: &'v View<'f>) -> Reader<'v, 'f> {
        Reader {
            view,
            left: Cell::new(STEPS),
        }
    }

    /// The text of an expression, `None` when it is not all in the source.
    pub fn read(&self, node: u32) -> Option<Text> {
        self.left.set(self.left.get().checked_sub(1)?);
        let view = self.view;
        match view.kind(node) {
            "string_literal" | "raw_string_literal" => unquoted(view.text(node)).map(Text::Known),
            "reference_expression" | "parenthesized_expression" => self.read(*view.children(node).last()?),
            "macro_invocation" if is_standard(view, node) => self.expanded(node),
            "call_expression" => match receiver(view, node) {
                Some(on) => {
                    let same = SAME_TEXT.contains(&callee(view, node)?) && arguments(view, node).is_empty();
                    self.read(Some(on).filter(|_| same)?)
                }
                None => {
                    let made = resolved(view, node)?;
                    let same = made == "String::from" || made.ends_with("::string::String::from");
                    self.read(*arguments(view, node).first().filter(|_| same)?)
                }
            },
            "identifier" => match view.bindings().resolve(node) {
                Some(held) => self.held(held.holder, held.node),
                None => self.named(node),
            },
            "scoped_identifier" => self.named(node),
            _ => None,
        }
    }

    fn named(&self, node: u32) -> Option<Text> {
        match named(self.view, node)? {
            Named::Here(item) => self.constant(item),
            Named::Elsewhere(constant) => Some(Text::Constant(constant)),
        }
    }

    /// The text of a `const` or of a `static` that nothing can change.
    pub fn constant(&self, item: u32) -> Option<Text> {
        self.read(self.view.field(item, "value").filter(|_| self.is_fixed(item))?)
    }

    fn is_fixed(&self, holder: u32) -> bool {
        let parts = self.view.children(holder);
        parts.iter().all(|part| self.view.kind(*part) != "mutable_specifier")
    }

    /// The text of a `let` that binds one name for good.
    fn held(&self, holder: u32, name: u32) -> Option<Text> {
        let view = self.view;
        let whole = view.kind(holder) == "let_declaration" && view.field(holder, "pattern") == Some(name);
        let sure = whole && self.is_fixed(holder) && !is_optional(view, holder);
        self.read(view.field(holder, "value").filter(|_| sure)?)
    }

    fn expanded(&self, node: u32) -> Option<Text> {
        let view = self.view;
        let name = view.text(view.field(node, "macro")?);
        let list = view
            .children(node)
            .iter()
            .copied()
            .find(|part| view.kind(*part) == "token_tree")?;
        match name.rsplit("::").next()? {
            "concat" => {
                let literal = |part: &u32| {
                    unquoted(view.text(*part))
                        .filter(|_| self.is_literal(*part))
                        .map(Text::Known)
                };
                view.children(list)
                    .iter()
                    .map(literal)
                    .collect::<Option<_>>()
                    .map(Text::Joined)
            }
            "format" => self.formatted(view.children(list)),
            _ => None,
        }
    }

    fn is_literal(&self, node: u32) -> bool {
        matches!(self.view.kind(node), "string_literal" | "raw_string_literal")
    }

    fn formatted(&self, given: &[u32]) -> Option<Text> {
        let view = self.view;
        let (template, given) = given.split_first().filter(|(first, _)| self.is_literal(**first))?;
        let written = view.text(*template);
        let open = written.find('"')? + 1;
        let start = view.nodes[*template as usize].start + open;
        let inside = written.get(open..written.rfind('"')?)?;
        let is_named = |node: &&u32| view.kind(**node) == "macro_field";
        let mut placed = given.iter().filter(|node| !is_named(node));
        let mut joined = Vec::new();
        for piece in pieces(inside)? {
            joined.push(match piece {
                Piece::Plain(text) if written.starts_with('r') => Text::Known(text),
                Piece::Plain(text) => Text::Known(unquoted(&format!("\"{text}\""))?),
                Piece::Place(from, to) if from == to => self.read(*placed.next()?)?,
                Piece::Place(from, to) if inside[from..to].parse::<usize>().is_ok() => {
                    let at = inside[from..to].parse::<usize>().ok()?;
                    self.read(*given.iter().filter(|node| !is_named(node)).nth(at)?)?
                }
                Piece::Place(from, to) => {
                    let name = &inside[from..to];
                    let named = given.iter().filter(is_named).find(|field| {
                        view.field(**field, "name")
                            .is_some_and(|given| view.text(given) == name)
                    });
                    match named {
                        Some(field) => self.read(view.field(*field, "value")?)?,
                        None => self.read(self.captured(*template, (start + from, start + to))?)?,
                    }
                }
            });
        }
        Some(Text::Joined(joined))
    }

    /// The name a format string reads at the bytes `span` of the file.
    fn captured(&self, template: u32, span: (usize, usize)) -> Option<u32> {
        self.view.below(template).find(|inner| {
            let node = &self.view.nodes[*inner as usize];
            node.field == Some("capture") && (node.start, node.end) == span
        })
    }
}
