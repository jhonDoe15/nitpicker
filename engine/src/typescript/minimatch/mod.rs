//! minimatch 9.0 (ISC) with `dot: true`, as ESLint matches the `files` and `ignores` of a config: another dialect than
//! picomatch. ESLint's own version 10 answers alike but for one thing, which is as in 10 here: a star right beside a
//! group, as in `@(a|b)*`, may match nothing.
mod braces;
mod class;
mod part;
#[cfg(test)]
mod tests;
mod walk;

use crate::typescript::js_regex::JsRegex;
use part::Compared;
pub use walk::files_named;

/// How a segment of a path is compared. The first four are minimatch's shortcuts, which answer for a few names, such
/// as `.ts` for `*.ts`, in another way than the regular expression.
enum Segment {
    AnyDepth,
    Any,
    Ending(String),
    AnyOfLength(usize, String),
    WithDot,
    Hidden,
    Text(String),
    Pattern(JsRegex),
}

pub struct Glob {
    alternatives: Vec<Vec<Segment>>,
    is_negated: bool,
    /// A glob that starts with `#` matches nothing, not even when it is negated.
    is_comment: bool,
}

/// The rest of a glob after `lead`, when nothing in it is special to minimatch's shortcuts.
fn plain_rest(rest: &str) -> Option<String> {
    (!rest.contains(['+', '@', '!', '?', '*', '[', '('])).then(|| rest.to_string())
}

fn shortcut(glob: &str) -> Option<Segment> {
    let after_stars = glob.trim_start_matches('*');
    let after_marks = glob.trim_start_matches('?');
    if after_stars.len() < glob.len() {
        return if after_stars.is_empty() {
            Some(Segment::Any)
        } else if let Some(ending) = plain_rest(after_stars) {
            Some(Segment::Ending(ending))
        } else {
            let after_dot = after_stars.strip_prefix('.')?;
            after_dot.bytes().all(|byte| byte == b'*').then_some(Segment::WithDot)
        };
    }
    if after_marks.len() < glob.len() {
        return plain_rest(after_marks).map(|ending| Segment::AnyOfLength(units(glob), ending));
    }
    let stars = glob.strip_prefix('.')?;
    (!stars.is_empty() && stars.bytes().all(|byte| byte == b'*')).then_some(Segment::Hidden)
}

fn units(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

fn is_dots(name: &str) -> bool {
    matches!(name, "." | "..")
}

impl Segment {
    /// `None` for a glob JavaScript's `RegExp` would reject.
    fn of(glob: &str) -> Option<Segment> {
        if glob == "**" {
            return Some(Segment::AnyDepth);
        }
        Some(match part::compared(glob) {
            Compared::Text(text) => Segment::Text(text),
            Compared::Pattern { source, unicode } => match shortcut(glob) {
                Some(shortcut) => shortcut,
                None => Segment::Pattern(JsRegex::new(&source, if unicode { "u" } else { "" })?),
            },
        })
    }

    fn matches(&self, name: &str) -> Option<bool> {
        Some(match self {
            Segment::AnyDepth => false,
            Segment::Any => !name.is_empty() && !is_dots(name),
            Segment::Ending(ending) => name.ends_with(ending.as_str()),
            Segment::AnyOfLength(length, ending) => {
                units(name) == *length && !is_dots(name) && name.ends_with(ending.as_str())
            }
            Segment::WithDot => !is_dots(name) && name.contains('.'),
            Segment::Hidden => !is_dots(name) && name.starts_with('.'),
            Segment::Text(text) => name == text,
            Segment::Pattern(pattern) => return pattern.test(&name.encode_utf16().collect::<Vec<u16>>()),
        })
    }
}

fn segments(text: &str) -> Vec<&str> {
    let mut segments: Vec<&str> = text.split('/').collect();
    let last = segments.len() - 1;
    let mut at = 0;
    segments.retain(|segment| {
        let is_repeated = segment.is_empty() && at > 0 && at < last;
        at += 1;
        !is_repeated
    });
    segments
}

/// A path that globs are asked about.
pub struct Names<'a>(Vec<&'a str>);

