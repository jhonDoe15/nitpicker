use super::DanglingRawPointer;
use crate::rust::rules::{lines, messages};

const NONE: [usize; 0] = [];

fn body(text: &str) -> String {
    format!("fn f(x: u8) {{\n    let mut v = vec![1u8];\n    let p = v.as_ptr();\n{text}\n}}\n")
}

fn found(text: &str) -> Vec<usize> {
    lines(&DanglingRawPointer, "src/a.rs", &body(text))
}

#[test]
fn each_change_that_frees_or_moves_the_buffer_is_reported() {
    for change in [
        "v.push(x);",
        "v.extend_from_slice(&[x]);",
        "v.reserve(10);",
        "v.insert(0, x);",
        "drop(v);",
        "v = Vec::new();",
    ] {
        assert_eq!(
            found(&format!("    {change}\n    let y = unsafe {{ *p }};")),
            [5],
            "{change}"
        );
    }
    let said = messages(&DanglingRawPointer, &body("    v.push(x);\n    unsafe { *p };"));
    assert!(said[0].contains("`v.push(..)` on line 4"), "{said:?}");
}

#[test]
fn each_use_through_the_pointer_is_reported() {
    for used in [
        "unsafe { *p.add(0) }",
        "unsafe { p.read() }",
        "unsafe { std::slice::from_raw_parts(p, 1) }",
        "unsafe { std::ptr::read(p) }",
    ] {
        assert_eq!(found(&format!("    v.push(x);\n    let y = {used};")), [5], "{used}");
    }
    let external = "extern \"C\" { fn take(p: *const u8); }\nfn f() {\n    let mut s = String::new();\n\
        let p = s.as_ptr();\n    s.push('a');\n    unsafe { take(p) };\n}\n";
    assert_eq!(lines(&DanglingRawPointer, "src/a.rs", external), [6]);
}

#[test]
fn uses_that_do_not_read_and_pointers_taken_again_pass() {
    for after in [
        "    v.push(x);\n    assert_eq!(v.as_ptr(), p);\n    println!(\"{p:?}\");",
        "    v.push(x);\n    let p = v.as_ptr();\n    unsafe { *p };",
        "    unsafe { *p };\n    v.push(x);",
        "    let n = v.len();\n    v.truncate(0);\n    unsafe { *p };",
        "    let w = v;\n    unsafe { *p };",
        "    if x == 0 {\n        v.push(x);\n    } else {\n        unsafe { *p };\n    }",
        "    if x == 0 {\n        v.push(x);\n        return;\n    }\n    unsafe { *p };",
    ] {
        assert_eq!(found(after), NONE, "{after}");
    }
}

#[test]
fn a_change_in_one_branch_is_reported_when_the_use_follows() {
    assert_eq!(
        found("    if x == 0 {\n        v.push(x);\n    }\n    unsafe { *p };"),
        [7]
    );
}

#[test]
fn room_set_aside_and_owners_that_are_not_growable_pass() {
    let room = "fn f() {\n    let mut v = Vec::with_capacity(8);\n    let p = v.as_mut_ptr();\n    v.push(1);\n\
        unsafe { *p };\n}\n";
    assert_eq!(lines(&DanglingRawPointer, "src/a.rs", room), NONE);
    let reserved = "fn f() {\n    let mut v = Vec::new();\n    v.reserve(8);\n    let p = v.as_mut_ptr();\n\
        v.push(1);\n    unsafe { *p };\n}\n";
    assert_eq!(lines(&DanglingRawPointer, "src/a.rs", reserved), NONE);
    let slice =
        "fn f(a: &[u8], b: &[u8]) {\n    let mut v = a;\n    let p = v.as_ptr();\n    v = b;\n    unsafe { *p };\n}\n";
    assert_eq!(lines(&DanglingRawPointer, "src/a.rs", slice), NONE);
}

#[test]
fn a_pointer_cast_or_moved_along_is_followed_and_a_method_that_stores_it_is_not_a_use() {
    for taken in ["v.as_ptr() as *const u8", "unsafe { v.as_ptr().add(1) }"] {
        let text = format!(
            "fn f() {{\n    let mut v = vec![1u8];\n    let p = {taken};\n    v.push(1);\n    unsafe {{ *p }};\n}}\n"
        );
        assert_eq!(lines(&DanglingRawPointer, "src/a.rs", &text), [5], "{taken}");
    }
    assert_eq!(found("    v.push(x);\n    slot.write(p);"), NONE);
}
