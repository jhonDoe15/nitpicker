//! The globs knip writes in its plugins, as picomatch reads them with `dot: true`: braces (nested, with empty
//! alternatives), `*`, `**` segments, `?`, character classes and the `?() *() +() @()` extglobs. `!()` extglobs are
//! refused, and so is every form picomatch reads differently from this translation (ranges, single-element braces,
//! bare groups, globstars inside braces or extglobs, POSIX or escaped classes, `.` and `..` segments), so a caller can
//! leave such a pattern to knip.
use regex::Regex;
use std::path::Path;
use walkdir::WalkDir;

#[cfg(test)]
mod tests;

pub struct Glob {
    regex: Regex,
    base: String,
    depth: Option<usize>,
}

impl Glob {
    pub fn new(pattern: &str) -> Option<Glob> {
        if refused(pattern) {
            return None;
        }
        let chars: Vec<char> = pattern.chars().collect();
        let mut body = String::new();
        translate(&chars, &mut 0, &mut body, None)?;
        let regex = Regex::new(&format!("^(?:{body})$")).ok()?;
        let base = literal_base(pattern);
        let rest = &pattern[base.len()..];
        let depth = if rest.contains("**") {
            None
        } else {
            Some(rest.matches('/').count() + 1)
        };
        Some(Glob {
            regex,
            base: base.trim_end_matches('/').to_string(),
            depth,
        })
    }

    pub fn matches(&self, path: &str) -> bool {
        self.regex.is_match(path)
    }
}

fn refused(pattern: &str) -> bool {
    let segments = pattern.split('/');
    pattern.is_empty()
        || pattern.ends_with('/')
        || pattern.contains("//")
        || pattern.contains("..")
        || segments.clone().any(|segment| segment == ".")
        || pattern.starts_with('/')
        || pattern.contains("[:")
        || pattern.contains("&&")
        || pattern.contains("--]")
        || (pattern.starts_with('!') && !pattern.starts_with("!("))
}

/// Files under `dir` that match any of `patterns`, as `/`-separated paths relative to `dir`, sorted (knip's order is
/// not specified); a `!` pattern excludes what it matches and a trailing production `!` is dropped, as knip's glob
/// reads them. Folders named `node_modules` and the `.git` folder of `dir` (but for its `hooks`) are not entered, and
/// symbolic links are not files, like tinyglobby with knip's options. `None` when a pattern cannot be read.
pub fn find_files(dir: &Path, patterns: &[String]) -> Option<Vec<String>> {
    let patterns: Vec<&str> = patterns
        .iter()
        .map(|pattern| pattern.strip_suffix('!').unwrap_or(pattern))
        .collect();
    let (negated, positive): (Vec<&str>, Vec<&str>) = patterns
        .iter()
        .partition(|pattern| pattern.starts_with('!') && !pattern.starts_with("!("));
    let globs: Vec<Glob> = positive
        .iter()
        .map(|pattern| Glob::new(pattern))
        .collect::<Option<_>>()?;
    let ignores: Vec<Glob> = negated
        .iter()
        .map(|pattern| Glob::new(&pattern[1..]))
        .collect::<Option<_>>()?;
    let mut found = std::collections::BTreeSet::new();
    for glob in &globs {
        let start = if glob.base.is_empty() {
            dir.to_path_buf()
        } else {
            dir.join(&glob.base)
        };
        let mut walk = WalkDir::new(&start).min_depth(1);
        if let Some(depth) = glob.depth {
            walk = walk.max_depth(depth);
        }
        let entries = walk
            .into_iter()
            .filter_entry(|entry| !skipped(dir, entry.path(), entry.file_type().is_dir()));
        for entry in entries.flatten() {
            let Ok(relative) = entry.path().strip_prefix(dir) else {
                continue;
            };
            let relative = relative.to_string_lossy().replace('\\', "/");
            let ignored = ignores.iter().any(|glob| glob.matches(&relative));
            if entry.file_type().is_file() && !ignored && globs.iter().any(|glob| glob.matches(&relative)) {
                found.insert(relative);
            }
        }
    }
    Some(found.into_iter().collect())
}

fn skipped(dir: &Path, path: &Path, is_dir: bool) -> bool {
    let git = dir.join(".git");
    path.file_name().is_some_and(|name| name == "node_modules")
        || (path.parent() == Some(git.as_path()) && !(is_dir && path.file_name().is_some_and(|name| name == "hooks")))
}

