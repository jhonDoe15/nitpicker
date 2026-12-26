//! What the model takes from the code of a method.
use crate::java::types::classfile::pool::Pool;
use crate::java::types::compiled::width;

/// Whether a method's code has no instruction that returns (`ireturn` to `return`) and one that throws (`athrow`):
/// SpotBugs ends a path at a call to it. Code that only loops forever does not count.
pub(super) fn always_throws(code: &[u8]) -> bool {
    let mut pc = 0;
    let mut throws = false;
    while pc < code.len() {
        if (0xac..=0xb1).contains(&code[pc]) {
            return false;
        }
        throws |= code[pc] == 0xbf;
        let Some(length) = width(code, pc) else {
            return false;
        };
        pc += length;
    }
    throws
}

/// The parameter names javac reads from the local variable table of a method's code: one per parameter, `arg<n>`
/// for a parameter the table does not name; empty without a table.
pub(in crate::java::types::classfile) fn local_names(
    locals: &[(u16, u16)],
    descriptor: &[u8],
    is_static: bool,
    pool: &Pool,
) -> Vec<String> {
    if locals.is_empty() {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut slot = u16::from(!is_static);
    let mut at = 1;
    while at < descriptor.len() && descriptor[at] != b')' {
        let mut array = false;
        while descriptor[at] == b'[' {
            array = true;
            at += 1;
        }
        let wide = !array && matches!(descriptor[at], b'J' | b'D');
        if descriptor[at] == b'L' {
            while at < descriptor.len() && descriptor[at] != b';' {
                at += 1;
            }
        }
        at += 1;
        let found = locals
            .iter()
            .find(|(register, _)| *register == slot)
            .and_then(|(_, name)| pool.utf8(*name));
        names.push(found.map_or_else(
            || format!("arg{}", names.len()),
            |name| String::from_utf8_lossy(name).into_owned(),
        ));
        slot += if wide { 2 } else { 1 };
    }
    names
}

#[cfg(test)]
mod tests {
    use super::always_throws;

    #[test]
    fn code_that_throws_and_has_no_return_instruction_always_throws() {
        // new, dup, invokespecial, athrow
        assert!(always_throws(&[0xbb, 0, 1, 0x59, 0xb7, 0, 2, 0xbf]));
        // a branch to a throw, and a return
        assert!(!always_throws(&[0x2a, 0xc7, 0, 4, 0xbf, 0xb1]));
        // the operand of sipush looks like `return`, but is no instruction
        assert!(always_throws(&[0x11, 0xb1, 0xb1, 0xbf]));
        // a loop that never ends: invokestatic, goto back to it
        assert!(!always_throws(&[0xb8, 0, 1, 0xa7, 0xff, 0xfd]));
        // no code, and code cut short inside a tableswitch
        assert!(!always_throws(&[]));
        assert!(!always_throws(&[0xbf, 0xaa]));
    }
}
