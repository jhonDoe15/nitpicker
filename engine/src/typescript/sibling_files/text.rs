//! The string operations of Node the sibling scan relies on, done on the same terms: UTF-16 order, `path.resolve`,
//! `String.prototype.replace` with a string pattern, and `path.posix.matchesGlob` for the globs it can match.
use crate::project::glob::Globs;
use std::cmp::Ordering;

/// JavaScript's default sort order: UTF-16 code units. An ASCII text sorts the same by its bytes.
pub fn utf16_order(left: &str, right: &str) -> Ordering {
    if left.is_ascii() || right.is_ascii() {
        return left.cmp(right);
    }
    left.encode_utf16().cmp(right.encode_utf16())
}

/// `path.resolve(base, specifier)` for an absolute `base`: no trailing slash, `.` and `..` folded.
pub fn resolve(base: &str, specifier: &str) -> String {
    let base = if specifier.starts_with('/') { "" } else { base };
    let mut path = String::with_capacity(base.len() + specifier.len() + 1);
    for part in base.split('/').chain(specifier.split('/')) {
        match part {
            "" | "." => {}
            ".." => path.truncate(path.rfind('/').unwrap_or(0)),
            other => {
                path.push('/');
                path.push_str(other);
            }
        }
    }
    if path.is_empty() {
        path.push('/');
    }
    path
}

pub fn dirname(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(at) => &path[..at],
        None => ".",
    }
}

/// `path.relative(from, to)` for two resolved absolute paths, with `/` between segments.
pub fn relative(from: &str, to: &str) -> String {
    fn parts(path: &str) -> impl Iterator<Item = &str> {
        path.split('/').filter(|part| !part.is_empty())
    }
    let shared = parts(from)
        .zip(parts(to))
        .take_while(|(left, right)| left == right)
        .count();
    let ups = std::iter::repeat_n("..", parts(from).count() - shared);
    ups.chain(parts(to).skip(shared)).collect::<Vec<&str>>().join("/")
}

/// `target.replace('*', middle)`: the first `*` only, with the `$` patterns of a replacement string.
pub fn replace_first_star(target: &[u16], middle: &[u16]) -> Vec<u16> {
    let star = u16::from(b'*');
    let Some(at) = target.iter().position(|unit| *unit == star) else {
        return target.to_vec();
    };
    let (before, after) = (&target[..at], &target[at + 1..]);
    let mut out = before.to_vec();
    let dollar = u16::from(b'$');
    let mut index = 0;
    while index < middle.len() {
        let unit = middle[index];
        let next = middle.get(index + 1).copied();
        match (unit == dollar, next.map(u32::from).and_then(char::from_u32)) {
            (true, Some('$')) => out.push(dollar),
            (true, Some('&')) => out.push(star),
            (true, Some('`')) => out.extend_from_slice(before),
            (true, Some('\'')) => out.extend_from_slice(after),
            _ => {
                out.push(unit);
                index += 1;
                continue;
            }
        }
        index += 2;
    }
    out.extend_from_slice(after);
    out
}

/// Whether `glob_matches` reads the glob as Node does: literal text, `*` and `?` in a segment, and `**` as a whole
/// segment. Not so for `.` segments and `..` after another segment, which Node folds first, and on systems where Node
/// matches wildcards without case, a wildcard segment with letters.
fn glob_is_supported(pattern: &str) -> bool {
    let folds_case = cfg!(any(target_os = "macos", target_os = "windows"));
    let segments: Vec<&str> = pattern.split('/').collect();
    let leading_ups = segments.iter().take_while(|segment| **segment == "..").count();
    !pattern.is_empty()
        && !pattern.contains(['{', '}', '[', ']', '(', ')', '!', '+', '@', '\\', '#'])
        && segments.iter().enumerate().all(|(index, segment)| {
            !segment.is_empty()
                && *segment != "."
                && (*segment != ".." || index < leading_ups)
                && (*segment == "**" || !segment.contains("**"))
                && !(folds_case && segment.contains(['*', '?']) && segment.chars().any(char::is_alphabetic))
        })
}

/// A glob of the project's `exclude`, matched as `path.posix.matchesGlob` does. One written with more than that
/// function's basic form means what nitpicker's own dialect says, in which the option is written.
pub enum Pattern {
    Plain(String),
    Own(Globs),
}

impl Pattern {
    pub fn new(glob: &str) -> Result<Pattern, String> {
        if glob_is_supported(glob) {
            Ok(Pattern::Plain(glob.to_string()))
        } else {
            Globs::new(&[glob]).map(Pattern::Own)
        }
    }

    pub fn is_match(&self, path: &str) -> bool {
        match self {
            Pattern::Plain(glob) => glob_matches(glob, path),
            Pattern::Own(globs) => globs.is_match(path),
        }
    }
}

/// `path.posix.matchesGlob(path, pattern)` for a supported pattern. Wildcards skip segments that start with a
/// dot; a last `**` needs at least one segment.
pub fn glob_matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    segments_match(&pattern, &path)
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", [])) => !path.is_empty() && path.iter().all(|segment| plain(segment)),
        Some((&"**", rest)) => {
            segments_match(rest, path)
                || matches!(path.split_first(), Some((first, later)) if plain(first) && segments_match(pattern, later))
        }
        Some((segment, rest)) => {
            matches!(
                path.split_first(),
                Some((first, later)) if segment_matches(segment, first) && segments_match(rest, later)
            )
        }
    }
}

fn plain(segment: &str) -> bool {
    !segment.is_empty() && !segment.starts_with('.')
}

fn segment_matches(pattern: &str, text: &str) -> bool {
    let magic = pattern.contains(['*', '?']);
    if magic && (text.is_empty() || text == "." || text == ".." || (text.starts_with('.') && !pattern.starts_with('.')))
    {
        return false;
    }
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    wildcard(&pattern, &text)
}

pub fn wildcard(pattern: &[char], text: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => (0..=text.len()).any(|skip| wildcard(rest, &text[skip..])),
        Some(('?', rest)) => !text.is_empty() && wildcard(rest, &text[1..]),
        Some((literal, rest)) => text.first() == Some(literal) && wildcard(rest, &text[1..]),
    }
}
