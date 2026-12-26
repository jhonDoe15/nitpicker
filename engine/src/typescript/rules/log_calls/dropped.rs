//! `no-dropped-log-arguments`: values after a pino message that no placeholder takes, fewer values than
//! placeholders, and winston values its format drops without `format.splat()`.
use super::formats::Splat;
use super::origins::{Library, Logger, Origins};
use super::{each_log_call, is_object_argument, is_primitive_argument, message_text};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::clipped_points;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub const RULE: &str = "no-dropped-log-arguments";
const MAX_VALUE_TEXT: usize = 40;

/// `placeholderCount`: `%s %d %i %f %j %o %O`, not `%%`.
fn placeholder_count(text: &str) -> usize {
    let mut count = 0;
    let mut chars = text.chars();
    while let Some(current) = chars.next() {
        if current != '%' {
            continue;
        }
        let mut lookahead = chars.clone();
        if let Some(next @ ('s' | 'd' | 'i' | 'f' | 'j' | 'o' | 'O' | '%')) = lookahead.next() {
            count += usize::from(next != '%');
            chars = lookahead;
        }
    }
    count
}

fn values_text(text: &str, values: &[Node]) -> String {
    let shown: Vec<String> = values
        .iter()
        .map(|value| {
            let source = &text[value.start() as usize..value.end() as usize];
            format!("`{}`", clipped_points(source, MAX_VALUE_TEXT))
        })
        .collect();
    shown.join(", ")
}

fn structured(scopes: &Scopes, call: Node, logger: &Logger, text: &str) -> Option<String> {
    let arguments: Vec<Node> = call.list("arguments").into_iter().flatten().collect();
    let first = *arguments.first()?;
    let index = if message_text(Some(first)).is_some() {
        0
    } else if is_object_argument(scopes, first) {
        1
    } else {
        return None;
    };
    let message = message_text(arguments.get(index).copied())?;
    let placeholders = placeholder_count(&message);
    let values = &arguments[(index + 1).min(arguments.len())..];
    let library = logger.library.name();
    if values.len() > placeholders && logger.library == Library::Pino {
        let dropped = values_text(text, &values[placeholders..]);
        return Some(format!(
            "{library} drops {dropped}: no placeholder in the message takes it. Pass the values in the fields object first: log.info({{ value }}, 'message'), or add a placeholder per value."
        ));
    }
    (values.len() < placeholders).then(|| {
        format!(
            "The message has {placeholders} placeholder(s) but {} value(s) follow it, so {library} logs the rest as written. Add a value per placeholder, or remove the placeholder.",
            values.len()
        )
    })
}

fn winston(scopes: &Scopes, call: Node, logger: &Logger, text: &str) -> Option<String> {
    let arguments: Vec<Node> = call.list("arguments").into_iter().flatten().collect();
    let message = message_text(arguments.first().copied())?;
    if arguments.len() < 2 || logger.splat != Splat::No {
        return None;
    }
    let placeholders = placeholder_count(&message);
    let meta = arguments[1];
    let dropped: &[Node] = if placeholders > 0 {
        &arguments[1..]
    } else if is_object_argument(scopes, meta) {
        &arguments[2..]
    } else if is_primitive_argument(scopes, meta) {
        &arguments[1..]
    } else {
        &[]
    };
    if dropped.is_empty() {
        return None;
    }
    let values = values_text(text, dropped);
    Some(if placeholders > 0 {
        format!(
            "winston drops {values}: it fills % placeholders only when the logger's format includes format.splat(). Add format.splat() to the logger's format, or pass an object as metadata."
        )
    } else {
        format!(
            "winston drops {values}: only an object after the message is kept, as metadata. Pass the values in an object, or add format.splat() and a placeholder per value."
        )
    })
}

fn visit(origins: &Origins, call: Node, logger: &Logger, text: &str) -> Option<(u32, u32, String)> {
    let message = if logger.library == Library::Winston {
        winston(origins.scopes, call, logger, text)
    } else {
        structured(origins.scopes, call, logger, text)
    }?;
    Some((call.start(), call.end(), message))
}

pub fn check(context: &mut Context) {
    each_log_call(context, RULE, &visit);
}
