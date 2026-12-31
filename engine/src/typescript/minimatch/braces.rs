//! brace-expansion 2.1 (MIT): the texts a glob with `{a,b}` or `{1..3}` stands for, as Bash expands them.
const SLASH: char = '\u{10FFF0}';
const OPEN: char = '\u{10FFF1}';
const CLOSE: char = '\u{10FFF2}';
const COMMA: char = '\u{10FFF3}';
const PERIOD: char = '\u{10FFF4}';
const ESCAPES: [(char, char); 5] = [('\\', SLASH), ('{', OPEN), ('}', CLOSE), (',', COMMA), ('.', PERIOD)];
const MAX_RESULTS: usize = 100_000;
const MAX_LENGTH: usize = 4_000_000;

/// The texts of a glob, each once and in order.
pub fn expanded(glob: &str) -> Vec<String> {
    if !has_braces(glob) {
        return vec![glob.to_string()];
    }
    let glob = match glob.strip_prefix("{}") {
        Some(rest) => format!("\\{{\\}}{rest}"),
        None => glob.to_string(),
    };
    let mut seen = rustc_hash::FxHashSet::default();
    let texts = expand(escaped(&glob), true).into_iter().map(|text| unescaped(&text));
    texts.filter(|text| seen.insert(text.clone())).collect()
}

fn has_braces(glob: &str) -> bool {
    glob.split('{').skip(1).any(|body| {
        body.split(['\n', '\r', '\u{2028}', '\u{2029}'])
            .next()
            .is_some_and(|line| line.contains('}'))
    })
}

fn escaped(glob: &str) -> String {
    ESCAPES.iter().fold(glob.to_string(), |text, (plain, stand_in)| {
        text.replace(&format!("\\{plain}"), &stand_in.to_string())
    })
}

fn unescaped(text: &str) -> String {
    let plain = |c: char| {
        ESCAPES
            .iter()
            .find(|(_, stand_in)| *stand_in == c)
            .map_or(c, |(plain, _)| *plain)
    };
    text.chars().map(plain).collect()
}

struct Group<'a> {
    pre: &'a str,
    body: &'a str,
    post: &'a str,
}

/// The first group whose braces balance, or the leftmost one that does when an outer brace stays open.
fn balanced(text: &str) -> Option<Group<'_>> {
    let find = |brace: char, from: usize| text.get(from..).and_then(|rest| rest.find(brace)).map(|at| at + from);
    let mut open = find('{', 0);
    let first = open?;
    let mut close = Some(find('}', first + 1)?);
    let (mut opened, mut innermost, mut found) = (Vec::new(), None::<(usize, usize)>, None);
    let mut at = Some(first);
    while let (Some(here), None) = (at, found) {
        if Some(here) == open {
            opened.push(here);
            open = find('{', here + 1);
        } else if opened.len() == 1 {
            found = opened.pop().zip(close);
        } else {
            if let Some(start) = opened.pop()
                && innermost.is_none_or(|(left, _)| start < left)
            {
                innermost = close.map(|end| (start, end));
            }
            close = find('}', here + 1);
        }
        at = match (open, close) {
            (Some(open), Some(close)) if open < close => Some(open),
            (_, close) => close,
        };
    }
    let (start, end) = found.or(if opened.is_empty() { None } else { innermost })?;
    Some(Group {
        pre: &text[..start],
        body: &text[start + 1..end],
        post: &text[end + 1..],
    })
}

/// `text.split(',')`, with a nested group as part of its member.
fn members(mut text: &str) -> Vec<String> {
    let (mut members, mut carry) = (Vec::new(), String::new());
    loop {
        let group = balanced(text);
        let mut parts: Vec<String> = group
            .as_ref()
            .map_or(text, |group| group.pre)
            .split(',')
            .map(str::to_string)
            .collect();
        parts[0].insert_str(0, &carry);
        let Some(Group { body, post, .. }) = group else {
            members.extend(parts);
            return members;
        };
        let last = parts.pop().unwrap_or_default() + &format!("{{{body}}}");
        members.extend(parts);
        if post.is_empty() {
            members.push(last);
            return members;
        }
        carry = last;
        text = post;
    }
}

