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

fn unrecorded(query: &str) -> Option<String> {
    super::unrecorded(&Parser::parse(query, Vec::new()).expect(query).0)
}

#[test]
fn an_attribute_the_engine_does_not_record_is_named() {
    for (query, what) in [
        ("//Block[@Empty = true()]", "@Empty on Block"),
        ("//TryStatement[@TryWithResources = true()]", "@TryWithResources on TryStatement"),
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
