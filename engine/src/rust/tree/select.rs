//! `select!` and `select_biased!`: their branches, for the tree every rule reads and for the
//! structure facts.
use super::Builder;
use super::shapes::{Plan, Shape, opens_biased};
use super::tokens::{Parsed, Tok, span};
use tree_sitter::Node as TsNode;

/// The heads of the branches that wait for nothing: tokio's `else`, and `complete` and `default`
/// of `futures`.
const FALLBACKS: &[&str] = &["else", "complete", "default"];

/// One branch of a `select!`. `inside` is what a `match` arm would hold: the pattern, the guard
/// and the handler.
pub struct Arm {
    pub future: Option<Parsed>,
    pub inside: Vec<Parsed>,
    pub guarded: bool,
}

/// The branches of the `select!` whose token tree lies `shift` from the file's, if all of it reads
/// as branches.
pub fn select_arms(text: &str, tree: TsNode, shift: isize) -> Option<Vec<Arm>> {
    let builder = Builder {
        text,
        nodes: Vec::new(),
        last: Vec::new(),
        format: None,
    };
    let plan = builder.select(&builder.tokens(tree, shift))?;
    let arms: Option<Vec<Arm>> = plan.parts.into_iter().map(arm).collect();
    arms.filter(|arms| !arms.is_empty())
}

fn arm(branch: Shape) -> Option<Arm> {
    let Shape::Group { marks, parts, .. } = branch else {
        return None;
    };
    let mut arm = Arm {
        future: None,
        inside: Vec::new(),
        guarded: false,
    };
    for part in parts {
        let Shape::Code(field, parsed) = part else { return None };
        arm.guarded |= field == Some("condition");
        if field == Some("future") {
            arm.future = Some(parsed);
        } else {
            arm.inside.push(parsed);
        }
    }
    (arm.future.is_some() || FALLBACKS.contains(&marks.as_str())).then_some(arm)
}

/// One run of `select!` tokens: a branch and the tokens after it.
type Branch<'a, 't, 'u> = (Shape, &'a [Tok<'t, 'u>]);

/// Whether two tokens open a `select!` guard: `, if`.
fn opens_guard(pair: &[Tok]) -> bool {
    pair[0].text == "," && pair[1].text == "if"
}

impl<'s> Builder<'s> {
    /// The branches of `select!`, after an optional `biased;`.
    pub(super) fn select(&self, tokens: &[Tok]) -> Option<Plan> {
        let biased = opens_biased(tokens);
        let mut rest = if biased { &tokens[2..] } else { tokens };
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let (branch, after) = self.branch(rest)?;
            parts.push(branch);
            rest = after;
        }
        Some(Plan {
            marks: if biased { "biased" } else { "" },
            parts,
            format: None,
        })
    }

    /// `pattern = future (, if condition)? => handler`, or `else => handler`, up to a `,` or, for
    /// a block handler, to the end of the block.
    fn branch<'a, 't, 'u>(&self, tokens: &'a [Tok<'t, 'u>]) -> Option<Branch<'a, 't, 'u>> {
        let arrow = tokens.iter().position(|token| token.text == "=>")?;
        let (head, after) = (&tokens[..arrow], &tokens[arrow + 1..]);
        let block = after.first().is_some_and(|token| token.text.starts_with('{'));
        let (handler, rest) = after.split_at(if block { 1 } else { self.expression_end(after)? });
        let rest = match rest.first() {
            Some(token) if token.text == "," => &rest[1..],
            _ => rest,
        };
        let mut parts = Vec::new();
        let mut marks = String::new();
        match head.iter().position(|token| token.text == "=") {
            Some(equals) => {
                let tail = &head[equals + 1..];
                let guard = tail.windows(2).position(opens_guard);
                let future = guard.map_or(tail, |at| &tail[..at]);
                parts.push(Shape::Code(Some("pattern"), self.parse(&head[..equals], true)?));
                parts.push(Shape::Code(Some("future"), self.parse(future, false)?));
                if let Some(at) = guard {
                    parts.push(Shape::Code(Some("condition"), self.parse(&tail[at + 2..], false)?));
                }
            }
            None if head.len() == 1 => marks = head[0].text.to_string(),
            None => return None,
        }
        parts.push(Shape::Code(Some("value"), self.parse(handler, false)?));
        let (start, _) = span(head)?;
        let (_, end) = span(handler)?;
        Some((
            Shape::Group {
                kind: "select_branch",
                span: (start, end),
                marks,
                parts,
            },
            rest,
        ))
    }

    /// Where a handler that is not a block ends: at the first `,` up to which it reads as one
    /// expression, since the generic arguments of a path hold commas too.
    fn expression_end(&self, after: &[Tok]) -> Option<usize> {
        let commas = after.iter().enumerate().filter(|(_, token)| token.text == ",");
        let mut ends = commas.map(|(at, _)| at).chain([after.len()]);
        ends.find(|end| self.parse(&after[..*end], false).is_some())
    }
}
