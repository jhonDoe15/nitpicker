//! The classes that descriptors and generic signatures name.
use super::primitive;
use std::collections::BTreeSet;

/// The classes a descriptor or a generic signature names (a field's, a method's, a class's), type arguments and
/// bounds included; type variables and primitives name none. An array of a class names the array type, in every
/// dimension, and the class.
pub(super) fn signature_classes(text: &str, out: &mut BTreeSet<String>) {
    let bytes = text.as_bytes();
    let mut at = 0;
    if bytes.first() == Some(&b'<') {
        at = formals(bytes, 1, out);
    }
    while at < bytes.len() {
        at = match bytes[at] {
            b'(' | b')' | b'^' | b'V' => at + 1,
            _ => type_signature(bytes, at, out),
        };
    }
}

fn formals(bytes: &[u8], mut at: usize, out: &mut BTreeSet<String>) -> usize {
    while at < bytes.len() && bytes[at] != b'>' {
        while at < bytes.len() && bytes[at] != b':' {
            at += 1;
        }
        while bytes.get(at) == Some(&b':') {
            at += 1;
            if matches!(bytes.get(at), Some(b'L' | b'T' | b'[')) {
                at = type_signature(bytes, at, out);
            }
        }
    }
    at + 1
}

fn type_signature(bytes: &[u8], at: usize, out: &mut BTreeSet<String>) -> usize {
    match bytes.get(at) {
        Some(b'L') => class_signature(bytes, at + 1, out),
        Some(b'T') => bytes[at..]
            .iter()
            .position(|byte| *byte == b';')
            .map_or(bytes.len(), |end| at + end + 1),
        Some(b'[') => {
            let dimensions = bytes[at..].iter().take_while(|byte| **byte == b'[').count();
            let end = type_signature(bytes, at + dimensions, out);
            // ArchUnit lists an array type of a class as a dependency target of its own, in every dimension.
            if bytes.get(at + dimensions) == Some(&b'L') {
                let component = String::from_utf8_lossy(&bytes[at + dimensions + 1..end - 1]);
                let component = component.split('<').next().unwrap_or_default().replace('/', ".");
                for depth in 1..=dimensions {
                    out.insert(format!("{}L{component};", "[".repeat(depth)));
                }
            }
            end
        }
        _ => at + 1,
    }
}

/// After the `L` of a class type: `pkg/Outer<Args>.Inner<Args>;` names `pkg.Outer$Inner`.
fn class_signature(bytes: &[u8], mut at: usize, out: &mut BTreeSet<String>) -> usize {
    let mut name = String::new();
    loop {
        let rest = &bytes[at.min(bytes.len())..];
        let length = rest.iter().position(|byte| matches!(byte, b'<' | b';' | b'.'));
        let length = length.unwrap_or(rest.len());
        name.push_str(&String::from_utf8_lossy(&rest[..length]).replace('/', "."));
        at += length;
        if bytes.get(at) == Some(&b'<') {
            at = arguments(bytes, at + 1, out);
        }
        at += 1;
        if bytes.get(at - 1) != Some(&b'.') {
            break;
        }
        name.push('$');
    }
    out.insert(name);
    at
}

/// Reads the type arguments of a class up to the place after their `>`.
fn arguments(bytes: &[u8], mut at: usize, out: &mut BTreeSet<String>) -> usize {
    while at < bytes.len() && bytes[at] != b'>' {
        at = match bytes[at] {
            b'*' => at + 1,
            b'+' | b'-' => type_signature(bytes, at + 1, out),
            _ => type_signature(bytes, at, out),
        };
    }
    at + 1
}

/// A type descriptor as source writes the type: `Ljava/lang/String;` is `java.lang.String`, `[I` is `int[]`.
pub(super) fn descriptor_name(descriptor: &str) -> String {
    let arrays = descriptor.chars().take_while(|letter| *letter == '[').count();
    let rest = &descriptor[arrays..];
    let base = match rest.strip_prefix('L') {
        Some(name) => name.trim_end_matches(';').replace('/', "."),
        None => rest
            .chars()
            .next()
            .map_or(String::new(), |letter| primitive(letter).to_string()),
    };
    format!("{base}{}", "[]".repeat(arrays))
}
