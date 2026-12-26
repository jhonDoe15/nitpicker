//! tinyglobby 0.2.17's `glob` with knip's options (`absolute`, `dot`, no symbolic links, no folder expansion): the
//! crawl starts at the folder all globs share, skips folders no glob can reach or an ignore glob matches, and keeps
//! files a glob matches and no ignore glob does.
use super::paths::{join, normalize, posix_relative};
use crate::typescript::knip::picomatch::scan::scan;
use crate::typescript::knip::picomatch::{Matcher, Options};

struct Partial {
    parts: Vec<(String, Matcher)>,
}

/// Absolute paths of the files under `cwd` matching `patterns` but no `ignore` glob; `None` when a glob reaches
/// outside `cwd` or cannot be matched exactly.
pub fn glob(cwd: &str, patterns: &[String], ignore: &[String]) -> Option<Vec<String>> {
    if cwd.contains(['(', ')', '[', ']', '{', '}', '*', '?', '|', '\\', '!', '+', '@']) {
        return None;
    }
    let mut root = Root {
        path: cwd.to_string(),
        common: None,
    };
    let mut ignores = Vec::new();
    for pattern in ignore {
        if !pattern.is_empty() && (!pattern.starts_with('!') || pattern[1..].starts_with('(')) {
            ignores.push(normalize_pattern(pattern, cwd, &mut root, true)?);
        }
    }
    let mut matches = Vec::new();
    for pattern in patterns {
        if pattern.is_empty() {
            continue;
        }
        if !pattern.starts_with('!') || pattern[1..].starts_with('(') {
            matches.push(normalize_pattern(pattern, cwd, &mut root, false)?);
        } else if !pattern[1..].starts_with('!') || pattern[2..].starts_with('(') {
            ignores.push(normalize_pattern(&pattern[1..], cwd, &mut root, true)?);
        }
    }
    let opts = Options::new(true, true);
    let matcher: Vec<Matcher> = matches.iter().map(|p| Matcher::new(p, opts)).collect::<Option<_>>()?;
    let ignorer: Vec<Matcher> = ignores.iter().map(|p| Matcher::new(p, opts)).collect::<Option<_>>()?;
    let partial: Vec<Partial> = matches.iter().map(|p| partial(p, opts)).collect::<Option<_>>()?;
    let crawl_root = root.path.replace('\\', "");
    if crawl_root != cwd && !crawl_root.starts_with(&format!("{cwd}/")) {
        return None;
    }
    let mut found = Vec::new();
    let crawler = Crawler {
        start: cwd.len() + 1,
        matcher: &matcher,
        ignorer: &ignorer,
        partial: &partial,
    };
    crawler.walk(&crawl_root, &mut found)?;
    Some(found)
}

struct Root {
    path: String,
    common: Option<Vec<String>>,
}

/// `normalizePattern` with `expandDirectories: false`.
fn normalize_pattern(pattern: &str, cwd: &str, root: &mut Root, is_ignore: bool) -> Option<String> {
    if pattern.contains('\0') {
        return None;
    }
    let mut result = pattern.strip_suffix('/').unwrap_or(pattern).to_string();
    let unescaped: String = strip_escaping_backslashes(&result);
    result = if unescaped.starts_with('/') {
        posix_relative(cwd, &result)
    } else {
        normalize(&result)
    };
    if result.starts_with("..") || result.starts_with("/..") {
        return None;
    }
    if is_ignore {
        return Some(result);
    }
    let parts = split(&result);
    let common = root.common.get_or_insert_with(|| parts.clone()).clone();
    let mut next: Vec<String> = Vec::new();
    for i in 0..common.len().min(parts.len()) {
        let part = &parts[i];
        if part == "**" && parts.get(i + 1).is_none_or(String::is_empty) {
            next.pop();
            break;
        }
        let dynamic = {
            let scanned = scan(part, false);
            scanned.is_glob || scanned.negated
        };
        if i == parts.len() - 1 || *part != common[i] || dynamic {
            break;
        }
        next.push(part.clone());
    }
    root.path = if next.is_empty() {
        cwd.to_string()
    } else {
        next.iter().fold(cwd.to_string(), |path, part| join(&path, part))
    };
    root.common = Some(next);
    Some(result)
}

/// `pattern.replace(/\\(?=[()[\]{}!*+?@|])/g, '')`.
fn strip_escaping_backslashes(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    for (at, char) in chars.iter().enumerate() {
        if *char == '\\' && chars.get(at + 1).is_some_and(|next| "()[]{}!*+?@|".contains(*next)) {
            continue;
        }
        out.push(*char);
    }
    out
}

/// `splitPattern`: picomatch's scanned parts, or the whole pattern.
fn split(pattern: &str) -> Vec<String> {
    let parts = scan(pattern, true).parts;
    if parts.is_empty() {
        vec![pattern.to_string()]
    } else {
        parts
    }
}

fn partial(pattern: &str, opts: Options) -> Option<Partial> {
    let parts = split(pattern);
    Some(Partial {
        parts: parts
            .into_iter()
            .map(|part| Matcher::new(&part, opts).map(|m| (part, m)))
            .collect::<Option<_>>()?,
    })
}

struct Crawler<'a> {
    start: usize,
    matcher: &'a [Matcher],
    ignorer: &'a [Matcher],
    partial: &'a [Partial],
}

impl Crawler<'_> {
    fn walk(&self, dir: &str, found: &mut Vec<String>) -> Option<()> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Some(());
        };
        let mut folders = Vec::new();
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name().into_string().ok()?;
            let path = join(dir, &name);
            let relative = &path[self.start.min(path.len())..];
            if kind.is_file() {
                if any(self.matcher, relative)? && !any(self.ignorer, relative)? {
                    found.push(path.clone());
                }
            } else if kind.is_dir() {
                let skipped = (relative != "." && !self.reachable(relative)?) || any(self.ignorer, relative)?;
                if !skipped {
                    folders.push(path);
                }
            }
        }
        for folder in folders {
            self.walk(&folder, found)?;
        }
        Some(())
    }

    /// tinyglobby's `getPartialMatcher`: whether a glob could still match below the folder `input`.
    fn reachable(&self, input: &str) -> Option<bool> {
        let input_parts: Vec<&str> = input.split('/').collect();
        for pattern in self.partial {
            let min = input_parts.len().min(pattern.parts.len());
            let mut j = 0;
            while j < min {
                let (part, matcher) = &pattern.parts[j];
                if part.contains('/') {
                    return Some(true);
                }
                if !matcher.is_match(input_parts[j])? {
                    break;
                }
                if part == "**" {
                    return Some(true);
                }
                j += 1;
            }
            if j == input_parts.len() {
                return Some(true);
            }
        }
        Some(false)
    }
}

fn any(matchers: &[Matcher], path: &str) -> Option<bool> {
    for matcher in matchers {
        if matcher.is_match(path)? {
            return Some(true);
        }
    }
    Some(false)
}
