//! Which annotations and doc comment of a declaration stand in the wrong place, and the fix that moves them.
use super::super::Context;
use super::super::fixes::Fix;
use super::super::tokens::{Tok, Token, tokens};
use super::{CHECK, Declared, Element, is_val};
use crate::java::types::model::target;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq)]
enum Position {
    Before,
    After,
    Either,
}

/// The modifiers of a declaration, from the start of the first to the end of the last.
struct Modifiers {
    first: usize,
    last: usize,
}

impl Modifiers {
    fn of(found: &[Token]) -> Self {
        let is_modifier = |token: &&Token| {
            token.kind == Tok::Modifier || (token.kind == Tok::Identifier && matches!(token.text, "sealed" | "non"))
        };
        Self {
            first: found.iter().find(is_modifier).map_or(usize::MAX, |token| token.start),
            last: found.iter().rfind(is_modifier).map_or(0, |token| token.end),
        }
    }
}

/// The annotations that must move, by where they belong.
struct Misplaced<'t> {
    before: Vec<Node<'t>>,
    after: Vec<Node<'t>>,
}

impl<'t> Misplaced<'t> {
    fn of(context: &Context, declared: &Declared, annotations: &[Node<'t>], modifiers: &Modifiers) -> Self {
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for annotation in annotations.iter().copied() {
            match position(context, declared.node, annotation, declared.element.as_ref()) {
                Position::Before => before.push(annotation),
                Position::After => after.push(annotation),
                Position::Either if annotation.start_byte() < modifiers.first => before.push(annotation),
                Position::Either if annotation.start_byte() > modifiers.first => after.push(annotation),
                Position::Either => {}
            }
        }
        let last_declared = before.iter().map(Node::start_byte).fold(modifiers.last, usize::max);
        let first_typed = after.iter().map(Node::start_byte).fold(modifiers.first, usize::min);
        before.retain(|annotation| annotation.start_byte() > first_typed);
        after.retain(|annotation| annotation.start_byte() < last_declared);
        Self { before, after }
    }

    fn message(&self, context: &Context) -> String {
        let mut messages = Vec::new();
        if !self.before.is_empty() {
            let (names, count) = names(context, &self.before);
            let is = if count > 1 {
                "are not TYPE_USE annotations"
            } else {
                "is not a TYPE_USE annotation"
            };
            messages.push(format!(
                "{names} {is}, so should appear before any modifiers and after Javadocs."
            ));
        }
        if !self.after.is_empty() {
            let (names, count) = names(context, &self.after);
            let is = if count > 1 {
                "are TYPE_USE annotations"
            } else {
                "is a TYPE_USE annotation"
            };
            messages.push(format!(
                "{names} {is}, so should appear after modifiers and directly before the type."
            ));
        }
        messages.join(" ")
    }

    /// Moves the annotations, and the doc comment with them to the front.
    fn fix(&self, context: &Context, start: usize, modifiers: &Modifiers, dangling: Option<Dangling>) -> Fix {
        let moved = self.before.iter().chain(&self.after);
        let fix = moved.fold(Fix::new(), |fix, annotation| {
            fix.delete(annotation.start_byte(), annotation.end_byte())
        });
        let (fix, javadoc) = match dangling {
            Some(found) => remove_javadoc(found, fix),
            None => (fix, String::new()),
        };
        let source = |listed: &[Node]| {
            let texts = listed.iter().map(|annotation| context.text(*annotation));
            texts.collect::<Vec<_>>().join(" ")
        };
        if modifiers.last == 0 {
            let moved = [self.before.as_slice(), &self.after].concat();
            return fix.insert(start, format!("{javadoc}{} ", source(&moved)));
        }
        fix.insert(modifiers.first, format!("{javadoc}{} ", source(&self.before)))
            .insert(modifiers.last, format!(" {} ", source(&self.after)))
    }
}

/// The names of the annotations as a list, and how many there are.
fn names(context: &Context, listed: &[Node]) -> (String, usize) {
    let written: Vec<String> = listed
        .iter()
        .filter_map(|annotation| {
            annotation
                .child_by_field_name("name")
                .or_else(|| is_val(*annotation).then_some(*annotation))
        })
        .map(|name| format!("@{}", context.text(name).rsplit('.').next().unwrap_or_default().trim()))
        .collect();
    (written.join(", "), written.len())
}

pub fn check(context: &Context, declared: &Declared, annotations: &[Node]) {
    if annotations.is_empty() {
        return;
    }
    let text = &context.file.text;
    let found = tokens(text, declared.start, declared.end.max(declared.start));
    let dangling = orphaned(&found, declared.name).map(|(at, comment)| Dangling {
        at,
        text: comment,
        ends_line: text.as_bytes().get(at + comment.len()) == Some(&b'\n'),
    });
    let modifiers = Modifiers::of(&found);
    let misplaced = Misplaced::of(context, declared, annotations, &modifiers);
    let (message, fix) = if !misplaced.before.is_empty() || !misplaced.after.is_empty() {
        let fix = misplaced.fix(context, declared.start, &modifiers, dangling);
        (misplaced.message(context), fix)
    } else if let Some(found) = dangling.filter(|_| !documented(context, declared.node)) {
        let (fix, javadoc) = remove_javadoc(found, Fix::new());
        let message = "Javadocs should appear before any modifiers or annotations.".to_string();
        (message, fix.insert(declared.start, javadoc))
    } else {
        return;
    };
    context.report_fixed(CHECK, declared.reported, declared.at, &message, &[fix]);
}

/// A doc comment that stands after the first token of its declaration.
struct Dangling<'f> {
    at: usize,
    text: &'f str,
    ends_line: bool,
}

/// Error Prone's removal of a misplaced doc comment, with the newline after it; the comment's text is what moves.
fn remove_javadoc(found: Dangling, fix: Fix) -> (Fix, String) {
    let end = found.at + found.text.len() + usize::from(found.ends_line);
    (fix.delete(found.at, end), found.text.to_string())
}

/// Whether a doc comment stands among the tokens before the declaration's name.
fn orphaned<'f>(found: &[Token<'f>], name: Option<&str>) -> Option<(usize, &'f str)> {
    for token in found {
        if let Some(comment) = token.comments.iter().find(|(_, text)| text.starts_with("/**")) {
            return Some(*comment);
        }
        if token.kind == Tok::Identifier && Some(token.text) == name {
            return None;
        }
    }
    None
}

/// Whether javac attaches a doc comment to the declaration: one among the comments before its first token.
pub fn documented(context: &Context, declaration: Node) -> bool {
    let mut current = declaration.prev_sibling();
    while let Some(at) = current.filter(|at| matches!(at.kind(), "block_comment" | "line_comment")) {
        if context.text(at).starts_with("/**") {
            return true;
        }
        current = at.prev_sibling();
    }
    false
}

fn position(context: &Context, declaration: Node, annotation: Node, element: Option<&Element>) -> Position {
    let Some(element) = element else {
        return Position::Before;
    };
    let Some(name) = annotation.child_by_field_name("name") else {
        return Position::Before;
    };
    let Some(full) = context.resolver.class_name(declaration, context.text(name)) else {
        return Position::Before;
    };
    let Some(info) = context.resolver.index.get(&full) else {
        return Position::Before;
    };
    let Some(bits) = info.targets else {
        return Position::Before;
    };
    let declared = bits & element.declared != 0;
    let typed = element.typed && bits & target::bit("TYPE_USE") != 0;
    match (declared, typed) {
        (true, false) => Position::Before,
        (false, true) => Position::After,
        _ => Position::Either,
    }
}
