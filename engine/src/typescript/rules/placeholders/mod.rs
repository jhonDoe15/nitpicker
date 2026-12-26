//! `no-placeholder-implementation`: code that a comment calls a stand-in for the real work and that is one by its
//! shape. The plugin says whether the file is production code (`production`); the comment phrases are
//! shared/rules/placeholders/placeholder-comments.
mod shapes;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::strings::is_space;
use oxc_ast::Comment;
use regex::Regex;
use shapes::{Shape, stand_in_shape};
use std::sync::LazyLock;

const RULE: &str = "no-placeholder-implementation";
const SUBJECTS: &str = "app|application|implementation|scenario|world";
const REMOTE: &str = "api|network|backend|server|http|database|db";
const STAND_INS: &str = "dummy|mock|mocked|fake|hard-?coded|placeholder|stub";
const STATEMENT_HOLDERS: [&str; 3] = ["BlockStatement", "Program", "SwitchCase"];

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    let b = r"(?-u:\b)";
    let phrases = [
        format!(r"{b}in a real (?:{SUBJECTS}){b}"),
        format!(r"{b}simulat(?:e|es|ing) (?:an? |the )?(?:{REMOTE}){b}"),
        format!(r"{b}simulat(?:e|es|ing) (?:an? |the )?(?:request|delay|latency){b}"),
        format!(r"{b}mock (?:data|implementation|response) for now{b}"),
        format!(r"{b}placeholder implementation{b}"),
        format!(r"{b}replace (?:this |it )?with (?:an? |the |your )?(?:real|actual){b}"),
        format!(r"{b}for now,? (?:we |just |simply )*returns? (?:an? |the |some )?(?:{STAND_INS}){b}"),
    ];
    Regex::new(&format!("(?i){}", phrases.join("|"))).expect("pattern")
});

/// `placeholderPhrase`: the words of a comment that call the code under it a stand-in.
fn placeholder_phrase(value: &str) -> Option<String> {
    let mut collapsed = String::with_capacity(value.len());
    let mut in_space = false;
    for character in value.chars() {
        if is_space(character) {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(character);
            in_space = false;
        }
    }
    PLACEHOLDER.find(&collapsed).map(|found| found.as_str().to_string())
}

/// White space as the compiler's scanner skips it: JavaScript's, and U+0085 and U+200B.
fn is_gap(character: char) -> bool {
    is_space(character) || matches!(character, '\u{85}' | '\u{200b}')
}

/// Where the first token after `end` starts, skipping white space and the other comments.
fn token_after(text: &str, comments: &[Comment], end: u32) -> Option<u32> {
    let mut at = end as usize;
    loop {
        at = text[at..]
            .find(|character: char| !is_gap(character))
            .map_or(text.len(), |offset| at + offset);
        match comments.iter().find(|comment| comment.span.start as usize == at) {
            Some(comment) => at = comment.span.end as usize,
            None => break,
        }
    }
    (at < text.len()).then_some(at as u32)
}

/// Where the token before `start` ends, skipping white space and the other comments; none before the first token.
fn token_end_before(text: &str, comments: &[Comment], start: u32, first_token: u32) -> Option<u32> {
    let mut at = start as usize;
    loop {
        at = text[..at].trim_end_matches(is_gap).len();
        match comments.iter().rev().find(|comment| comment.span.end as usize == at) {
            Some(comment) => at = comment.span.start as usize,
            None => break,
        }
    }
    (at as u32 > first_token).then_some(at as u32)
}

/// `getNodeByRangeIndex`: the deepest node whose range holds the offset.
fn node_at(view: &View, index: u32) -> Option<Node<'_>> {
    view.nodes()
        .filter(|node| node.start() <= index && index < node.end())
        .last()
}

fn statement_at(view: &View, index: u32) -> Option<Node<'_>> {
    let inner = node_at(view, index)?;
    std::iter::once(inner).chain(inner.ancestors()).find(|node| {
        node.parent()
            .is_some_and(|parent| STATEMENT_HOLDERS.contains(&parent.kind()))
    })
}

struct Tokens<'f> {
    text: &'f str,
    comments: &'f [Comment],
    first_token: u32,
}

struct Found<'v> {
    node: Node<'v>,
    shape: Shape,
}

impl Tokens<'_> {
    fn line(&self, context: &Context, offset: u32) -> u32 {
        let _ = self;
        context.file.lines.line(offset)
    }

    fn char_at(&self, offset: u32) -> Option<char> {
        self.text[offset as usize..].chars().next()
    }
}

