//! PMD's `CommentSizeRule` and `CommentContentRule`, which read a comment line by line.
use super::{Comment, Comments};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::pmd::coded::naming::any_in;
use crate::java::pmd::coded::properties::limit;

/// What Java's `String.trim` takes off.
fn is_blank(sign: char) -> bool {
    sign <= ' '
}

/// PMD's `JavaComment.removeCommentMarkup`.
pub fn without_markup(line: &str) -> &str {
    let line = line.trim_matches(is_blank);
    let line = line.strip_suffix("*/").unwrap_or(line);
    let marks = ["/**", "///", "//", "/*", "*"];
    let mark = marks.iter().find_map(|mark| line.strip_prefix(mark));
    mark.unwrap_or(line).trim_matches(is_blank)
}

fn bare_lines(comment: &Comment) -> impl Iterator<Item = &str> {
    comment.text.lines().map(without_markup)
}

/// A finding `line` lines below the start of a comment, on the node PMD finds there.
fn on_line(ctx: &Ctx, comments: &Comments, (at, line): (usize, usize)) -> Hit {
    let start = comments.grouped[at].start;
    let first = ctx.tree.place(ctx.file, start).0;
    Hit {
        place: Some((first + line, 1)),
        ..hit(comments.node_at(ctx, start))
    }
}

/// How many lines there are from the first line with text to the last one.
fn text_lines(comment: &Comment) -> usize {
    let has_text = |line: &str| !line.is_empty();
    let first = bare_lines(comment).position(has_text);
    let last = bare_lines(comment)
        .enumerate()
        .filter(|(_, line)| has_text(line))
        .last();
    match (first, last) {
        (Some(first), Some((last, _))) => last - first + 1,
        _ => 0,
    }
}

pub fn comment_size(ctx: &Ctx, out: &mut Vec<Hit>) {
    let (most, longest) = (limit(ctx, ("maxLines", 6)), limit(ctx, ("maxLineLength", 80)));
    let comments = Comments::of(ctx.file);
    for (at, comment) in comments.grouped.iter().enumerate() {
        if text_lines(comment) as i64 > most {
            out.push(Hit {
                place: Some(ctx.tree.place(ctx.file, comment.start)),
                message: Some("Comment is too large: Too many lines".to_string()),
                ..hit(comments.node_at(ctx, comment.start))
            });
        }
        let long = bare_lines(comment)
            .enumerate()
            .filter(|(_, line)| line.encode_utf16().count() as i64 > longest);
        out.extend(long.map(|(line, _)| Hit {
            message: Some("Comment is too large: Line too long".to_string()),
            ..on_line(ctx, &comments, (at, line))
        }));
    }
}

pub fn comment_content(ctx: &Ctx, out: &mut Vec<Hit>) {
    let written = ctx.property("forbiddenRegex").unwrap_or("idiot|jerk");
    let Some(forbidden) = any_in(written) else { return };
    let comments = Comments::of(ctx.file);
    for (at, comment) in comments.grouped.iter().enumerate() {
        let lines = bare_lines(comment).enumerate();
        let found = lines.filter(|(_, line)| forbidden.is_match(line).unwrap_or(false));
        out.extend(found.map(|(line, _)| Hit {
            message: Some("Line matches forbidden content regex ({0})".to_string()),
            args: vec![written.to_string()],
            ..on_line(ctx, &comments, (at, line))
        }));
    }
}
