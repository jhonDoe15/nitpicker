//! Macros whose arguments are not a list of expressions, read into the tree as ordinary nodes at
//! their places in the file, so every rule sees them without asking. A macro is known by the last
//! segment of its path.
//!
//! - `select!`: its token tree, marked `biased` after `biased;`, holds a `select_branch` per
//!   branch with the fields `pattern` (a `match_pattern`, as in a `match` arm), `future`,
//!   `condition` (the `if` guard) and `value` (the handler); an `else =>` branch is marked `else`
//!   and has only `value`.
//! - `join!` and `try_join!` after `biased;`: their token tree, marked `biased`, holds the futures
//!   as expressions; without `biased;` they are the plain expression list of any macro.
//! - Format and `log`/`tracing` macros (`format`): each argument is an expression or a
//!   `macro_field`, which holds a `field_identifier` in the field `name` (not a read) and the field
//!   `value`, marked with what joins them: `=` for `name = value` (a named format argument or a
//!   `tracing` field), `:` for `target: value`, and `?` or `%` for `tracing`'s debug and display
//!   sigils, as in `?value` or `name = %value`.
//! - `#[instrument(..)]`: each option is a `macro_field`; `name(..)` holds its own options, as in
//!   `skip(a, b)`.
//!
//! Tokens that do not fit the shape are left as the plain macro arguments are. The tree knows no
//! crates, so a user macro named `select` gets the shape too when its tokens fit it; a rule that
//! cares which macro it is asks `crates::Model::resolve` about the macro's path.
use super::{Builder, Place};
use super::format::{Format, family};
use super::tokens::{Parsed, Tok, span, split};
use tree_sitter::Node as TsNode;

const FIELD: &str = "macro_field";
const SIGILS: &[&str] = &["?", "%"];

/// A part of a shaped token tree.
enum Shape {
    /// A name that is not a read: a `tracing` field, an `#[instrument]` option, a skipped
    /// parameter.
    Name((usize, usize)),
    /// Macro text read as Rust, in the field given.
    Code(Option<&'static str>, Parsed),
    /// A node the grammar has no kind for, over bytes `span`, holding `parts`.
    Group { kind: &'static str, span: (usize, usize), marks: String, parts: Vec<Shape> },
}

/// What a token tree reads as: marks for the tree, its parts, and which part is a format string
/// with the names of the named arguments after it.
struct Plan {
    marks: &'static str,
    parts: Vec<Shape>,
    format: Option<(usize, Vec<String>)>,
}

/// One run of `select!` tokens: a branch and the tokens after it.
type Branch<'a, 't, 'u> = (Shape, &'a [Tok<'t, 'u>]);

/// Whether two tokens open a `select!` guard: `, if`.
fn opens_guard(pair: &[Tok]) -> bool {
    pair[0].text == "," && pair[1].text == "if"
}

/// Whether a token tree opens with `biased;`.
fn opens_biased(tokens: &[Tok]) -> bool {
    tokens.len() > 1 && tokens[0].text == "biased" && tokens[1].text == ";"
}

impl<'s> Builder<'s> {
    /// Reads the token tree of a macro or an attribute (`owner`) in the shape the owner gives it,
    /// if it gives one and the tokens fit it all.
    pub(super) fn shaped(&mut self, owner: TsNode, tree: TsNode, at: Place, shift: isize) -> bool {
        let text: &'s str = self.text;
        let shifted = |byte: usize| (byte as isize + shift).max(0) as usize;
        let path = owner.named_child(0);
        let path = path.map(|path| shifted(path.start_byte())..shifted(path.end_byte()));
        let path = path.and_then(|bytes| text.get(bytes)).unwrap_or_default();
        let name = path.rsplit("::").next().unwrap_or_default().trim();
        let found = || self.tokens(tree, shift);
        let plan = match (owner.kind(), name) {
            ("attribute", "instrument") => {
                self.options(&found()).map(|parts| Plan { marks: "", parts, format: None })
            }
            ("macro_invocation", "select") => self.select(&found()),
            ("macro_invocation", "join" | "try_join") => self.joined(&found()),
            ("macro_invocation", _) => {
                family(name).and_then(|format| self.listed(&found(), format))
            }
            _ => None,
        };
        let Some(plan) = plan else { return false };
        let (field, parent) = at;
        let id = self.add(tree, field, parent, shift);
        for (index, part) in plan.parts.iter().enumerate() {
            let format = plan.format.as_ref().filter(|(place, _)| *place == index);
            self.format = format.map(|(_, named)| named.clone());
            self.emit(part, id);
        }
        self.format = None;
        self.nodes[id as usize].marks = plan.marks.to_string();
        self.close(id);
        true
    }

    fn emit(&mut self, shape: &Shape, parent: u32) {
        match shape {
            Shape::Name(span) => {
                self.push("field_identifier", Some("name"), *span, parent);
            }
            Shape::Code(field, parsed) => {
                if let Some(node) = parsed.node() {
                    self.visit(node, *field, parent, parsed.shift);
                }
            }
            Shape::Group { kind, span, marks, parts } => {
                let id = self.push(*kind, None, *span, parent);
                for part in parts {
                    self.emit(part, id);
                }
                self.nodes[id as usize].marks = marks.clone();
                self.close(id);
            }
        }
    }

