use crate::engine::source::SourceFile;
use crate::java::pmd::tree::PmdTree;
use crate::java::pmd::xpath::parse::Parser;
use crate::java::types::project::build;
use crate::java::types::scope::{FileScope, Resolver};

fn refused(query: &str) -> Option<String> {
    Parser::parse(query, Vec::new()).err()
}

#[test]
fn an_attribute_the_named_node_lacks_is_refused() {
    for query in [
        "//FieldDeclaration[@Static = true()][@Final = true()]",
        "//FieldDeclaration/@Final",
        "//FieldDeclaration/attribute::Final",
        "//*[self::FieldDeclaration]/FieldDeclaration[@Final]",
        "(//FieldDeclaration|//RecordComponent)[@Final]",
        "//ClassBody/FieldDeclaration[not(@Final)]",
        "for $field in //FieldDeclaration return $field[self::FieldDeclaration/@Final]",
    ] {
        let problem = refused(query).unwrap_or_else(|| panic!("accepted {query}"));
        assert!(
            problem.starts_with("PMD has no attribute @Final on "),
            "{query}: {problem}"
        );
    }
}

#[test]
fn an_attribute_no_node_has_is_refused_wherever_it_is_read() {
    for query in [
        "//*[@NoSuchThing]",
        "//MethodCall/ancestor::*[1]/@MethodNam",
        "let $x := . return $x/@Nmae",
    ] {
        let problem = refused(query).unwrap_or_else(|| panic!("accepted {query}"));
        assert!(problem.ends_with("on any node"), "{query}: {problem}");
    }
}

#[test]
fn attributes_pmd_has_are_read() {
    for query in [
        "//FieldDeclaration[@Static = true()]/VariableDeclarator/VariableId[@Final = true()]",
        "(//VariableAccess|//FieldAccess|//ClassBody)/@Name",
        "//*[@MethodName = 'close']",
        "//*[self::MethodCall or self::FieldDeclaration]/@MethodName",
        "//MethodCall/ancestor::*[@Static]",
        "//MethodCall[@*][@BeginLine > 1]",
        "nitpicker:anything(.)/@nr",
    ] {
        assert_eq!(refused(query), None, "{query}");
    }
}

fn unrecorded(query: &str) -> Option<String> {
    super::unrecorded(&Parser::parse(query, Vec::new()).expect(query).0)
}

#[test]
fn an_attribute_the_engine_does_not_record_is_named() {
    for (query, what) in [
        ("//Block[@Empty = true()]", "@Empty on Block"),
        (
            "//TryStatement[@TryWithResources = true()]",
            "@TryWithResources on TryStatement",
        ),
        ("//Block[@containsComment = true()]", "@containsComment on Block"),
        ("//StringLiteral[@LiteralText != '']", "@LiteralText on StringLiteral"),
        ("//*[@containsComment]", "@containsComment"),
    ] {
        assert_eq!(unrecorded(query).as_deref(), Some(what), "{query}");
    }
}

#[test]
fn an_attribute_the_engine_records_is_left_alone() {
    for query in [
        "//StringLiteral[@Empty = true()]",
        "//VariableAccess[@ParenthesisDepth = 0]",
        "(//Block|//StringLiteral)/@Empty",
        "//*[@Empty]",
        "//MethodCall[@BeginLine > 1]",
    ] {
        assert_eq!(unrecorded(query), None, "{query}");
    }
}

fn source(path: &std::path::Path) -> Option<SourceFile> {
    let text = std::fs::read_to_string(path).ok()?;
    let tree = crate::engine::runner::parse_text(&text, &crate::java::Java)?;
    let names = crate::java::grammar::names::escaped(&text, &tree);
    Some(SourceFile {
        path: path.to_string_lossy().into_owned(),
        text: text.into(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    })
}

fn java_files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder)
        .expect("folder")
        .map(|entry| entry.expect("entry").path())
    {
        if entry.is_dir() {
            java_files(&entry, found);
        } else if entry.extension().is_some_and(|extension| extension == "java") {
            found.push(entry);
        }
    }
}

#[test]
fn every_attribute_the_fixtures_show_unrecorded_is_listed() {
    let deep = std::thread::Builder::new().stack_size(256 << 20);
    deep.spawn(compare_the_fixtures_with_pmd)
        .expect("thread")
        .join()
        .expect("comparison");
}

fn compare_the_fixtures_with_pmd() {
    let mut files = Vec::new();
    java_files(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
        &mut files,
    );
    let unfilled = [
        "BeginLine",
        "BeginColumn",
        "EndLine",
        "EndColumn",
        "Image",
        "BinaryName",
    ];
    let mut missing = std::collections::BTreeSet::new();
    let files: Vec<SourceFile> = files.iter().filter_map(|path| source(path)).collect();
    for batch in files.chunks(200) {
        let project = build(batch, &crate::engine::Options::default());
        for file in batch {
            let scope = FileScope::of(file);
            let resolver = Resolver::new(&project.index, file, &scope);
            for node in &PmdTree::build(file, file.tree.root_node(), &resolver).nodes {
                for attribute in super::table().nodes.get(node.name).into_iter().flatten() {
                    let recorded = node.attributes.iter().any(|(key, _)| key == attribute);
                    if !recorded && !unfilled.contains(attribute) && !super::listed_as_unrecorded(node.name, attribute)
                    {
                        missing.insert(format!("{} {attribute}", node.name));
                    }
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "record these or add them to unrecorded.txt: {missing:?}"
    );
}
