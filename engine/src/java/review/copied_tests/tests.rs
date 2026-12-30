use super::bodies::{TestBody, read};
use crate::java::tokens::tokenize;

fn each<T>(text: &str, kotlin: bool, pick: impl Fn(&TestBody) -> T) -> Vec<T> {
    let tokens = tokenize(text, kotlin);
    read(&tokens, kotlin).iter().map(pick).collect()
}

fn names(text: &str, kotlin: bool) -> Vec<String> {
    each(text, kotlin, |test| test.name.to_string())
}

fn shapes(text: &str, kotlin: bool) -> Vec<String> {
    each(text, kotlin, |test| test.shape.clone())
}

const NONE: [&str; 0] = [];

#[test]
fn finds_a_test_under_a_fully_qualified_annotation() {
    assert_eq!(
        names("class A { @org.junit.jupiter.api.Test void a() { f(); } }", false),
        ["a"]
    );
}

#[test]
fn keeps_other_annotations_in_the_shape_but_not_display_names() {
    let text = "@DisplayName(\"x\") @Test @Tag(\"slow\") void a() { f(1); }";
    assert_eq!(shapes(text, false), ["@ Test @ Tag ( <lit> ) | f ( <lit> ) ;"]);
}

#[test]
fn takes_no_field_and_no_method_without_a_body() {
    assert_eq!(names("class A { @Test public int count; }", false), NONE);
    assert_eq!(names("abstract class A { @Test abstract void a(); }", false), NONE);
}

#[test]
fn finds_no_test_where_the_file_ends_after_the_annotation_or_the_parameters() {
    assert_eq!(names("@Test", false), NONE);
    assert_eq!(names("@Test void a(", false), NONE);
}

#[test]
fn gives_a_test_with_an_unclosed_body_an_empty_body() {
    assert_eq!(shapes("class A { @Test void a() { f();", false), ["@ Test | "]);
    assert_eq!(shapes("test(\"adds\") { f()", true), [" | "]);
}

#[test]
fn gives_an_expression_body_at_the_end_of_the_file_all_that_is_left() {
    assert_eq!(shapes("@Test fun a() = f(1)", true), ["@ Test | f ( <lit> )"]);
    assert_eq!(shapes("@Test fun a() =", true), ["@ Test | "]);
}

#[test]
fn places_a_test_in_no_block_when_the_class_is_not_closed() {
    assert_eq!(each("class A { @Test void a() { }", false, |test| test.parent), [None]);
}

#[test]
fn starts_a_kotest_declaration_on_its_own_line_or_statement() {
    assert_eq!(names("val x = test(\"no\") { }", true), NONE);
    assert_eq!(names("setUp()\ntest(\"yes\") { }", true), ["yes"]);
    assert_eq!(names("class A : StringSpec({ \"adds\" { f() } })", true), ["adds"]);
}
