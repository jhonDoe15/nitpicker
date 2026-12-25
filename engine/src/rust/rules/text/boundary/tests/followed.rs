use super::reported;

#[test]
fn an_offset_is_followed_through_options_and_branches() {
    let source = r#"
fn package(name: &str) -> (&str, &str) {
    let first = name.find('/');
    let end = if name.starts_with('@') {
        first.and_then(|first| name[first + 1..].find('/').map(|second| first + 1 + second))
    } else {
        first
    };
    end.map_or((name, ""), |end| (&name[..end], &name[end + 1..]))
}
fn armed(name: &str) -> Option<usize> {
    match name.find('/') {
        Some(at) if name.starts_with('@') => name[at + 1..].find('/'),
        other => other,
    }
}
fn wide(name: &str) -> &str {
    let first = name.find('é');
    first.map_or("", |first| &name[first + 1 /* accent */..])
}
fn half(name: &str, other: &str, deep: bool) -> &str {
    let end = if deep { other.find('/') } else { name.find('/') };
    end.map_or("", |end| &name[end + 1 /* half */..])
}
fn head(text: &str) -> &str {
    let body = text.find(" #").map_or(text, |at| &text[..at]);
    let colon = body.char_indices().find(|&(at, c)| c == ':' && at > 0);
    let Some((at, _)) = colon else { return "" };
    &text[at + 1..]
}
fn tail(text: &str) -> &str {
    let body = text.find('#').map_or(text, |at| &text[at..]);
    let Some(at) = body.find(':') else { return "" };
    &text[at + 1 /* tail */..]
}
fn class(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    (0..bytes.len()).rev().find(|at| bytes[*at] == b'.').map(|at| &name[at + 1..])
}
fn any_class(name: &str, other: &[u8]) -> Option<&str> {
    let bytes = name.as_bytes();
    let _ = (0..other.len()).find(|at| other[*at] == b'.').map(|at| &name[at + 1 /* other */..]);
    (0..bytes.len()).find(|at| bytes[*at] > b'.').map(|at| &name[at + 1 /* any */..])
}
fn escaped(text: &str) {
    for (at, _) in text.match_indices("\\u") {
        drop(&text[at + 2..]);
        drop(&text[at + 3..]);
    }
}
"#;
    assert_eq!(
        reported(source),
        [
            "first.map_or(\"\", |first| &name[first + 1 /* accent */..])",
            "end.map_or(\"\", |end| &name[end + 1 /* half */..])",
            "&text[at + 1 /* tail */..]",
            "let _ = (0..other.len()).find(|at| other[*at] == b'.').map(|at| &name[at + 1 /* other */..]);",
            "(0..bytes.len()).find(|at| bytes[*at] > b'.').map(|at| &name[at + 1 /* any */..])",
            "drop(&text[at + 3..]);",
        ]
    );
}

#[test]
fn choices_that_lead_to_choices_are_followed_in_a_moment() {
    let steps: String = (0..60)
        .map(|at| format!("    let a{} = if deep {{ a{at} }} else {{ a{at} }};\n", at + 1))
        .collect();
    let source = format!(
        "fn run(text: &str, deep: bool) {{\n    let a0 = text.find('/');\n{steps}    let Some(at) = a60 else {{ return }};\n    drop(&text[at + 1..]);\n}}\n"
    );
    let started = std::time::Instant::now();
    assert_eq!(reported(&source), ["drop(&text[at + 1..]);"]);
    assert!(started.elapsed().as_secs() < 2, "took {:?}", started.elapsed());
}

