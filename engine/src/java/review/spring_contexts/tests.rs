use super::classes::{TestClass, test_class};

fn plain<'a>() -> TestClass<'a> {
    TestClass {
        file: "T.java",
        name: "OrderTest",
        parent: None,
        package: String::new(),
        line: 1,
        is_abstract: false,
        has_tests: true,
        annotations: Vec::new(),
        mocks: Vec::new(),
        has_own_context: false,
    }
}

fn read(text: &str) -> Option<TestClass<'_>> {
    test_class("T.java", text)
}

#[test]
fn reads_a_class_in_the_default_package_and_drops_empty_annotation_parentheses() {
    let expected = TestClass {
        line: 2,
        annotations: vec!["@SpringBootTest".to_string()],
        ..plain()
    };
    let text = "@SpringBootTest()\nclass OrderTest {\n  @Test\n  void works() {}\n}\n";
    assert_eq!(read(text), Some(expected));
}

#[test]
fn reads_no_test_class_from_a_file_without_a_class_that_has_a_body() {
    for text in ["interface OrderTest {}", "class OrderTest", "package shop;"] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn reads_the_members_of_a_class_that_is_not_closed() {
    let expected = TestClass {
        mocks: vec!["@MockBean Client".to_string()],
        ..plain()
    };
    let text = "class OrderTest {\n  @MockBean private a.b.Client client;\n  @Test void a() {}";
    assert_eq!(read(text), Some(expected));
}

#[test]
fn names_a_mock_whose_declaration_is_cut_off_without_a_type() {
    let found = read("class OrderTest {\n  @MockBean Client client\n}").expect("a class");
    assert_eq!(found.mocks, ["@MockBean "]);
}

#[test]
fn reads_the_head_and_what_gives_a_context_of_its_own() {
    let text = "package a.b; import c.D; @Tag(\"x\") public abstract class OrderTest extends c.Base<T> \
        { @Nested class In { @Test void a() {} } @SpyBean(name = \"s\") Map<K, V> map = x; }";
    let expected = TestClass {
        parent: Some("Base"),
        package: "a.b".to_string(),
        is_abstract: true,
        has_tests: false,
        annotations: vec!["@Tag(\"x\")".to_string()],
        mocks: vec!["@SpyBean(name=\"s\") Map<K,V>".to_string()],
        has_own_context: true,
        ..plain()
    };
    assert_eq!(read(text), Some(expected));
}
