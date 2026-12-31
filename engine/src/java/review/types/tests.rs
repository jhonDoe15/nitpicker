use super::{Index, Type, declared};
use crate::java::review::Main;
use crate::java::review::source::Source;

fn main_of(text: &str) -> Main<'_> {
    Main {
        display: "A.java",
        text,
        source: Source::read(text, false),
    }
}

fn at(types: &[Type], name: &str) -> usize {
    types.iter().position(|found| found.name == name).expect("the type")
}

#[test]
fn resolves_a_nested_type_from_the_types_around_it() {
    let main = [main_of(
        "package a; class Outer { static class Inner { static class Deep {} } static class Sibling {} }",
    )];
    let types = declared(&main);
    let index = Index::new(&types);
    let resolved = |name: &str, from: &str| index.resolve(name, at(&types, from)).map(|found| types[found].name);
    assert_eq!(resolved("Inner", "Outer"), Some("Inner"));
    assert_eq!(resolved("Sibling", "Inner"), Some("Sibling"));
    assert_eq!(resolved("Sibling", "Deep"), Some("Sibling"));
    assert_eq!(resolved("Deep", "Sibling"), None);
    assert_eq!(resolved("Outer.Inner.Deep", "Sibling"), Some("Deep"));
    assert_eq!(resolved("a.Outer", "Deep"), Some("Outer"));
    assert_eq!(resolved("Missing.Inner", "Outer"), None);
}

#[test]
fn resolves_through_imports_before_the_own_package() {
    let main = [
        main_of("package a; class Base {}"),
        main_of("package b; class Base {}"),
        main_of("package b; import a.Base; class One {}"),
        main_of("package c; import a.*; class Two {}"),
        main_of("package b; import x.Base; class Three {}"),
        main_of("package b; class Four {}"),
    ];
    let types = declared(&main);
    let index = Index::new(&types);
    let package = |from: &str| {
        index
            .resolve("Base", at(&types, from))
            .map(|found| types[found].package())
    };
    assert_eq!(
        ["One", "Two", "Three", "Four"].map(package),
        [Some("a"), Some("a"), None, Some("b")]
    );
}

#[test]
fn takes_no_type_of_the_default_package_for_a_name_inside_an_unknown_type() {
    let main = [
        main_of("class Entry { public int size; }"),
        main_of("package q; import org.lib.Outer; class Mine extends Outer.Entry {}"),
    ];
    let types = declared(&main);
    let index = Index::new(&types);
    assert_eq!(index.resolve("Outer.Entry", at(&types, "Mine")), None);
}

#[test]
fn reads_the_imports_after_a_module_import() {
    let main = [main_of(
        "package a; import module java.base; import module.Kept; import base.Base; class User {}",
    )];
    assert_eq!(declared(&main)[0].file.imports, ["module.Kept", "base.Base"]);
}

#[test]
fn leaves_a_name_that_two_types_share_unresolved() {
    let main = [
        main_of("package b; class Dup {}"),
        main_of("package b; class Dup {}"),
        main_of("package b; class User {}"),
    ];
    let types = declared(&main);
    let index = Index::new(&types);
    let user = at(&types, "User");
    assert_eq!([index.resolve("b.Dup", user), index.resolve("Dup", user)], [None, None]);
}

#[test]
fn skips_a_stray_semicolon_and_an_empty_part_of_the_header() {
    let main = [main_of(
        "package d; import java.util.*; import static a.B.c; \
         class Odd implements , Runnable { ; private int count, total = f(1, 2); public void run() {} }",
    )];
    let types = declared(&main);
    let odd = &types[0];
    assert_eq!(odd.file.imports, ["java.util.*"]);
    assert_eq!(odd.interfaces, ["Runnable"]);
    let fields: Vec<_> = odd.fields.iter().map(|field| (field.name, field.kind)).collect();
    assert_eq!(fields, [("count", "int"), ("total", "int")]);
    assert_eq!(
        odd.methods.iter().map(|method| method.name).collect::<Vec<_>>(),
        ["run"]
    );
}

#[test]
fn follows_a_class_to_its_superclasses_once() {
    let main = [main_of(
        "class A extends B {} class B extends C {} class C extends A {} class D extends I {} interface I {}",
    )];
    let types = declared(&main);
    let index = Index::new(&types);
    let chain = |name: &str| -> Vec<&str> {
        let chain = index.class_chain(at(&types, name));
        chain.into_iter().map(|found| types[found].name).collect()
    };
    assert_eq!(chain("A"), ["A", "B", "C"]);
    assert_eq!(chain("D"), ["D"]);
}

#[test]
fn sees_a_method_that_only_forwards() {
    let text = "class A { \
        int a(int x, String y) { return this.to.a(x, y); } \
        void b() { synchronized (lock) { to.b(); } } \
        int c(int x) { return to.c(x + 1); } \
        void d(int x) { to.d(x); log(); } }";
    let main = [main_of(text)];
    let types = declared(&main);
    let targets: Vec<_> = types[0].methods.iter().map(|method| method.forwards_to).collect();
    assert_eq!(targets, [Some("to"), Some("to"), None, None]);
}
