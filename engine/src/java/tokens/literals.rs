//! Where a comment or a string literal ends, in Java and in Kotlin, whose comments nest and whose strings hold code.
use super::char_length;

const RAW: &str = "\"\"\"";

/// The end of a `/* */` comment that starts at `index`. Kotlin's nest.
pub fn block_comment_end(source: &str, index: usize, kotlin: bool) -> usize {
    let bytes = source.as_bytes();
    let (mut at, mut depth) = (index, 0);
    while at + 1 < bytes.len() {
        match &bytes[at..at + 2] {
            b"/*" => {
                depth += usize::from(kotlin || depth == 0);
                at += 2;
            }
            b"*/" => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return at;
                }
            }
            _ => at += 1,
        }
    }
    source.len()
}

#[derive(Clone, Copy)]
enum Mode {
    /// Between quotes, up to the end of the line.
    Plain,
    /// Between triple quotes.
    Raw,
    /// In a `${}` of a Kotlin string, with the number of braces open inside it.
    Code(usize),
}

/// The end of the string literal or text block that starts at `index`. A plain string that is left open ends before
/// the line break, and takes every string around it along.
pub fn string_end(source: &str, index: usize, kotlin: bool) -> usize {
    let bytes = source.as_bytes();
    let opened = |at: usize| {
        if source[at..].starts_with(RAW) {
            (Mode::Raw, at + RAW.len())
        } else {
            (Mode::Plain, at + 1)
        }
    };
    let (mode, mut at) = opened(index);
    let mut stack = vec![mode];
    while at < bytes.len() {
        let Some(mode) = stack.last_mut() else { return at };
        let template = kotlin && bytes[at..].starts_with(b"${");
        match (mode, bytes[at]) {
            (Mode::Plain, b'\n') => return at,
            (Mode::Plain, b'\\') => at += escape_length(source, at),
            (Mode::Raw, b'\\') if !kotlin => at += escape_length(source, at),
            (Mode::Plain | Mode::Raw, b'$') if template => {
                stack.push(Mode::Code(0));
                at += 2;
            }
            (Mode::Plain, b'"') => {
                stack.pop();
                at += 1;
            }
            (Mode::Raw, b'"') if source[at..].starts_with(RAW) => {
                stack.pop();
                at += bytes[at..].iter().take_while(|byte| **byte == b'"').count();
            }
            (Mode::Code(_), b'"') => {
                let (inner, after) = opened(at);
                stack.push(inner);
                at = after;
            }
            (Mode::Code(depth), b'{') => {
                *depth += 1;
                at += 1;
            }
            (Mode::Code(0), b'}') => {
                stack.pop();
                at += 1;
            }
            (Mode::Code(depth), b'}') => {
                *depth -= 1;
                at += 1;
            }
            (Mode::Code(_), b'\'') => at += char_length(&source[at..]).unwrap_or(1),
            (Mode::Code(_), b'/') if bytes[at..].starts_with(b"//") => {
                at = source[at..].find('\n').map_or(source.len(), |offset| at + offset);
            }
            (Mode::Code(_), b'/') if bytes[at..].starts_with(b"/*") => at = block_comment_end(source, at, true),
            _ => at += 1,
        }
    }
    source.len()
}

/// A backslash and the character after it, whatever it is.
fn escape_length(source: &str, at: usize) -> usize {
    1 + source[at + 1..].chars().next().map_or(1, char::len_utf8)
}