fn literal_base(pattern: &str) -> &str {
    let special = pattern
        .find(['*', '?', '[', '{', '(', '!', '\\', '+', '@'])
        .unwrap_or(pattern.len());
    match pattern[..special].rfind('/') {
        Some(slash) => &pattern[..=slash],
        None => "",
    }
}

/// Writes the regex for `chars[*at..]` into `out` until `stop` (`}` or `)`) or the end; `None` for what picomatch
/// would read differently than this translation.
fn translate(chars: &[char], at: &mut usize, out: &mut String, stop: Option<char>) -> Option<()> {
    while *at < chars.len() {
        let char = chars[*at];
        if Some(char) == stop {
            return Some(());
        }
        if (char == ',' && stop == Some('}')) || (char == '|' && stop == Some(')')) {
            out.push('|');
            *at += 1;
            continue;
        }
        let next = chars.get(*at + 1).copied();
        match char {
            '\\' => {
                let escaped = next.filter(|escaped| !escaped.is_ascii_alphanumeric())?;
                out.push_str(&regex::escape(&escaped.to_string()));
                *at += 2;
            }
            '*' if next == Some('*') => globstar(chars, at, out, stop)?,
            '*' if next == Some('(') => extglob(chars, at, out, "*")?,
            '*' => {
                out.push_str("[^/]*");
                *at += 1;
            }
            '?' if next == Some('(') => extglob(chars, at, out, "?")?,
            '+' if next == Some('(') => extglob(chars, at, out, "+")?,
            '@' if next == Some('(') => extglob(chars, at, out, "")?,
            '!' if next == Some('(') => return None,
            '(' | ')' => return None,
            '/' if stop == Some(')') => return None,
            '?' => {
                out.push_str("[^/]");
                *at += 1;
            }
            '[' => class(chars, at, out)?,
            '{' => {
                if !real_brace(chars, *at) {
                    return None;
                }
                *at += 1;
                out.push_str("(?:");
                translate(chars, at, out, Some('}'))?;
                if chars.get(*at) != Some(&'}') {
                    return None;
                }
                out.push(')');
                *at += 1;
            }
            _ => {
                out.push_str(&regex::escape(&char.to_string()));
                *at += 1;
            }
        }
    }
    if stop.is_some() { None } else { Some(()) }
}

/// A brace with a comma at its own depth; ranges and single-element braces read differently in picomatch.
fn real_brace(chars: &[char], open: usize) -> bool {
    let mut depth = 0;
    let mut comma = false;
    for (index, char) in chars.iter().enumerate().skip(open) {
        match char {
            '{' => depth += 1,
            '}' if depth == 1 => {
                let inner: String = chars[open + 1..index].iter().collect();
                return comma && !inner.contains("..");
            }
            '}' => depth -= 1,
            ',' if depth == 1 => comma = true,
            _ => {}
        }
    }
    false
}

fn globstar(chars: &[char], at: &mut usize, out: &mut String, stop: Option<char>) -> Option<()> {
    let previous = if *at == 0 { None } else { Some(chars[*at - 1]) };
    if stop.is_some() || matches!(previous, Some('{' | ',' | '(' | '|')) {
        return None;
    }
    let starts_segment = previous.is_none_or(|char| char == '/');
    let after = chars.get(*at + 2).copied();
    *at += 2;
    if starts_segment && after == Some('/') {
        out.push_str("(?:[^/]*(?:/[^/]*)*/)?");
        *at += 1;
    } else if starts_segment && after.is_none() {
        out.push_str(".*");
    } else {
        out.push_str("[^/]*");
    }
    Some(())
}

fn extglob(chars: &[char], at: &mut usize, out: &mut String, quantifier: &str) -> Option<()> {
    *at += 2;
    out.push_str("(?:");
    translate(chars, at, out, Some(')'))?;
    if chars.get(*at) != Some(&')') {
        return None;
    }
    *at += 1;
    out.push(')');
    out.push_str(quantifier);
    Some(())
}

fn class(chars: &[char], at: &mut usize, out: &mut String) -> Option<()> {
    let close = (*at + 2..chars.len()).find(|&index| chars[index] == ']')?;
    let mut inner: String = chars[*at + 1..close].iter().collect();
    if inner.contains('\\') || inner.contains("--") {
        return None;
    }
    if let Some(rest) = inner.strip_prefix('!') {
        inner = format!("^{rest}");
    }
    out.push('[');
    out.push_str(&inner.replace('[', "\\[").replace('/', ""));
    out.push(']');
    *at = close + 1;
    Some(())
}
