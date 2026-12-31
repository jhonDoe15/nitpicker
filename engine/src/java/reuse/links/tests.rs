//! What names stand for across small files.
use super::{Bindings, Entry, Index, Reexport, definition_key, imports_of};
use crate::java::reuse::definitions;
use crate::project::facts::Import;

type Text<'t> = (&'t str, &'t str, &'t str);

fn entries<'t>(files: &[Text<'t>]) -> Vec<Entry<'t>> {
    let entry = |(module, file, text): &Text<'t>| Entry {
        file,
        module,
        parsed: definitions::read(text, file.ends_with(".kt")),
    };
    files.iter().map(entry).collect()
}

fn shown(import: &Import) -> String {
    let names = import.names.iter().map(|name| match &name.alias {
        Some(alias) => format!("{} as {alias}", name.name),
        None => name.name.clone(),
    });
    format!("{}: {}", import.to, names.collect::<Vec<_>>().join(", "))
}

/// What the first file takes from the others.
fn taken(files: &[Text]) -> Vec<String> {
    let entries = entries(files);
    let index = Index::of(&entries);
    imports_of(&Bindings::of(&index, &entries[0]))
        .iter()
        .map(shown)
        .collect()
}

/// The keys of the first definition of each name, in each file.
fn keys(files: &[Text], name: &str) -> Vec<String> {
    let entries = entries(files);
    let index = Index::of(&entries);
    let key = |entry| {
        let bindings = Bindings::of(&index, entry);
        definition_key(&bindings, bindings.by_name[name][0])
    };
    entries.iter().map(key).collect()
}

const MONEY: Text = (
    "",
    "shop/Money.java",
    "package shop;\nclass Money { static int of(int x) { return x; } static final int MAX = 3; }",
);

#[test]
fn a_type_is_read_by_import_by_package_and_by_its_qualified_name() {
    let imported = "package a;\nimport shop.Money;\nclass A { int x = Money.of(1) + Money.unknown(); }";
    let same = "package shop;\nclass A { int x = Money.MAX; }";
    let written = "package a;\nclass A { int x = shop.Money.of(1); }";
    let wildcard = "package a;\nimport shop.*;\nclass A { Money x; }";
    let member = "package a;\nimport static shop.Money.of;\nimport static shop.Money.*;\nclass A { int x = of(1); }";
    let expected = [
        (imported, "shop/Money.java: Money, Money.of"),
        (same, "shop/Money.java: Money, Money.MAX"),
        (
            written,
            "shop/Money.java: Money as shop.Money, Money.of as shop.Money.of",
        ),
        (wildcard, "shop/Money.java: Money"),
        (member, "shop/Money.java: *, Money.of as of"),
    ];
    for (text, uses) in expected {
        assert_eq!(taken(&[("", "a/A.java", text), MONEY]), [uses], "{text}");
    }
}

#[test]
fn a_name_the_file_declares_or_reads_from_something_else_is_no_use() {
    let own = "package shop;\nclass A { class Money {} Money x; }";
    let accessed = "package shop;\nclass A { int x = y.Money; }";
    for text in [own, accessed] {
        assert_eq!(taken(&[("", "a/A.java", text), MONEY]), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn the_type_of_its_own_module_comes_first() {
    let text = "package shop;\nclass A { Money x; }";
    let other = ("b", "b/Money.java", "package shop;\nclass Money {}");
    let own = ("a", "a/Money.java", "package shop;\nclass Money {}");
    assert_eq!(taken(&[("a", "a/A.java", text), other, own]), ["a/Money.java: Money"]);
    assert_eq!(taken(&[("c", "c/A.java", text), other, own]), ["b/Money.java: Money"]);
}

#[test]
fn java_reads_kotlin_functions_through_the_class_of_the_file() {
    let named = "@file:JvmName(\"Texts\")\npackage shop\nfun trim(s: String) = s";
    let plain = "package shop\nfun cut(s: String) = s";
    let text = "package shop;\nclass A { String a = Texts.trim(TextKt.cut(s)); }";
    let files = [
        ("", "a/A.java", text),
        ("", "a/named.kt", named),
        ("", "a/text.kt", plain),
    ];
    assert_eq!(taken(&files), ["a/named.kt: Texts, trim", "a/text.kt: TextKt, cut"]);
}

#[test]
fn kotlin_reads_names_in_templates_and_members_of_companions() {
    let text =
        "package a\nimport shop.Shop.Companion.create as make\nimport shop.label\nval x = make()\nval y = \"${label}\"";
    let shop = "package shop\nval label = \"l\"\nclass Shop { companion object { fun create() = 1 } }";
    assert_eq!(
        taken(&[("", "a/A.kt", text), ("", "shop/Shop.kt", shop)]),
        ["shop/Shop.kt: Shop.create as make, label"]
    );
}

#[test]
fn a_key_changes_with_what_the_code_reads() {
    let copy =
        |import: &str| format!("package a;\n{import}\nclass A {{ static int f(int x) {{ return Money.of(x); }} }}");
    let texts = [
        copy("import shop.Money;"),
        copy("import shop.Money;"),
        copy("import other.Money;"),
        copy("import other.*;"),
    ];
    let mut files: Vec<Text> = texts.iter().map(|text| ("", "a/A.java", text.as_str())).collect();
    files.push((
        "",
        "shop/Money.java",
        "package shop;\nclass Money { static int f() { return 1; } }",
    ));
    let found = keys(&files, "f");
    assert_eq!(found[0], found[1]);
    assert_ne!(found[0], found[2]);
    assert_ne!(found[2], found[3]);
}

#[test]
fn a_key_holds_the_value_of_a_constant_and_the_supertypes_an_unknown_one_may_come_from() {
    let with = |constant: &str, parent: &str| {
        format!("class A {parent} {{ {constant} static int f(int x) {{ return x * SCALE; }} }}")
    };
    let texts = [
        with("static final int SCALE = 2;", ""),
        with("static final int SCALE = 3;", ""),
        with("static final int SCALE = 2;", "extends B"),
        with("", "extends B"),
        with("", "extends C"),
    ];
    let files: Vec<Text> = texts.iter().map(|text| ("", "a/A.java", text.as_str())).collect();
    let found = keys(&files, "f");
    assert_ne!(found[0], found[1]);
    assert_eq!(found[0], found[2]);
    assert_ne!(found[3], found[4]);
}

#[test]
fn an_alias_passes_on_a_type_of_a_folder_below_only() {
    let alias = "import Nowhere.member\ntypealias Bill = inner.Invoice\ntypealias Gone = Unknown\n\
        internal typealias Kept = inner.Invoice\ntypealias Far = List<String>\ntypealias Near = Beside\n";
    let files = [
        ("", "src/Alias.kt", alias),
        ("", "src/inner/Invoice.kt", "package inner\nclass Invoice\n"),
        ("", "src/Beside.kt", "class Beside\n"),
    ];
    let entries = entries(&files);
    let index = Index::of(&entries);
    let found = Reexport::all_of(&Bindings::of(&index, &entries[0]));
    let found: Vec<(&str, String)> = found
        .iter()
        .map(|alias| (alias.public_name.as_str(), shown(&alias.import)))
        .collect();
    assert_eq!(found, [("Bill", "src/inner/Invoice.kt: Invoice as Bill".to_string())]);
}
