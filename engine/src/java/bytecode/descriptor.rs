//! The parts of ASM's `Type` the frame analysis needs: argument counts and value sizes of descriptors.

/// The number of stack slots of the type a descriptor starts with: 2 for `long` and `double`, 0 for `void`.
pub fn size(desc: &str) -> u8 {
    match desc.as_bytes().first() {
        Some(b'J' | b'D') => 2,
        Some(b'V') => 0,
        _ => 1,
    }
}

/// The descriptors of the arguments of a method descriptor, like `Type.getArgumentTypes`. A descriptor that is not
/// one still gives a list, with `""` for a part that is not a type.
pub fn arguments(desc: &str) -> Vec<&str> {
    let bytes = desc.as_bytes();
    let mut found = Vec::new();
    let mut at = 1;
    while at < bytes.len() && bytes[at] != b')' {
        let start = at;
        while bytes.get(at) == Some(&b'[') {
            at += 1;
        }
        if bytes.get(at) == Some(&b'L') {
            at = bytes[at..]
                .iter()
                .position(|byte| *byte == b';')
                .map_or(bytes.len(), |end| at + end);
        }
        at = (at + 1).min(bytes.len());
        found.push(desc.get(start..at).unwrap_or(""));
    }
    found
}

/// `Type.getArgumentCount`.
pub fn argument_count(desc: &str) -> usize {
    arguments(desc).len()
}

/// The descriptor of the return type, like `Type.getReturnType`.
pub fn returns(desc: &str) -> &str {
    desc.rfind(')').and_then(|close| desc.get(close + 1..)).unwrap_or("")
}

/// The class name of an object type descriptor (`Lp/Name;`), like `Type.getInternalName` for `Type.OBJECT`.
pub fn object_name(desc: &str) -> Option<&str> {
    desc.strip_prefix('L')?.strip_suffix(';')
}

/// The parameter part of a method descriptor, with its parentheses.
pub fn parameters(desc: &str) -> &str {
    &desc[..desc.find(')').map_or(0, |close| close + 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_arguments() {
        assert_eq!(
            arguments("(I[[JLjava/lang/String;[Lp/A;D)V"),
            ["I", "[[J", "Ljava/lang/String;", "[Lp/A;", "D"]
        );
        assert_eq!(argument_count("()V"), 0);
        assert_eq!(returns("(I)[J"), "[J");
        assert_eq!((size("J"), size("[J"), size("V"), size("Lp/A;")), (2, 1, 0, 1));
    }
}
