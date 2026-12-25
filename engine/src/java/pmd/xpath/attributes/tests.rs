use crate::java::pmd::xpath::parse::Parser;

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
        assert!(problem.starts_with("PMD has no attribute @Final on "), "{query}: {problem}");
    }
}

#[test]
fn an_attribute_no_node_has_is_refused_wherever_it_is_read() {
    for query in ["//*[@NoSuchThing]", "//MethodCall/ancestor::*[1]/@MethodNam", "let $x := . return $x/@Nmae"] {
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
