//! The definitions of Java and Kotlin sources, with the types inside of types.
use super::{Layout, MemberNames, Nested, read_header, top_level};
use crate::java::tokens::tokenize;

fn found(source: &str, kotlin: bool, nested: Nested) -> Vec<String> {
    let tokens = tokenize(source, kotlin);
    let layout = Layout::new(&tokens, kotlin);
    let header = read_header(&layout);
    top_level(&layout, &mut MemberNames::default(), header.end, nested)
        .into_iter()
        .map(|found| {
            let owner = found.owner.map(|owner| format!("{owner}.")).unwrap_or_default();
            format!("{} {owner}{}", found.kind.unwrap_or("none"), found.name)
        })
        .collect()
}

#[test]
fn java_types_hold_their_static_members_and_the_types_in_them() {
    let source = "package a;\nclass A { static final int X = 1; int y; static void f() {}\n  class B { static final int Z = 2; }\n  private class C { static final int W = 3; } }";
    assert_eq!(
        found(source, false, Nested::Read),
        ["class A", "const A.X", "function A.f", "const A.B.Z"]
    );
    assert_eq!(found(source, false, Nested::Skipped).len(), 3);
}

#[test]
fn kotlin_files_hold_top_level_members_objects_and_companions() {
    let source = "package a\n\nimport b.C as D\n\nconst val TOP = 1\nvar counter = 2\nfun String.shout() = uppercase()\nobject O { val X = 1\n  override fun f() {} }\nclass K : Base() {\n  val own = 3\n  companion object Named : Keys { const val Q = 4 }\n}\nfun interface Task { fun run() }\ntypealias Names = List<String>";
    assert_eq!(
        found(source, true, Nested::Skipped),
        [
            "const TOP",
            "function shout",
            "class O",
            "const O.X",
            "class K",
            "const K.Q",
            "interface Task",
            "type Names"
        ]
    );
}

#[test]
fn a_companion_carries_the_supertypes_of_its_type_and_its_own() {
    let tokens = tokenize("class K : Base() { companion object : Keys { val Q = 4 } }", true);
    let layout = Layout::new(&tokens, true);
    let members = top_level(&layout, &mut MemberNames::default(), 0, Nested::Skipped);
    assert_eq!(members[1].supertypes.as_deref(), Some(": Base ( )|: Keys"));
}

#[test]
fn platform_declarations_and_destructuring_are_no_definitions() {
    let source = "expect fun now(): Long\nactual class Clock\nval (a, b) = pair\nenum class Color { RED }\nannotation class Mark";
    assert_eq!(found(source, true, Nested::Read), ["enum Color", "type Mark"]);
}

#[test]
fn an_annotation_list_with_a_target_ends_at_its_bracket() {
    assert_eq!(
        found(
            "@file:[JvmName(\"A\") Marked]\npackage a\nval x = 1",
            true,
            Nested::Read
        ),
        ["const x"]
    );
}

#[test]
fn a_kotlin_type_holds_its_companion_before_the_objects_in_it() {
    let source = "class K {\n  object O { const val P = 1 }\n  companion object { const val Q = 2 }\n}\n";
    assert_eq!(
        found(source, true, Nested::Read),
        ["class K", "const K.Q", "const K.O.P"]
    );
}
