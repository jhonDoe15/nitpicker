//! The globs knip writes in its plugins, as picomatch reads them with `dot: true`: braces (nested, with empty
//! alternatives), `*`, `**` segments, `?`, character classes and the `?() *() +() @()` extglobs. `!()` extglobs are
//! refused, so a caller can leave such a pattern to knip.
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
        let chars: Vec<char> = pattern.chars().collect();
        let mut body = String::new();
        translate(&chars, &mut 0, &mut body, None)?;
        let regex = Regex::new(&format!("^(?:{body})$")).ok()?;
        let base = literal_base(pattern);
        let rest = &pattern[base.len()..];
        let depth = if rest.contains("**") { None } else { Some(rest.matches('/').count() + 1) };
        Some(Glob { regex, base: base.trim_end_matches('/').to_string(), depth })
    }

    pub fn matches(&self, path: &str) -> bool {
        self.regex.is_match(path)
    }
}

/// Files under `dir` that match any of `patterns`, as `/`-separated paths relative to `dir`, sorted; folders named
/// `node_modules` and the `.git` folder of `dir` are not entered, like knip's glob ignores them. `None` when a
/// pattern cannot be read.
pub fn find_files(dir: &Path, patterns: &[String]) -> Option<Vec<String>> {
    let globs: Vec<Glob> = patterns.iter().map(|pattern| Glob::new(pattern)).collect::<Option<_>>()?;
    let mut found = std::collections::BTreeSet::new();
    for glob in &globs {
        let start = if glob.base.is_empty() { dir.to_path_buf() } else { dir.join(&glob.base) };
        let mut walk = WalkDir::new(&start).min_depth(1);
        if let Some(depth) = glob.depth {
            walk = walk.max_depth(depth);
        }
        let entries = walk.into_iter().filter_entry(|entry| !skipped(dir, entry.path(), entry.file_type().is_dir()));
        for entry in entries.flatten() {
            let Ok(relative) = entry.path().strip_prefix(dir) else { continue };
            let relative = relative.to_string_lossy().replace('\\', "/");
            if is_file(&entry) && globs.iter().any(|glob| glob.matches(&relative)) {
                found.insert(relative);
            }
        }
    }
    Some(found.into_iter().collect())
}

fn skipped(dir: &Path, path: &Path, is_dir: bool) -> bool {
    is_dir && (path.file_name().is_some_and(|name| name == "node_modules") || path == dir.join(".git"))
}

fn is_file(entry: &walkdir::DirEntry) -> bool {
    entry.file_type().is_file()
        || (entry.file_type().is_symlink() && std::fs::metadata(entry.path()).is_ok_and(|meta| meta.is_file()))
}

fn literal_base(pattern: &str) -> &str {
    let special = pattern.find(['*', '?', '[', '{', '(', '!', '\\', '+', '@']).unwrap_or(pattern.len());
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
                let escaped = next?;
                out.push_str(&regex::escape(&escaped.to_string()));
                *at += 2;
            }
            '*' if next == Some('*') => globstar(chars, at, out),
            '*' if next == Some('(') => extglob(chars, at, out, "*")?,
            '*' => {
                out.push_str("[^/]*");
                *at += 1;
            }
            '?' if next == Some('(') => extglob(chars, at, out, "?")?,
            '+' if next == Some('(') => extglob(chars, at, out, "+")?,
            '@' if next == Some('(') => extglob(chars, at, out, "")?,
            '!' if next == Some('(') => return None,
            '?' => {
                out.push_str("[^/]");
                *at += 1;
            }
            '[' => class(chars, at, out)?,
            '{' => {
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

fn globstar(chars: &[char], at: &mut usize, out: &mut String) {
    let starts_segment = *at == 0 || chars[*at - 1] == '/';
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
    if let Some(rest) = inner.strip_prefix('!') {
        inner = format!("^{rest}");
    }
    out.push('[');
    out.push_str(&inner.replace('[', "\\[").replace('/', ""));
    out.push(']');
    *at = close + 1;
    Some(())
}