#[test]
fn bytes_that_were_compared_on_the_way_are_ascii() {
    let source = r#"
fn arrows(text: &str, from: usize) {
    let (bytes, mut at) = (text.as_bytes(), from);
    while at + 1 < bytes.len() {
        match (bytes[at], bytes[at + 1]) {
            (b'/', b'*') => at = text[at + 2..].find("*/").map_or(bytes.len(), |end| at + end + 4),
            (b'/', other) => drop((other, &text[at + 2 /* half */..])),
            (first, second) if first == second => drop(&text[at + 1 /* any */..]),
            _ => at += 1,
        }
    }
}
fn comments(text: &str, end: usize) {
    let bytes = text.as_bytes();
    let mut reach = end;
    loop {
        while reach < bytes.len() && bytes[reach] == b' ' {
            reach += 1;
        }
        if bytes.get(reach..reach + 2) != Some(b"//") {
            break;
        }
        drop(&text[reach + 3..]);
        reach = text[reach + 2..].find('\n').map_or(bytes.len(), |line| reach + 2 + line);
    }
}
fn word(text: &str) -> &str {
    let bytes = text.as_bytes();
    for (start, byte) in bytes.iter().enumerate() {
        if *byte != b'\'' {
            continue;
        }
        let word = bytes[start + 1..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        if bytes.get(start + 1 + word) == Some(&b'\'') {
            return &text[start + 1..start + 1 + word];
        }
        drop(&text[start + 1..start + 1 + word /* open */]);
    }
    ""
}
fn moved(text: &str, other: usize) {
    let bytes = text.as_bytes();
    let mut at = text.find('a').unwrap_or(0);
    if bytes[at] != b'/' { return; }
    loop {
        drop(&text[at + 1 /* moves later */..]);
        at += 1;
    }
}
fn anew(text: &str, other: usize) {
    let bytes = text.as_bytes();
    let at = text.find('a').unwrap_or(0);
    if bytes.get(at) == Some(&b'/') {
        let at = other * 2;
        drop(&text[at + 1 /* anew */..]);
    }
}
fn unsettled(text: &str, other: usize) {
    let bytes = text.as_bytes();
    let at = other * 2;
    if bytes.get(at) != Some(&b'/') && other > 1 { return; }
    drop(&text[at + 1 /* unsettled */..]);
    if bytes.get(at) != Some(&b'/') { drop(other); }
    drop(&text[at + 1 /* goes on */..]);
    if other > 1 || !(bytes.get(at) == Some(&b'/')) { return; }
    drop(&text[at + 1..]);
}
"#;
    assert_eq!(
        reported(source),
        [
            "(b'/', other) => drop((other, &text[at + 2 /* half */..])),",
            "(first, second) if first == second => drop(&text[at + 1 /* any */..]),",
            "drop(&text[reach + 3..]);",
            "drop(&text[start + 1..start + 1 + word /* open */]);",
            "drop(&text[at + 1 /* moves later */..]);",
            "drop(&text[at + 1 /* anew */..]);",
            "drop(&text[at + 1 /* unsettled */..]);",
            "drop(&text[at + 1 /* goes on */..]);",
        ]
    );
}

#[test]
fn a_last_character_can_be_tested_by_a_helper() {
    let source = r#"
pub fn has_separator(path: &str) -> bool {
    path.ends_with('/') || path.ends_with('\\')
}
fn has_mark(path: &str) -> bool {
    path.ends_with('/') || path.ends_with('é')
}
fn without(path: &str, other: &str) {
    if path.len() > 1 && has_separator(path) { drop(&path[..path.len() - 1]); }
    if has_separator(other) { drop(&path[..path.len() - 1 /* other */]); }
    if has_mark(path) { drop(&path[..path.len() - 1 /* accent */]); }
    if has_separator(path) || other.is_empty() { drop(&path[..path.len() - 1 /* or */]); }
    if elsewhere(path) { drop(&path[..path.len() - 1 /* unknown */]); }
}
"#;
    assert_eq!(
        reported(source),
        [
            "if has_separator(other) { drop(&path[..path.len() - 1 /* other */]); }",
            "if has_mark(path) { drop(&path[..path.len() - 1 /* accent */]); }",
            "if has_separator(path) || other.is_empty() { drop(&path[..path.len() - 1 /* or */]); }",
            "if elsewhere(path) { drop(&path[..path.len() - 1 /* unknown */]); }",
        ]
    );
}

#[test]
fn a_column_leads_back_to_the_start_of_the_line() {
    let source = r#"
fn column(node: Node, other: Node, text: &str) -> usize {
    let point = node.start_position();
    let byte = node.start_byte();
    let end = other.start_byte();
    drop(&text[byte - point.row..byte]);
    drop(&text[end - point.column..end]);
    text[byte - point.column..byte].len()
}
"#;
    assert_eq!(
        reported(source),
        [
            "drop(&text[byte - point.row..byte]);",
            "drop(&text[end - point.column..end]);"
        ]
    );
}

#[test]
fn an_offset_found_in_the_rest_of_the_text_is_put_back() {
    let source = r#"
fn closed(source: &str, i: usize) -> Option<&str> {
    let i = source.find('u').unwrap_or(i);
    let close = source[i..].find('}')? + i;
    Some(&source[close + 1..])
}
fn quoted(s: &str) {
    let mut search = 1;
    while let Some(rel) = s[search..].find("--") {
        let close = search + rel;
        drop(&s[close + 2..]);
        drop(&s[close + 3..]);
        search = close + 2;
    }
}
fn moved(s: &str) {
    let mut from = 0;
    let Some(rel) = s[from..].find('/') else { return };
    from += 1;
    let close = from + rel;
    drop(&s[close + 1 /* moved */..]);
}
fn elsewhere(s: &str, other: &str) {
    let from = 0;
    let Some(rel) = other[from..].find('/') else { return };
    let close = from + rel;
    drop(&s[close + 1 /* elsewhere */..]);
    let Some(rel) = s[from..].find(is_mark) else { return };
    let close = from + rel;
    drop(&s[close + 1 /* any */..]);
}
fn searched(s: &str, mark: u8) {
    let Some(split) = memchr::memchr(b'=', s.as_bytes()) else { return };
    drop(&s[split + 1..]);
    let Some(split) = memchr::memchr(mark, s.as_bytes()) else { return };
    drop(&s[split + 1 /* any mark */..]);
}
"#;
    assert_eq!(
        reported(source),
        [
            "drop(&s[close + 3..]);",
            "drop(&s[close + 1 /* moved */..]);",
            "drop(&s[close + 1 /* elsewhere */..]);",
            "drop(&s[close + 1 /* any */..]);",
            "drop(&s[split + 1 /* any mark */..]);",
        ]
    );
}

#[test]
fn the_common_ways_to_find_and_test_an_offset_are_known() {
    let source = r#"
fn neg_ends(s: &str) { if !s.ends_with('/') { return; } drop(&s[..s.len() - 1]); }
fn while_ends(mut s: &str) { while s.ends_with('/') { s = &s[..s.len() - 1]; } }
fn ends_len(s: &str) { if s.ends_with(".rs") { drop(&s[..s.len() - 3]); } }
fn ends_const(s: &str, x: &str) { if s.ends_with(x) { drop(&s[..s.len() - x.len()]); } }
fn slash(p: &str) -> bool { p.ends_with('/') }
fn two_idx(s: &str, k: usize) { let b = s.as_bytes(); if b[k] == b'/' && b[k + 1] == b'/' { drop(&s[k + 2..]); } }
fn arm_get(s: &str, k: usize) { let b = s.as_bytes(); match b.get(k) { Some(b'/') => drop(&s[k + 1..]), _ => {} } }
fn let_get(s: &str, k: usize) { let b = s.as_bytes(); if let Some(b'/') = b.get(k) { drop(&s[k + 1..]); } }
fn copied(s: &str, k: usize) { let b = s.as_bytes(); if b.get(k).copied() == Some(b'/') { drop(&s[k + 1..]); } }
fn matches_get(s: &str, k: usize) { let b = s.as_bytes(); if matches!(b.get(k), Some(b'/' | b'.')) { drop(&s[k + 1..]); } }
fn matches_neg(s: &str, k: usize) { let b = s.as_bytes(); if !matches!(b[k], b'/' | b'.') { return; } drop(&s[k + 1..]); }
fn neg_and(s: &str, k: usize) { let b = s.as_bytes(); if b[k] != b'/' && b[k] != b'.' { return; } drop(&s[k + 1..]); }
fn is_digit(s: &str, k: usize) { let b = s.as_bytes(); if b[k].is_ascii_digit() { drop(&s[k + 1..]); } }
fn else_branch(s: &str, k: usize) { let b = s.as_bytes(); if b[k] != b'/' { drop(0); } else { drop(&s[k + 1..]); } }
fn right_and(s: &str, k: usize) -> bool { let b = s.as_bytes(); b[k] == b'/' && s[k + 1..].is_empty() }
fn from_step(s: &str) { let Some(a) = s.find('(') else { return }; let Some(b) = s[a + 1..].find(')') else { return }; drop(&s[a + 1..a + 1 + b]); drop(&s[a + 1 + b + 1..]); }
fn from_step2(s: &str) { let a = s.find('(').unwrap(); let b = s[a..].find(')').unwrap(); drop(&s[a + b + 1..]); }
fn from_step3(s: &str) { let a = s.find('(').unwrap() + 1; let b = a + s[a..].find(')').unwrap(); drop(&s[a..b]); drop(&s[b + 1..]); }
fn from_len(s: &str) { let a = s.find("::").unwrap(); let b = s[a + 2..].find("::").map(|i| i + a + 2).unwrap(); drop(&s[b + 2..]); }
fn or_else(s: &str) { let a = s.find('/').or_else(|| s.find('.')).unwrap(); drop(&s[a + 1..]); }
fn or(s: &str) { let a = s.find('/').or(s.find('.')).unwrap(); drop(&s[a + 1..]); }
fn some_if(s: &str) { let a = if s.len() > 3 { Some(s.find('/').unwrap()) } else { None }; a.map(|a| &s[a + 1..]); }
fn some_and(s: &str) -> bool { s.find('/').is_some_and(|a| s[a + 1..].is_empty()) }
fn is_ascii_arr(s: &str) { let a = s.find(['/', '.']).unwrap(); drop(&s[a + 1..]); }
fn while_let(s: &str) { let mut i = 0; while let Some(r) = s[i..].find('/') { let a = i + r; drop(&s[i..a]); i = a + 1; drop(&s[i..]); } }
fn while_let_inline(s: &str) { let mut i = 0; while let Some(r) = s[i..].find('/') { drop(&s[i + r + 1..]); i += r + 1; } }
fn filter_ch(s: &str) { for (a, _) in s.char_indices().filter(|(_, c)| *c == '/') { drop(&s[a + 1..]); } }
fn cl_eq(s: &str) { let a = s.find(|c| c == '/' || c == '.').unwrap(); drop(&s[a + 1..]); }
fn turned(text: &str) {
    let mut rest = text;
    loop {
        let Some(at) = rest.find("::: ") else { break };
        if at > 0 && rest.as_bytes()[at - 1] == b':' {
            rest = &rest[at + 4..];
            continue;
        }
        rest = &rest[at + 4..];
    }
}
fn arms(text: &str, mut at: usize) {
    let bytes = text.as_bytes();
    while at < bytes.len() {
        match bytes[at] {
            b'x' => at += 2,
            b'.' => drop(&text[at + 1..]),
            _ => {}
        }
        if bytes[at] != b'/' { at += 5; } else { drop(&text[at + 1..]); }
        at += 1;
    }
}
"#;
    assert_eq!(reported(source), [""; 0]);
}

#[test]
fn many_earlier_checks_are_read_in_a_moment() {
    let checks: String = (0..100)
        .map(|at| format!("if bytes[at] != b'a' {{ work({at}); }}\nif x{at} {{ continue; }}\ndrop(&text[at + 1..]);\n"))
        .collect();
    let source = format!(
        "fn run(text: &str, mut at: usize) {{ let bytes = text.as_bytes(); for pass in 0..9 {{\n{checks}}} }}\n"
    );
    let started = std::time::Instant::now();
    assert_eq!(reported(&source).len(), 100);
    assert!(started.elapsed().as_secs() < 3, "took {:?}", started.elapsed());
}
