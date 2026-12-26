mod macros;

use crate::engine::source::SourceFile;
use crate::rust::tree::RustTree;

fn file(text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    SourceFile {
        path: "a.rs".into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

#[test]
fn test_attributes_are_read_from_their_paths_and_conditions() {
    let marked = [
        "#![cfg(test)]",
        "#[cfg(all(test, not(windows)))]",
        "#[test]",
        "#[tokio::test(flavor = \"multi_thread\")]",
        "#[cfg(test)]",
        "#[cfg(all(test, feature = \"x\"))]",
        "#[ cfg ( test ) ]",
    ];
    for attribute in marked {
        assert!(super::is_test(&[attribute]), "{attribute}");
    }
    let unmarked = [
        "#[cfg(not(test))]",
        "#[cfg(any(test, feature = \"x\"))]",
        "#[testing]",
        "#[cfg(feature = \"test-utils\")]",
        "#[derive(Debug)]",
    ];
    for attribute in unmarked {
        assert!(!super::is_test(&[attribute]), "{attribute}");
    }
}

#[test]
fn macro_arguments_read_as_expressions_and_macro_rules_bodies_are_left_out() {
    let source = file(
        "macro_rules! m { ($e:expr) => { $e + 1 }; }\nfn f() { println!(\"{}\", a.b()); vec![0; n]; m! { x y }; }\n",
    );
    let tree = RustTree::of(&source);
    let kinds: Vec<&str> = tree.nodes.iter().map(|node| node.kind).collect();
    let definition = kinds
        .iter()
        .position(|kind| *kind == "macro_definition")
        .expect("definition");
    assert_eq!(tree.last[definition], definition as u32);
    assert!(kinds.contains(&"field_expression"));
    let token_trees: Vec<(&str, usize)> = tree
        .nodes
        .iter()
        .filter(|node| node.kind == "token_tree")
        .map(|node| (node.marks.as_str(), node.children.len()))
        .collect();
    assert_eq!(token_trees, [("", 2), ("repeat", 2), ("", 2)]);
    let call = tree
        .nodes
        .iter()
        .position(|node| node.kind == "call_expression")
        .expect("call");
    assert_eq!(tree.source(&source.text, call as u32), "a.b()");
    assert_eq!(tree.place(&source.text, tree.nodes[call].start), (2, 25));
    let wide = file("fn f() { let é = \"日本\"; x.unwrap(); }\n");
    let built = RustTree::of(&wide);
    let call = built
        .nodes
        .iter()
        .position(|node| node.kind == "call_expression")
        .expect("call");
    assert_eq!(built.place(&wide.text, built.nodes[call].start), (1, 24));
}

#[test]
fn a_tree_is_built_once_for_every_rule_that_checks_the_same_text() {
    let text = "fn f() { g(); }\n";
    let built = RustTree::shared(&file(text));
    assert!(std::rc::Rc::ptr_eq(&built, &RustTree::shared(&file(text))));
    assert!(!std::rc::Rc::ptr_eq(&built, &RustTree::shared(&file("fn h() {}\n"))));
}

fn listed(path: std::path::PathBuf) -> super::context::Listed {
    super::context::Listed::new(path, String::new())
}

#[test]
fn a_listed_file_is_parsed_once_for_all_that_ask() {
    let root = std::env::temp_dir().join(format!("nitpicker-rust-listed-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).expect("folder");
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"shop\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    let lib = root.join("src").join("lib.rs");
    let text = "pub fn fee(paid: u32) -> u32 { paid + 1 }\n#[cfg(test)]\nmod checks;\n";
    std::fs::write(&lib, text).expect("lib");
    let files = [listed(lib)];
    let tests = super::test_modules::TestModules::of(&files);
    std::fs::remove_dir_all(root.join("src")).expect("removed");
    assert!(std::ptr::eq(
        files[0].file().expect("kept"),
        files[0].file().expect("kept")
    ));
    let model = super::context::model(&files, &tests);
    let opened = super::typed::each(&files, &tests, |opened| opened.file.text == text);
    std::fs::remove_dir_all(&root).expect("removed");
    assert!(tests.holds(&root.join("src").join("checks.rs")));
    assert!(model.hand_backs.is_empty() && !model.units.is_empty());
    assert_eq!(opened, [true]);
}

#[test]
fn test_modules_declared_elsewhere_cover_their_files() {
    let root = std::env::temp_dir().join(format!("nitpicker-rust-test-modules-{}", std::process::id()));
    std::fs::create_dir_all(root.join("parts")).expect("folder");
    let lib = root.join("lib.rs");
    std::fs::write(
        &lib,
        "mod parts;\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\n#[path = \"other_tests.rs\"]\nmod renamed;\n",
    )
    .expect("lib");
    let parts = root.join("parts.rs");
    std::fs::write(&parts, "#[cfg(test)] pub(crate) mod checks;\n").expect("parts");
    let modules = super::test_modules::TestModules::of(&[listed(lib), listed(parts)]);
    let _ = std::fs::remove_dir_all(&root);
    for path in [
        "tests.rs",
        "tests/mod.rs",
        "tests/deep/x.rs",
        "other_tests.rs",
        "parts/checks.rs",
    ] {
        assert!(modules.holds(&root.join(path)), "{path}");
    }
    for path in ["lib.rs", "parts.rs", "parts/other.rs", "tests_more.rs"] {
        assert!(!modules.holds(&root.join(path)), "{path}");
    }
}

#[test]
fn test_modules_are_read_from_the_tree_past_other_attributes_comments_and_macros() {
    let root = std::env::temp_dir().join(format!("nitpicker-rust-test-declarations-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let lib = root.join("lib.rs");
    let text = concat!(
        "#[cfg(test)] #[macro_use] mod fixtures;\n",
        "#[cfg(all(test, unix))]\nmod support;\n",
        "#[cfg(test)]\n// why\nmod commented;\n",
        "#[macro_use]\n#[cfg(test)]\nmod after;\n",
        "cfg_rt! { #[cfg(test)] pub mod wrapped; }\n",
        "cfg_if! { if #[cfg(unix)] { #[cfg(test)] mod branch; } else { mod other; } }\n",
        "cfg_rt!(#[cfg(test)] mod round;);\n",
        "macro_rules! declare { () => { #[cfg(test)] #[macro_use] mod armed; }; }\n",
        "#[cfg(test)] mod inline { mod child; }\n",
        "mod holder { #[cfg(test)] #[path = \"moved.rs\"] mod relocated; }\n",
        "mod outer { #[cfg(test)] mod deep; mod live; }\n",
        "#[cfg(not(test))] mod production;\n",
        "#[cfg(any(test, unix))] mod either;\n",
        "// #[cfg(test)] mod in_a_comment;\n",
        "const TEXT: &str = \"#[cfg(test)] mod in_a_string;\";\n",
    );
    std::fs::write(&lib, text).expect("lib");
    let modules = super::test_modules::TestModules::of(&[listed(lib)]);
    let _ = std::fs::remove_dir_all(&root);
    for path in [
        "fixtures.rs",
        "support.rs",
        "commented.rs",
        "after.rs",
        "wrapped.rs",
        "branch.rs",
        "round.rs",
        "armed.rs",
        "inline/child.rs",
        "holder/moved.rs",
        "outer/deep.rs",
    ] {
        assert!(modules.holds(&root.join(path)), "{path}");
    }
    for path in [
        "outer/live.rs",
        "other.rs",
        "production.rs",
        "either.rs",
        "in_a_comment.rs",
        "in_a_string.rs",
        "deep.rs",
    ] {
        assert!(!modules.holds(&root.join(path)), "{path}");
    }
}

#[test]
fn the_attributes_of_thousands_of_items_and_comment_lines_are_read_once() {
    let comments = "// a line of text\n".repeat(8_000);
    let items = "pub fn g() {}\n".repeat(8_000);
    let text = format!("#[cfg(test)]\n{comments}fn f() {{}}\n{items}");
    let tree = crate::engine::runner::parse_text(&text, &crate::rust::Rust).expect("tree");
    let file = crate::engine::source::SourceFile {
        path: "lib.rs".to_string(),
        text,
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let started = std::time::Instant::now();
    let tests = crate::rust::structure::functions(&file)
        .iter()
        .filter(|function| function.test)
        .count();
    assert_eq!(tests, 1);
    assert!(started.elapsed().as_secs() < 5, "took {:?}", started.elapsed());
}
