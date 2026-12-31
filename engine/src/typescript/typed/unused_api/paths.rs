//! The two path operations of Node the check relies on: `path.posix.join` and `path.posix.matchesGlob`.
pub use crate::typescript::sibling_files::text::dirname;
use crate::typescript::sibling_files::text::wildcard;

/// `path.posix.join(directory, specifier)`.
pub fn join(directory: &str, specifier: &str) -> String {
    let joined = match (directory.is_empty(), specifier.is_empty()) {
        (true, true) => return ".".to_string(),
        (true, false) => specifier.to_string(),
        (false, true) => directory.to_string(),
        (false, false) => format!("{directory}/{specifier}"),
    };
    normalize(&joined)
}

fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let mut out = parts.join("/");
    if out.is_empty() && !absolute {
        out.push('.');
    }
    if trailing && !out.is_empty() {
        out.push('/');
    }
    if absolute { format!("/{out}") } else { out }
}

const MOST_ALTERNATIVES: usize = 256;

/// The globs a glob with alternatives in braces stands for. Braces that are literal or a range (without a comma, or
/// after a `$`) are left in place, and so is a whole glob that stands for more than `MOST_ALTERNATIVES`.
pub fn alternatives(pattern: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![pattern.to_string()];
    while let Some(glob) = open.pop() {
        match first_alternatives(&glob) {
            Some(expanded) => open.extend(expanded.into_iter().rev()),
            None => found.push(glob),
        }
        if found.len() + open.len() > MOST_ALTERNATIVES {
            return vec![pattern.to_string()];
        }
    }
    found
}

fn first_alternatives(pattern: &str) -> Option<Vec<String>> {
    let mut depth = 0;
    let mut cuts: Vec<usize> = Vec::new();
    for (at, sign) in pattern.char_indices() {
        match sign {
            '{' if pattern[..at].ends_with('$') => return None,
            '{' => {
                if depth == 0 {
                    cuts = vec![at];
                }
                depth += 1;
            }
            ',' if depth == 1 => cuts.push(at),
            '}' if depth == 1 && cuts.len() > 1 => {
                let (before, after) = (&pattern[..cuts[0]], &pattern[at + 1..]);
                cuts.push(at);
                let choices = cuts.windows(2).map(|cut| &pattern[cut[0] + 1..cut[1]]);
                return Some(choices.map(|choice| format!("{before}{choice}{after}")).collect());
            }
            '}' if depth > 0 => depth -= 1,
            _ => {}
        }
    }
    None
}

/// A glob the engine can match exactly like Node: literal text, `*`, `?` and `**` as a whole segment that is
/// not the last. Anything else (braces that `alternatives` leaves, classes, extended patterns, escapes, negation, a trailing `**` or
/// slash) is not ported.
pub fn glob_is_supported(pattern: &str) -> bool {
    let last = pattern.rsplit('/').next().unwrap_or_default();
    !pattern.contains(['{', '}', '[', ']', '(', ')', '!', '+', '@', '\\', '#', '?'])
        && pattern
            .split('/')
            .all(|segment| segment == "**" || !segment.contains("**"))
        && last != "**"
        && !last.is_empty()
}

/// Matches a path against a supported glob. A `*` or `?` does not match a leading dot of a segment, and `**`
/// does not cross segments that start with a dot, as in Node.
pub fn glob_matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    segments_match(&pattern, &path)
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => {
            if segments_match(rest, path) {
                return true;
            }
            match path.split_first() {
                Some((first, later)) if !first.starts_with('.') => segments_match(pattern, later),
                _ => false,
            }
        }
        Some((segment, rest)) => match path.split_first() {
            Some((first, later)) => segment_matches(segment, first) && segments_match(rest, later),
            None => false,
        },
    }
}

fn segment_matches(pattern: &str, text: &str) -> bool {
    let magic = pattern.contains(['*', '?']);
    if magic && text.starts_with('.') && !pattern.starts_with('.') {
        return false;
    }
    if magic && text.is_empty() {
        return false;
    }
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    wildcard(&pattern, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_like_node() {
        assert_eq!(join("/a/b", "./c"), "/a/b/c");
        assert_eq!(join("/a/b", "../c/"), "/a/c/");
        assert_eq!(join("/a/b", "./"), "/a/b/");
        assert_eq!(join("/a/b", "."), "/a/b");
        assert_eq!(join("/a", "../../x"), "/x");
        assert_eq!(dirname("/a/b/c.ts"), "/a/b");
    }

    #[test]
    fn braces_with_commas_are_alternatives() {
        assert_eq!(alternatives("/a/*.{svg,png}"), ["/a/*.svg", "/a/*.png"]);
        assert_eq!(alternatives("/{a,b/{c,d}}/*.ts"), ["/a/*.ts", "/b/c/*.ts", "/b/d/*.ts"]);
        assert_eq!(alternatives("/{a,b}.{c,d}"), ["/a.c", "/a.d", "/b.c", "/b.d"]);
        assert_eq!(alternatives("/a{,.test}.ts"), ["/a.ts", "/a.test.ts"]);
        let many = "{a,b}".repeat(9);
        for kept in [
            "/a/*.ts",
            "/a/{b}.ts",
            "/a/{1..3}.ts",
            "/a/{b,c.ts",
            "/a/b}.ts",
            "/${a,b}.ts",
            &many,
        ] {
            assert_eq!(alternatives(kept), [kept]);
        }
    }

    #[test]
    fn matches_simple_globs_like_node() {
        assert!(glob_matches("/a/pages/*.tsx", "/a/pages/home.tsx"));
        assert!(!glob_matches("/a/pages/*.tsx", "/a/pages/deep/home.tsx"));
        assert!(glob_matches("/a/pages/**/*.tsx", "/a/pages/deep/er/home.tsx"));
        assert!(glob_matches("/a/pages/**/*.tsx", "/a/pages/home.tsx"));
        assert!(!glob_matches("/a/pages/*.tsx", "/a/pages/.hidden.tsx"));
        assert!(!glob_matches("/a/**/*.tsx", "/a/.cache/home.tsx"));
        assert!(glob_matches("/a/page?.ts", "/a/page1.ts"));
        assert!(glob_is_supported("/a/**/*.tsx"));
        assert!(!glob_is_supported("/a/{b,c}/*.tsx"));
        assert!(!glob_is_supported("/a/b**/*.tsx"));
        assert!(!glob_is_supported("/a/**"));
        assert!(!glob_is_supported("/a/*/"));
        assert!(!glob_matches("/a/*", "/a/"));
        assert!(!glob_matches("/a/*.ts", "/a/.ts"));
    }
}