    /// The branches of `select!`, after an optional `biased;`.
    fn select(&self, tokens: &[Tok]) -> Option<Plan> {
        let biased = opens_biased(tokens);
        let mut rest = if biased { &tokens[2..] } else { tokens };
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let (branch, after) = self.branch(rest)?;
            parts.push(branch);
            rest = after;
        }
        Some(Plan { marks: if biased { "biased" } else { "" }, parts, format: None })
    }

    /// The futures of `join!` or `try_join!` after `biased;`; None without it, so the arguments
    /// read as any macro's.
    fn joined(&self, tokens: &[Tok]) -> Option<Plan> {
        if !opens_biased(tokens) {
            return None;
        }
        let runs = split(&tokens[2..], ",")?.into_iter();
        let parts = runs.map(|run| Some(Shape::Code(None, self.parse(run, false)?)));
        Some(Plan { marks: "biased", parts: parts.collect::<Option<_>>()?, format: None })
    }

    /// `pattern = future (, if condition)? => handler`, or `else => handler`, up to a `,` or, for
    /// a block handler, to the end of the block.
    fn branch<'a, 't, 'u>(&self, tokens: &'a [Tok<'t, 'u>]) -> Option<Branch<'a, 't, 'u>> {
        let arrow = tokens.iter().position(|token| token.text == "=>")?;
        let (head, after) = (&tokens[..arrow], &tokens[arrow + 1..]);
        let block = after.first().is_some_and(|token| token.text.starts_with('{'));
        let comma = after.iter().position(|token| token.text == ",").unwrap_or(after.len());
        let (handler, rest) = after.split_at(if block { 1 } else { comma });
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
        Some((Shape::Group { kind: "select_branch", span: (start, end), marks, parts }, rest))
    }

    /// The arguments of a format or `log`/`tracing` macro, with the place of its format string.
    fn listed(&self, tokens: &[Tok], format: Format) -> Option<Plan> {
        let mut parts = Vec::new();
        let mut named = Vec::new();
        for run in split(tokens, ",")? {
            let (shape, name) = self.argument(run)?;
            named.extend(name.map(|name| (parts.len(), name)));
            parts.push(shape);
        }
        let code = |index: &usize| matches!(parts[*index], Shape::Code(..));
        let plain: Vec<usize> = (0..parts.len()).filter(code).collect();
        let string = |index: &&usize| match &parts[**index] {
            Shape::Code(_, parsed) => parsed.is_string(),
            _ => false,
        };
        let at = match format {
            Format::At(place) => plain.get(place).filter(string),
            Format::First => plain.iter().find(string),
            Format::Off => None,
        };
        let format = at.map(|at| {
            let after = named.iter().filter(|(index, _)| index > at);
            (*at, after.map(|(_, name)| name.clone()).collect())
        });
        Some(Plan { marks: "", parts, format })
    }

    /// One argument of a format or `log`/`tracing` macro, with its name when it is
    /// `name = value`.
    fn argument(&self, run: &[Tok]) -> Option<(Shape, Option<String>)> {
        if let Some(equals) = run.iter().position(|token| token.text == "=") {
            let (start, end) = span(&run[..equals])?;
            let name = self.text.get(start..end).unwrap_or_default().to_string();
            let field = self.field(run, Some(&run[..equals]), "=", &run[equals + 1..])?;
            return Some((field, Some(name)));
        }
        if SIGILS.contains(&run[0].text) {
            return Some((self.field(run, None, "", run)?, None));
        }
        if run.len() > 2 && run[1].text == ":" && run[0].node.kind() == "identifier" {
            return Some((self.field(run, Some(&run[..1]), ":", &run[2..])?, None));
        }
        Some((Shape::Code(None, self.parse(run, false)?), None))
    }

    /// A `macro_field` over `run`: its name, if any, and its value, which may open with a `?` or
    /// `%` sigil.
    fn field(
        &self,
        run: &[Tok],
        name: Option<&[Tok]>,
        joint: &str,
        value: &[Tok],
    ) -> Option<Shape> {
        let sigil = value.first().map(|token| token.text).filter(|text| SIGILS.contains(text));
        let value = if sigil.is_some() { &value[1..] } else { value };
        let mut parts = Vec::new();
        if let Some(name) = name {
            parts.push(Shape::Name(span(name)?));
        }
        parts.push(Shape::Code(Some("value"), self.parse(value, false)?));
        let marks = [joint, sigil.unwrap_or_default()].into_iter().filter(|mark| !mark.is_empty());
        let marks: Vec<&str> = marks.collect();
        Some(Shape::Group { kind: FIELD, span: span(run)?, marks: marks.join(" "), parts })
    }

    /// The options of `#[instrument(..)]`: `name`, `name = value` and `name(options)`.
    fn options(&self, tokens: &[Tok]) -> Option<Vec<Shape>> {
        split(tokens, ",")?.into_iter().map(|run| self.option(run)).collect()
    }

    fn option(&self, run: &[Tok]) -> Option<Shape> {
        if let Some(equals) = run.iter().position(|token| token.text == "=") {
            return self.field(run, Some(&run[..equals]), "=", &run[equals + 1..]);
        }
        let mut parts = vec![Shape::Name(span(&run[..1])?)];
        match run {
            [_] => {}
            [_, list] if list.text.starts_with('(') => {
                parts.extend(self.options(&self.tokens(list.node, list.shift()))?);
            }
            _ => return None,
        }
        Some(Shape::Group { kind: FIELD, span: span(run)?, marks: String::new(), parts })
    }
}
