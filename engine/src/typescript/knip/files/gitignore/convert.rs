//! knip's `parseAndConvertGitignorePatterns`: `.gitignore` lines into picomatch globs relative to the file's folder,
//! or to the workspace (`ancestor` is the way down to it) for a file above the workspace.
use crate::typescript::knip::picomatch::js_trim;

/// `(negated, glob)` per line; `None` when the way down holds a character that makes knip's regular expression
/// read differently than this port, or a `.` that would meet a character outside the BMP.
pub fn patterns(text: &str, ancestor: Option<&str>) -> Option<Vec<(bool, String)>> {
    if ancestor.is_some_and(|down| down.contains(['+', '*', '?', '(', ')', '[', ']', '{', '}', '^', '$', '|', '\\'])) {
        return None;
    }
    if ancestor.is_some_and(|down| down.contains('.')) && text.chars().any(|char| u32::from(char) > 0xFFFF) {
        return None;
    }
    let mut out = Vec::new();
    for line in lines(text) {
        if js_trim(line).is_empty() || line.starts_with('#') {
            continue;
        }
        let unescaped = if line.starts_with("\\#") { &line[1..] } else { line };
        let pattern = js_trim(unescaped);
        let kept = match ancestor {
            Some(down) => match strip_ancestor(pattern, down) {
                Some(stripped) => Some(stripped),
                None if pattern.starts_with("/**/") => Some(pattern[1..].to_string()),
                None if pattern.starts_with("!/**/") => Some(format!("!{}", &pattern[2..])),
                None if pattern.starts_with('/') || pattern.starts_with("!/") => None,
                None => Some(pattern.to_string()),
            },
            None => Some(pattern.to_string()),
        };
        if let Some(kept) = kept {
            out.push(convert(&kept));
        }
    }
    Some(out)
}

/// `text.split(/\r?\n/)`.
fn lines(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

/// `pattern.replace(/^(!?\/?)(<down>)/, '$1')` when it matches, with `.` in `down` matching any character but a
/// line break, and the optional `!` and `/` tried greedily first.
fn strip_ancestor(pattern: &str, down: &str) -> Option<String> {
    for (bang, slash) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut rest = pattern;
        let mut lead = String::new();
        if bang {
            let Some(after) = rest.strip_prefix('!') else { continue };
            rest = after;
            lead.push('!');
        }
        if slash {
            let Some(after) = rest.strip_prefix('/') else { continue };
            rest = after;
            lead.push('/');
        }
        let mut chars = rest.chars();
        let mut matched = true;
        for expected in down.chars() {
            match chars.next() {
                Some(found) if expected == found => {}
                Some(found) if expected == '.' && !matches!(found, '\n' | '\r' | '\u{2028}' | '\u{2029}') => {}
                _ => {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            return Some(format!("{lead}{}", chars.as_str()));
        }
    }
    None
}

/// `convertGitignoreToPicomatchIgnorePatterns`.
fn convert(pattern: &str) -> (bool, String) {
    let negated = pattern.starts_with('!');
    let mut pattern = if negated { &pattern[1..] } else { pattern };
    pattern = pattern.strip_suffix('/').unwrap_or(pattern);
    pattern = pattern.strip_prefix("*/**/").unwrap_or(pattern);
    if pattern == "*" || pattern == "**" {
        return (negated, pattern.to_string());
    }
    let converted = match pattern.strip_prefix('/') {
        Some(anchored) => anchored.to_string(),
        None if pattern.starts_with("**/") => pattern.to_string(),
        None => format!("**/{pattern}"),
    };
    (negated, converted)
}
