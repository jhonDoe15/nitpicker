//! picomatch's `scan` for the fields tinyglobby reads: `isGlob`, `negated` and `parts` (with `parts: true`).

pub struct Scan {
    pub is_glob: bool,
    pub negated: bool,
    pub parts: Vec<String>,
}

/// `picomatch.scan(input, { parts })`; `scan_to_end` is picomatch's `parts === true`.
pub fn scan(input: &str, scan_to_end: bool) -> Scan {
    let chars: Vec<char> = input.chars().collect();
    let length = chars.len() as isize - 1;
    let at = |index: isize| {
        if index >= 0 && (index as usize) < chars.len() {
            Some(chars[index as usize])
        } else {
            None
        }
    };
    let mut slashes = Vec::new();
    let (mut index, mut start, mut finished, mut brace_escaped) = (-1isize, 0isize, false, false);
    let (mut is_glob, mut negated, mut braces) = (false, false, 0);
    let mut code: Option<char>;
    macro_rules! advance {
        () => {{
            index += 1;
            at(index)
        }};
    }
    let eos = |index: isize| index >= length;
    while index < length {
        code = advance!();
        if code == Some('\\') {
            code = advance!();
            if code == Some('{') {
                brace_escaped = true;
            }
            continue;
        }
        if brace_escaped || code == Some('{') {
            braces += 1;
            while !eos(index) {
                code = advance!();
                if code.is_none() {
                    break;
                }
                if code == Some('\\') {
                    advance!();
                    continue;
                }
                if code == Some('{') {
                    braces += 1;
                    continue;
                }
                if !brace_escaped && code == Some('.') {
                    code = advance!();
                    if code == Some('.') {
                        is_glob = true;
                        finished = true;
                        if scan_to_end {
                            continue;
                        }
                        break;
                    }
                }
                if !brace_escaped && code == Some(',') {
                    is_glob = true;
                    finished = true;
                    if scan_to_end {
                        continue;
                    }
                    break;
                }
                if code == Some('}') {
                    braces -= 1;
                    if braces == 0 {
                        brace_escaped = false;
                        finished = true;
                        break;
                    }
                }
            }
            if scan_to_end {
                continue;
            }
            break;
        }
        if code == Some('/') {
            slashes.push(index);
            if finished {
                continue;
            }
            if at(index - 1) == Some('.') && index == start + 1 {
                start += 2;
                continue;
            }
            continue;
        }
        let peek = at(index + 1);
        if matches!(code, Some('+' | '@' | '*' | '?' | '!')) && peek == Some('(') {
            is_glob = true;
            finished = true;
            if scan_to_end {
                skip_parens(&mut index, &mut code, &chars, 0);
                continue;
            }
            break;
        }
        if code == Some('*') || code == Some('?') {
            is_glob = true;
            finished = true;
            if scan_to_end {
                continue;
            }
            break;
        }
        if code == Some('[') {
            while !eos(index) {
                let next = advance!();
                if next.is_none() {
                    break;
                }
                if next == Some('\\') {
                    advance!();
                    continue;
                }
                if next == Some(']') {
                    is_glob = true;
                    finished = true;
                    break;
                }
            }
            if scan_to_end {
                continue;
            }
            break;
        }
        if code == Some('!') && index == start {
            negated = true;
            start += 1;
            continue;
        }
        if code == Some('(') {
            is_glob = true;
            if scan_to_end {
                skip_parens(&mut index, &mut code, &chars, 1);
                continue;
            }
            break;
        }
        if is_glob {
            finished = true;
            if scan_to_end {
                continue;
            }
            break;
        }
    }
    let mut parts = Vec::new();
    if scan_to_end {
        let slice = |from: isize, to: usize| chars[from as usize..to.max(from as usize)].iter().collect::<String>();
        let mut previous: Option<isize> = None;
        for &slash in &slashes {
            let from = previous.map_or(start, |p| p + 1);
            let value = slice(from.min(chars.len() as isize), slash as usize);
            if slash >= start {
                parts.push(value);
                previous = Some(slash);
            }
        }
        let from = previous.map_or(start, |p| p + 1).min(chars.len() as isize);
        parts.push(slice(from, chars.len()));
    }
    Scan {
        is_glob,
        negated,
        parts,
    }
}

fn skip_parens(index: &mut isize, code: &mut Option<char>, chars: &[char], mut parens: i32) {
    let length = chars.len() as isize - 1;
    while *index < length {
        *index += 1;
        *code = chars.get(*index as usize).copied();
        match *code {
            None => break,
            Some('\\') => {
                *index += 1;
            }
            Some('(') => parens += 1,
            Some(')') => {
                parens -= 1;
                if parens == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
}