fn is_template(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("TemplateLiteral") || node.is("TemplateElement"))
}

/// The value of a one-character punctuator token at `start`, `None` for the template parts that start or end with it.
fn punctuator(view: &View, tokens: &Tokens, start: u32) -> Option<char> {
    let character = tokens.char_at(start)?;
    (matches!(character, '{' | '}') && !is_template(node_at(view, start))).then_some(character)
}

/// `standInAt`: the stand-in statement around the token at `inside` that starts (or ends) where the token does.
fn stand_in_at<'v>(view: &'v View, inside: u32, edge: &Edge) -> Option<Found<'v>> {
    let statement = statement_at(view, inside)?;
    let shape = stand_in_shape(statement)?;
    let edge_matches = match edge {
        Edge::Start(start) => statement.start() == *start,
        Edge::End(end) => statement.end() == *end,
    };
    edge_matches.then_some(Found { node: statement, shape })
}

enum Edge {
    Start(u32),
    End(u32),
}

fn empty_function<'v>(view: &'v View, tokens: &Tokens, before_start: Option<u32>, after: u32) -> Option<Found<'v>> {
    let before_start = before_start?;
    if punctuator(view, tokens, before_start) != Some('{') || punctuator(view, tokens, after) != Some('}') {
        return None;
    }
    let block = node_at(view, before_start)?;
    let function = block
        .parent()
        .filter(|parent| block.is("BlockStatement") && is_function(*parent))?;
    Some(Found {
        node: function,
        shape: Shape::Empty,
    })
}

fn last_of_run<'c>(context: &Context, tokens: &Tokens, comments: &'c [Comment], first: usize) -> &'c Comment {
    let mut index = first;
    loop {
        let comment = &comments[index];
        let next_start = tokens.text[comment.span.end as usize..]
            .find(|character: char| !is_gap(character))
            .map(|offset| comment.span.end as usize + offset);
        let next = comments
            .get(index + 1)
            .filter(|next| Some(next.span.start as usize) == next_start);
        match next {
            Some(next) if tokens.line(context, next.span.start) <= tokens.line(context, comment.span.end) + 1 => {
                index += 1;
            }
            _ => return comment,
        }
    }
}

fn stand_in_under<'v>(context: &Context, view: &'v View, tokens: &Tokens, index: usize) -> Option<Found<'v>> {
    let comment = &tokens.comments[index];
    let before_end = token_end_before(tokens.text, tokens.comments, comment.span.start, tokens.first_token);
    let before_start = before_end.map(|end| end - 1);
    if let (Some(end), Some(start)) = (before_end, before_start)
        && tokens.line(context, end) == tokens.line(context, comment.span.start)
        && punctuator(view, tokens, start) != Some('{')
    {
        return stand_in_at(view, start, &Edge::End(end));
    }
    let last = last_of_run(context, tokens, tokens.comments, index);
    let after = token_after(tokens.text, tokens.comments, last.span.end)?;
    if tokens.line(context, after) > tokens.line(context, last.span.end) + 1 {
        return None;
    }
    empty_function(view, tokens, before_start, after).or_else(|| stand_in_at(view, after, &Edge::Start(after)))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if context.setting(&format!("{RULE}.production")) != Some("true") {
        return;
    }
    let file = context.file;
    let comments: &[Comment] = &file.program.comments;
    let first_token = crate::typescript::hashbang(file.text).map_or(0, |line| line.end as u32);
    let tokens = Tokens {
        text: file.text,
        comments,
        first_token,
    };
    let mut reported: Vec<u32> = Vec::new();
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for (index, comment) in comments.iter().enumerate() {
        let span = comment.content_span();
        let Some(phrase) = placeholder_phrase(file.slice(span.start, span.end)) else {
            continue;
        };
        let Some(stand_in) = stand_in_under(context, view, &tokens, index) else {
            continue;
        };
        if reported.contains(&stand_in.node.index) {
            continue;
        }
        reported.push(stand_in.node.index);
        let message = format!(
            "The comment here calls this a stand-in (\"{phrase}\"), and the code is one: {}. Do the real work, or throw an error that says it is not implemented, so that no caller takes the stand-in for a result. Deleting the comment alone leaves the stand-in in place. An exception fits only for demonstration code that never ships.",
            stand_in.shape.text()
        );
        found.push((stand_in.node.start(), stand_in.node.end(), message));
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
