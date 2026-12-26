//! Whether knip's gitignore handler may call a workspace file ignored. Every `.gitignore` that can hold a pattern
//! for the file is read (above the workspace up to the git root, `.git/info/exclude`, and the folders down to the
//! file), each line is converted as knip converts it, and a pattern counts when a loose match (dots matched, classes,
//! braces and extglobs taken as matching) says it could match. Negated lines are not read, so `false` is certain.
use std::path::Path;

pub fn may_be_ignored(cwd: &Path, relative: &str) -> bool {
    if relative.split('/').any(|segment| segment == "node_modules") || relative.starts_with(".git/") {
        return true;
    }
    if cwd.join(".git").is_file() {
        return true;
    }
    let mut sources: Vec<(std::path::PathBuf, Option<String>)> = Vec::new();
    if !is_git_root(cwd) {
        for dir in cwd.ancestors().skip(1) {
            let Ok(down) = cwd.strip_prefix(dir) else { return true };
            sources.push((dir.join(".gitignore"), Some(format!("{}/", down.to_string_lossy()))));
            if is_git_root(dir) {
                break;
            }
        }
    }
    sources.push((cwd.join(".git/info/exclude"), None));
    sources.push((cwd.join(".gitignore"), None));
    let read = |file: &Path| match crate::engine::encoding::read_typescript(file) {
        Ok(text) => Some(Some(text)),
        Err(_) if file.exists() => None,
        Err(_) => Some(None),
    };
    for (file, ancestor) in sources {
        let Some(text) = read(&file) else { return true };
        let Some(text) = text else { continue };
        let Some(found) = patterns(&text, ancestor.as_deref()) else {
            return true;
        };
        if found.iter().any(|pattern| loosely_matches(pattern, relative)) {
            return true;
        }
    }
    let segments: Vec<&str> = relative.split('/').collect();
    let mut base = String::new();
    for segment in &segments[..segments.len() - 1] {
        base = if base.is_empty() {
            segment.to_string()
        } else {
            format!("{base}/{segment}")
        };
        let Some(text) = read(&cwd.join(&base).join(".gitignore")) else {
            return true;
        };
        let Some(text) = text else { continue };
        let found = patterns(&text, None).unwrap_or_default();
        if found
            .iter()
            .any(|pattern| loosely_matches(&format!("{base}/{pattern}"), relative))
        {
            return true;
        }
    }
    false
}

fn is_git_root(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// `parseAndConvertGitignorePatterns` of knip without the negated lines; `ancestor` is the way up to the gitignore's
/// folder (`../../`) when it lies above the workspace.
fn patterns(text: &str, ancestor: Option<&str>) -> Option<Vec<String>> {
    if ancestor.is_some_and(|up| up.contains(['+', '*', '?', '(', ')', '[', ']', '{', '}', '^', '$', '|', '\\'])) {
        return None;
    }
    let mut out = Vec::new();
    for line in text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)) {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let stripped = line
            .strip_prefix("\\#")
            .map_or_else(|| line.to_string(), |rest| format!("#{rest}"));
        let mut pattern = js_trim(&stripped).to_string();
        if let Some(up) = ancestor {
            let (negation, body) = pattern
                .strip_prefix('!')
                .map_or(("", pattern.as_str()), |rest| ("!", rest));
            let (slash, body) = body.strip_prefix('/').map_or(("", body), |rest| ("/", rest));
            if let Some(rest) = strip_loose_prefix(body, up) {
                pattern = format!("{negation}{slash}{rest}");
            } else if let Some(rest) = pattern.strip_prefix("/**/") {
                pattern = format!("**/{rest}");
            } else if pattern.starts_with('/') || pattern.starts_with("!/") {
                continue;
            }
        }
        if pattern.starts_with('!') {
            continue;
        }
        out.push(convert(&pattern));
    }
    Some(out)
}

/// `text` without a leading `prefix` read as knip's unescaped regex, where a `.` matches any character.
fn strip_loose_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let mut chars = text.char_indices();
    for expected in prefix.chars() {
        let (_, found) = chars.next()?;
        if expected != '.' && expected != found {
            return None;
        }
    }
    Some(chars.as_str())
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// `convertGitignoreToPicomatchIgnorePatterns` for a pattern that is not negated.
fn convert(pattern: &str) -> String {
    let pattern = pattern.strip_suffix('/').unwrap_or(pattern);
    let pattern = pattern.strip_prefix("*/**/").unwrap_or(pattern);
    if pattern == "*" || pattern == "**" {
        return pattern.to_string();
    }
    match pattern.strip_prefix('/') {
        Some(anchored) => anchored.to_string(),
        None if pattern.starts_with("**/") => pattern.to_string(),
        None => format!("**/{pattern}"),
    }
}

/// Whether picomatch could match `pattern` or `pattern/**` against `path`: `*` and `?` also match a leading dot,
/// and a pattern with any other special character, or an empty, `.` or `..` segment, is taken as matching.
fn loosely_matches(pattern: &str, path: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-/*?~#$%&=,;: ".contains(c);
    let odd_segment = |segment: &str| segment.is_empty() || segment == "." || segment == "..";
    if !pattern.chars().all(plain) || pattern.split('/').any(odd_segment) {
        return true;
    }
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    (1..=path.len()).any(|end| segments_match(&pattern, &path[..end]))
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| segments_match(rest, &path[skip..])),
        Some((first, rest)) => path
            .split_first()
            .is_some_and(|(segment, others)| segment_matches(first, segment) && segments_match(rest, others)),
    }
}

fn segment_matches(pattern: &str, segment: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let segment: Vec<char> = segment.chars().collect();
    let mut table = vec![vec![false; segment.len() + 1]; pattern.len() + 1];
    table[0][0] = true;
    for i in 1..=pattern.len() {
        if pattern[i - 1] == '*' {
            table[i][0] = table[i - 1][0];
        }
        for j in 1..=segment.len() {
            table[i][j] = match pattern[i - 1] {
                '*' => table[i - 1][j] || table[i][j - 1],
                '?' => table[i - 1][j - 1],
                c => table[i - 1][j - 1] && c == segment[j - 1],
            };
        }
    }
    table[pattern.len()][segment.len()]
}
