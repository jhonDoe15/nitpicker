//! The text of a file with its edits applied and the comments between them dropped, on the same number of lines.

pub struct Edit {
    pub start: u32,
    pub end: u32,
    pub text: &'static str,
}

fn push_newlines(out: &mut String, text: &str) {
    out.extend(text.bytes().filter(|byte| *byte == b'\n').map(|_| '\n'));
}

/// Where a comment or, at the first byte of the gap, a `#!` line that starts at `at` ends.
fn comment_end(gap: &str, at: usize) -> Option<usize> {
    let rest = &gap[at..];
    let line = || at + rest.find('\n').unwrap_or(rest.len());
    if rest.starts_with("//") || at == 0 && rest.starts_with("#!") {
        return Some(line());
    }
    if rest.starts_with("/*") {
        return rest[2..].find("*/").map(|end| at + end + 4);
    }
    None
}

fn push_gap(out: &mut String, gap: &str) {
    let mut kept = 0;
    let mut at = 0;
    while let Some(found) = gap[at..].find(['/', '#']) {
        at += found;
        match comment_end(gap, at) {
            Some(end) => {
                out.push_str(&gap[kept..at]);
                push_newlines(out, &gap[at..end]);
                out.push(' ');
                kept = end;
                at = end;
            }
            None => at += 1,
        }
    }
    out.push_str(&gap[kept..]);
}

/// `edits` may name the same place twice: a shorthand property is a key and a value to oxc and one name to TypeScript.
pub fn applied(text: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|edit| edit.start);
    edits.dedup_by_key(|edit| (edit.start, edit.end));
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for Edit {
        start,
        end,
        text: replacement,
    } in edits
    {
        let (start, end) = (start as usize, end as usize);
        push_gap(&mut out, text.get(cursor..start).unwrap_or_default());
        out.push_str(replacement);
        push_newlines(&mut out, &text[start..end]);
        cursor = end;
    }
    push_gap(&mut out, &text[cursor..]);
    out
}