impl<'a> Names<'a> {
    pub fn of(path: &'a str) -> Names<'a> {
        Names(segments(path))
    }
}

/// The segments of a glob, with `**` once in a row and `a/..` left out.
fn tidied(glob: &str) -> Vec<&str> {
    let mut tidy: Vec<&str> = Vec::new();
    for segment in segments(glob) {
        let last = tidy.last().copied();
        if segment == "**" && last == Some("**") {
            continue;
        }
        if segment == ".." && last.is_some_and(|last| !last.is_empty() && !is_dots(last) && last != "**") {
            tidy.pop();
            continue;
        }
        tidy.push(segment);
    }
    if tidy.is_empty() { vec![""] } else { tidy }
}

/// Whether the segments match the names from the first on; a name `''` may be left, for a path that ends with a slash.
fn matches_from(segments: &[Segment], names: &[&str]) -> Option<bool> {
    let Some((segment, segments)) = segments.split_first() else {
        return Some(matches!(names, [] | [""]));
    };
    if !matches!(segment, Segment::AnyDepth) {
        return match names.split_first() {
            Some((name, names)) if segment.matches(name)? => matches_from(segments, names),
            _ => Some(false),
        };
    }
    if segments.is_empty() {
        return Some(!names.is_empty() && !names.iter().any(|name| is_dots(name)));
    }
    let has_fixed_length = !segments.iter().any(|segment| matches!(segment, Segment::AnyDepth));
    let first = match has_fixed_length {
        true => names.len().saturating_sub(segments.len() + 1),
        false => 0,
    };
    if names[..first].iter().any(|name| is_dots(name)) {
        return Some(false);
    }
    for start in first..=names.len() {
        if matches_from(segments, &names[start..])? {
            return Some(true);
        }
        if names.get(start).is_some_and(|name| is_dots(name)) {
            break;
        }
    }
    Some(false)
}

/// Whether the segments can match a name in a folder, as far as the names before the first wildcard and the depth tell.
fn can_be_in(segments: &[Segment], folder: &[&str]) -> bool {
    let has_depth = segments.len() == folder.len() + 1 || segments.len() == folder.len();
    if !has_depth && !segments.iter().any(|segment| matches!(segment, Segment::AnyDepth)) {
        return false;
    }
    let mut named = segments.iter().zip(folder).map_while(|(segment, name)| match segment {
        Segment::Text(text) => Some(text == name),
        _ => None,
    });
    named.all(|is_same| is_same)
}

fn segments_of(glob: &str) -> Option<Vec<Segment>> {
    tidied(glob).into_iter().map(Segment::of).collect()
}

impl Glob {
    /// `None` for a glob ESLint fails on.
    pub fn new(glob: &str) -> Option<Glob> {
        let positive = glob.trim_start_matches('!');
        let is_comment = glob.starts_with('#');
        let texts = if is_comment {
            Vec::new()
        } else {
            braces::expanded(positive)
        };
        Some(Glob {
            alternatives: texts
                .iter()
                .map(|text| segments_of(text))
                .collect::<Option<Vec<Vec<Segment>>>>()?,
            is_negated: (glob.len() - positive.len()) % 2 == 1,
            is_comment,
        })
    }

    /// Whether the glob without its leading `!` can match a path in this folder, given without a slash at its end.
    pub fn can_be_in(&self, Names(folder): &Names) -> bool {
        self.alternatives
            .iter()
            .any(|alternative| can_be_in(alternative, folder))
    }

    /// Whether the glob matches without its leading `!`; `None` when that takes JavaScript too long to tell.
    pub fn matches_flipped(&self, Names(names): &Names) -> Option<bool> {
        for alternative in &self.alternatives {
            if matches_from(alternative, names)? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// Whether the glob as it is written matches, from what `matches_flipped` said.
    pub fn is_hit(&self, flipped: bool) -> bool {
        !self.is_comment && flipped != self.is_negated
    }
}
