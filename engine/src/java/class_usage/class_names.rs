use std::collections::HashSet;

const MAGIC: [u8; 4] = [0xca, 0xfe, 0xba, 0xbe];
const UTF8: u8 = 1;

fn is_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn run_end(text: &[u8], from: usize) -> usize {
    from + text[from..].iter().take_while(|byte| is_part(**byte)).count()
}

fn tokens(text: &[u8], mut found: impl FnMut(&[u8])) {
    let mut at = 0;
    while at < text.len() {
        if !is_start(text[at]) {
            at += 1;
            continue;
        }
        let mut end = run_end(text, at);
        let mut segments = 0;
        while text.get(end) == Some(&b'/') && run_end(text, end + 1) > end + 1 {
            end = run_end(text, end + 1);
            segments += 1;
        }
        if segments > 0 {
            found(&text[at..end]);
        }
        at = end;
    }
}

fn add(names: &mut HashSet<String>, token: &[u8]) {
    names.insert(format!("{}.class", String::from_utf8_lossy(token)));
}

fn constants(bytes: &[u8]) -> Option<Vec<&[u8]>> {
    let number = |at: usize| Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
    let count = number(8)?;
    let mut found = Vec::new();
    let (mut at, mut index) = (10, 1);
    while index < count {
        let tag = *bytes.get(at)?;
        at += 1;
        let size = match tag {
            UTF8 => {
                let length = usize::from(number(at)?);
                let start = (at + 2).min(bytes.len());
                found.push(&bytes[start..(start + length).min(bytes.len())]);
                2 + length
            }
            7 | 8 | 16 | 19 | 20 => 2,
            15 => 3,
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => 4,
            5 | 6 => 8,
            _ => return None,
        };
        at += size;
        index += if tag == 5 || tag == 6 { 2 } else { 1 };
    }
    Some(found)
}

/// The class names a file refers to: from the constant pool of a class file, else from any of its bytes.
pub fn of(bytes: &[u8]) -> HashSet<String> {
    let mut names = HashSet::new();
    let pool = bytes.starts_with(&MAGIC).then(|| constants(bytes)).flatten();
    match pool {
        Some(texts) => texts.into_iter().for_each(|text| {
            tokens(text, |token| {
                add(&mut names, token);
                if token.starts_with(b"L") {
                    add(&mut names, &token[1..]);
                }
            });
        }),
        None => tokens(bytes, |token| {
            (0..3).for_each(|skipped| add(&mut names, &token[skipped.min(token.len())..]));
        }),
    }
    names
}
