//! Javadoc comments: read as a flat run of tokens, then written again within the width.
mod blocks;
mod lexer;
mod token;
mod writer;

use super::input::newlines;
use token::Kind;
use writer::Writer;

const WIDTH: usize = 100;

/// Whether a tag's name is followed by a letter outside of ASCII, where runtimes disagree on the end of a word.
pub fn is_ambiguous(comment: &str) -> bool {
    !comment.is_ascii()
        && comment
            .char_indices()
            .filter(|(_, sign)| matches!(sign, '<' | '{'))
            .any(|(at, _)| {
                let name = comment[at + 1..].trim_start_matches(['/', '@']);
                let rest = name.trim_start_matches(|sign: char| sign.is_ascii_alphanumeric() || sign == '_');
                rest.len() < name.len() && rest.starts_with(|sign: char| !sign.is_ascii())
            })
}

/// The comment as it is laid out from a column; unchanged when its tags do not match.
pub fn formatted(comment: &str, column: usize) -> String {
    let Some(tokens) = lexer::tokens(comment) else {
        return comment.to_string();
    };
    let mut writer = Writer::new(column);
    for token in &tokens {
        writer.write(token);
        if token.kind == Kind::End {
            break;
        }
    }
    on_one_line(&writer.text, column).unwrap_or(writer.text)
}

fn on_one_line(text: &str, column: usize) -> Option<String> {
    let inner = text.strip_prefix("/**\n")?.trim_start_matches(' ').strip_prefix("* ")?;
    let (line, rest) = inner.split_once('\n')?;
    if rest.trim_start_matches(' ') != "*/" || line.contains(['\r', '\u{85}', '\u{2028}', '\u{2029}']) {
        return None;
    }
    if line.is_empty() {
        return Some("/** */".to_string());
    }
    let is_only_tag = line.starts_with('@') && line != "@hide";
    let has_room = newlines::width(line) + column + "/**  */".len() <= WIDTH;
    (has_room && !is_only_tag).then(|| format!("/** {line} */"))
}
