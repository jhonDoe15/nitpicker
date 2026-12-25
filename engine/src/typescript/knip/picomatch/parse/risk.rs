//! picomatch's check for repeated extglobs that could backtrack for ever (`analyzeRepeatedExtglob`): such an
//! extglob is written as literal text, or as one character class when every branch is one character.
use super::super::chars;

pub struct Analysis {
    pub risky: bool,
    pub safe: Option<String>,
}

pub fn analyze(body: &str) -> Option<Analysis> {
    let branches: Vec<String> = split_top_level(body)
        .iter()
        .map(|branch| js_trim(branch).to_string())
        .collect();
    if branches.len() > 1
        && (branches.iter().any(String::is_empty)
            || branches
                .iter()
                .any(|branch| branch.chars().all(|c| c == '*' || c == '?'))
            || repeated_prefix_overlap(&branches))
    {
        return Some(Analysis {
            risky: true,
            safe: None,
        });
    }
    let mut safe_chars: Vec<String> = Vec::new();
    let (mut saw_star_sequence, mut combinable) = (false, true);
    for branch in &branches {
        if let Some(chars) = star_sequence_chars(branch) {
            saw_star_sequence = true;
            safe_chars.extend(chars);
            continue;
        }
        if let Some(literal) = simple_branch(branch).filter(|literal| literal.chars().count() == 1) {
            safe_chars.push(literal);
            continue;
        }
        combinable = false;
        if recursion(branch) > 0 {
            return Some(Analysis {
                risky: true,
                safe: None,
            });
        }
    }
    if saw_star_sequence {
        if !combinable {
            return Some(Analysis {
                risky: true,
                safe: None,
            });
        }
        let mut unique: Vec<String> = Vec::new();
        for char in safe_chars {
            if !unique.contains(&char) {
                unique.push(char);
            }
        }
        let source = if unique.len() == 1 {
            chars::escape_regex(&unique[0])
        } else {
            format!(
                "[{}]",
                unique.iter().map(|c| chars::escape_regex(c)).collect::<String>()
            )
        };
        return Some(Analysis {
            risky: true,
            safe: Some(format!("{source}*")),
        });
    }
    Some(Analysis {
        risky: false,
        safe: None,
    })
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

fn split_top_level(input: &str) -> Vec<String> {
    let (mut parts, mut value) = (Vec::new(), String::new());
    let (mut bracket, mut paren, mut quote, mut escaped) = (0, 0, 0, false);
    for ch in input.chars() {
        if escaped {
            value.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            value.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' {
            quote = if quote == 1 { 0 } else { 1 };
            value.push(ch);
            continue;
        }
        if quote == 0 {
            if ch == '[' {
                bracket += 1;
            } else if ch == ']' && bracket > 0 {
                bracket -= 1;
            } else if bracket == 0 {
                if ch == '(' {
                    paren += 1;
                } else if ch == ')' && paren > 0 {
                    paren -= 1;
                } else if ch == '|' && paren == 0 {
                    parts.push(std::mem::take(&mut value));
                    continue;
                }
            }
        }
        value.push(ch);
    }
    parts.push(value);
    parts
}

fn is_plain_branch(branch: &str) -> bool {
    let mut escaped = false;
    for ch in branch.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if "?*+@!()[]{}".contains(ch) {
            return false;
        }
    }
    true
}

/// `normalizeSimpleBranch`.
fn simple_branch(branch: &str) -> Option<String> {
    let mut value = js_trim(branch).to_string();
    while value.starts_with("@(")
        && value.ends_with(')')
        && value.len() > 3
        && !value[2..value.len() - 1].contains(['\\', '(', ')', '[', ']', '{', '}', '|'])
    {
        value = value[2..value.len() - 1].to_string();
    }
    if !is_plain_branch(&value) {
        return None;
    }
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && chars
                .peek()
                .is_some_and(|next| !matches!(next, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        {
            out.push(chars.next()?);
        } else {
            out.push(ch);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn repeated_prefix_overlap(branches: &[String]) -> bool {
    let values: Vec<String> = branches.iter().filter_map(|branch| simple_branch(branch)).collect();
    for (i, a) in values.iter().enumerate() {
        for b in &values[i + 1..] {
            let Some(char) = a.chars().next() else { continue };
            let same = |text: &str| text.chars().all(|c| c == char);
            if !same(a) || !same(b) {
                continue;
            }
            if a == b || a.starts_with(b.as_str()) || b.starts_with(a.as_str()) {
                return true;
            }
        }
    }
    false
}

/// `parseRepeatedExtglob`: kind, body and the index of the closing parenthesis.
fn repeated(pattern: &[char], require_end: bool) -> Option<(char, String, usize)> {
    if !matches!(pattern.first(), Some('+' | '*')) || pattern.get(1) != Some(&'(') {
        return None;
    }
    let (mut bracket, mut paren, mut quote, mut escaped) = (0, 0, 0, false);
    for (i, &ch) in pattern.iter().enumerate().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => quote = if quote == 1 { 0 } else { 1 },
            _ if quote == 1 => {}
            '[' => bracket += 1,
            ']' if bracket > 0 => bracket -= 1,
            _ if bracket > 0 => {}
            '(' => paren += 1,
            ')' => {
                paren -= 1;
                if paren == 0 {
                    if require_end && i != pattern.len() - 1 {
                        return None;
                    }
                    return Some((pattern[0], pattern[2..i].iter().collect(), i));
                }
            }
            _ => {}
        }
    }
    None
}

fn star_sequence_chars(pattern: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = pattern.chars().collect();
    let (mut index, mut found) = (0, Vec::new());
    while index < chars.len() {
        let (kind, body, end) = repeated(&chars[index..], false)?;
        if kind != '*' {
            return None;
        }
        let branches = split_top_level(&body);
        if branches.len() != 1 {
            return None;
        }
        let branch = simple_branch(js_trim(&branches[0])).filter(|branch| branch.chars().count() == 1)?;
        found.push(branch);
        index += end + 1;
    }
    (!found.is_empty()).then_some(found)
}

fn recursion(pattern: &str) -> usize {
    let mut depth = 0;
    let mut value = js_trim(pattern).to_string();
    while let Some((_, body, _)) = repeated(&value.chars().collect::<Vec<_>>(), true) {
        depth += 1;
        value = js_trim(&body).to_string();
    }
    depth
}