fn combined(before: &[String], pre: &str, values: &[String], drop_empty: bool) -> Vec<String> {
    let (mut texts, mut length) = (Vec::new(), 0);
    for (start, value) in before
        .iter()
        .flat_map(|start| values.iter().map(move |value| (start, value)))
    {
        let text = format!("{start}{pre}{value}");
        if drop_empty && text.is_empty() {
            continue;
        }
        length += text.len();
        if texts.len() >= MAX_RESULTS || length > MAX_LENGTH {
            break;
        }
        texts.push(text);
    }
    texts
}

fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_letter(text: &str) -> bool {
    text.len() == 1 && text.as_bytes()[0].is_ascii_alphabetic()
}

/// The values of `1..5`, `a..e` or `1..9..2`, and nothing for a body that is no sequence.
fn sequence(body: &str) -> Option<Vec<String>> {
    let parts: Vec<&str> = body.split("..").collect();
    let (from, to, step) = match parts[..] {
        [from, to] => (from, to, "1"),
        [from, to, step] => (from, to, step),
        _ => return None,
    };
    let letters = is_letter(from) && is_letter(to);
    if !(is_number(step) && (letters || is_number(from) && is_number(to))) {
        return None;
    }
    let value = |text: &str| {
        if letters {
            i64::from(text.as_bytes()[0])
        } else {
            text.parse().unwrap_or(i64::MAX)
        }
    };
    let (first, last) = (value(from), value(to));
    let step = step.parse::<i64>().unwrap_or(i64::MAX).unsigned_abs().max(1);
    let count = usize::try_from(first.abs_diff(last) / step)
        .unwrap_or(MAX_RESULTS)
        .min(MAX_RESULTS - 1);
    let is_padded = |part: &&str| {
        let digits = part.strip_prefix('-').unwrap_or(part);
        digits.len() > 1 && digits.starts_with('0')
    };
    let width = if parts.iter().any(is_padded) {
        from.len().max(to.len())
    } else {
        0
    };
    let texts = (0..=count).map(|nth| {
        let moved = i64::try_from(nth as u64 * step).unwrap_or(i64::MAX);
        let value = if last < first { first - moved } else { first + moved };
        match u8::try_from(value).map(char::from) {
            Ok('\\') if letters => String::new(),
            Ok(letter) if letters => letter.to_string(),
            _ => format!("{value:0width$}"),
        }
    });
    Some(texts.collect())
}

/// Whether `{a},b}` goes on after its first brace: a comma with something behind it, and a later closing brace.
fn reopens(post: &str) -> bool {
    let after = post.match_indices(',').map(|(at, _)| &post[at + 1..]);
    after
        .filter(|rest| !rest.starts_with(','))
        .any(|rest| rest.lines().next().is_some_and(|line| line.contains('}')))
}

fn expand(mut text: String, mut is_top: bool) -> Vec<String> {
    let mut texts = vec![String::new()];
    let (mut drop_empty, mut is_first) = (false, true);
    loop {
        let Some(Group { pre, body, post }) = balanced(&text) else {
            return combined(&texts, &text, &[String::new()], drop_empty);
        };
        let is_last = post.is_empty();
        let rest = post.to_string();
        if pre.ends_with('$') {
            texts = combined(
                &texts,
                &format!("{pre}{{{body}}}"),
                &[String::new()],
                drop_empty && is_last,
            );
            is_first = false;
        } else {
            let sequence = sequence(body);
            if sequence.is_none() && !body.contains(',') {
                if reopens(post) {
                    text = format!("{pre}{{{body}{CLOSE}{post}");
                    is_top = true;
                    continue;
                }
                return combined(&texts, &text, &[String::new()], drop_empty);
            }
            if is_first {
                drop_empty = is_top && sequence.is_none();
                is_first = false;
            }
            let values = sequence.unwrap_or_else(|| alternatives(body));
            texts = combined(&texts, pre, &values, drop_empty && is_last);
        }
        if is_last {
            return texts;
        }
        text = rest;
    }
}

fn alternatives(body: &str) -> Vec<String> {
    let mut members = members(body);
    if let [only] = &members[..] {
        members = expand(only.clone(), false)
            .iter()
            .map(|text| format!("{{{text}}}"))
            .collect();
        if members.len() == 1 {
            return members;
        }
    }
    members
        .into_iter()
        .flat_map(|member| expand(member, false))
        .take(MAX_RESULTS)
        .collect()
}
