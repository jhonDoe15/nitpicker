use super::Language;

fn kind(language: Language, snippet: &str) -> String {
    language
        .pattern(snippet)
        .map(|kind| kind.unwrap_or_default())
        .unwrap_or_else(|reason| format!("refused: {reason}"))
}

#[test]
fn typescript_patterns_stand_for_the_node_they_are() {
    let cases = [
        ("axios.create($$$ARGS)", "CallExpression"),
        ("foo();", "CallExpression"),
        ("$X", "Identifier"),
        ("{ a: $X }", "ObjectExpression"),
        ("class $C extends $P { $$$B }", "ClassDeclaration"),
        ("function $F($$$P) { $$$B }", "FunctionDeclaration"),
        ("async function f() {}", "FunctionDeclaration"),
        ("($A) => $B", "ArrowFunctionExpression"),
        ("import $X from 'axios'", "ImportDeclaration"),
        ("export const x = 1", "ExportNamedDeclaration"),
        ("<$C />", "JSXElement"),
        ("$X as $T", "TSAsExpression"),
        ("foo() {}", "MethodDefinition"),
        ("constructor() {}", "MethodDefinition"),
        ("static foo = 1", "PropertyDefinition"),
        ("private x: number", "PropertyDefinition"),
        ("@Dec foo() {}", "MethodDefinition"),
        ("$T[]", "TSArrayType"),
        ("keyof $T", "TSTypeOperator"),
        ("if ($X) { $$$B }", "IfStatement"),
        ("return $X", "ReturnStatement"),
        ("/* why */ foo($X)", "CallExpression"),
    ];
    let found: Vec<_> = cases
        .iter()
        .map(|(snippet, _)| (*snippet, kind(Language::TypeScript, snippet)))
        .collect();
    let expected: Vec<_> = cases
        .iter()
        .map(|(snippet, kind)| (*snippet, kind.to_string()))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn snippets_that_close_their_surroundings_are_refused() {
    for snippet in ["1) + (2", "a; b", "foo(", ""] {
        assert!(kind(Language::TypeScript, snippet).starts_with("refused"), "{snippet}");
    }
    for snippet in ["} void n() {", "class A { void f() {} } } class B {", "void ( {"] {
        assert!(kind(Language::Java, snippet).starts_with("refused"), "{snippet}");
    }
}

#[test]
fn java_patterns_stand_for_the_pmd_node_they_are() {
    let cases = [
        ("foo($X)", "MethodCall"),
        ("return $X", "ReturnStatement"),
        ("return $X;", "ReturnStatement"),
        ("String s = \"a\"", "LocalVariableDeclaration"),
        ("final int x = 1;", "LocalVariableDeclaration"),
        ("@Override", "Annotation"),
        ("@Transactional void $M() {}", "MethodDeclaration"),
        ("public static $T $NAME = $V;", "FieldDeclaration"),
        ("private int count;", "FieldDeclaration"),
        ("int $NAME() {\n  $$$BODY\n}", "MethodDeclaration"),
        ("{ $$$BODY }", "Block"),
        ("$A + $B", "InfixExpression"),
        ("$X", ""),
        ("$S;", ""),
        ("class A {}", "ClassDeclaration"),
        ("import java.util.Date;", "ImportDeclaration"),
    ];
    let found: Vec<_> = cases
        .iter()
        .map(|(snippet, _)| (*snippet, kind(Language::Java, snippet)))
        .collect();
    let expected: Vec<_> = cases
        .iter()
        .map(|(snippet, kind)| (*snippet, kind.to_string()))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn xpath_names_must_be_pmd_kinds() {
    assert!(Language::Java.xpath("//MethodDeclaration[@Name = 'x']").is_ok());
    assert_eq!(
        Language::Java.xpath("//MethodInvocation").unwrap_err(),
        "MethodInvocation is no PMD 7 Java node kind"
    );
    assert!(
        Language::Java
            .xpath("//MethodDeclaration[sum(@Arity) > 3]")
            .unwrap_err()
            .contains("function sum/1")
    );
}

#[test]
fn a_custom_xpath_rule_needs_the_attributes_the_engine_records() {
    assert!(Language::Java.xpath("//StringLiteral[@Empty = true()]").is_ok());
    let refused = Language::Java.xpath("//Block[@Empty = true()]").unwrap_err();
    assert_eq!(
        refused,
        "the engine does not record @Empty on Block, and a custom rule has no PMD to fall back on"
    );
    let missing = Language::Java.xpath("//FieldDeclaration[@Final = true()]").unwrap_err();
    assert_eq!(missing, "PMD has no attribute @Final on FieldDeclaration");
    assert!(Language::Java.xpath("//UnnamedPattern").is_err());
}

#[test]
fn rust_patterns_stand_for_the_node_they_are() {
    let cases = [
        ("$X.unwrap()", "call_expression"),
        ("foo($X);", "expression_statement"),
        ("let $X = $V;", "let_declaration"),
        ("let $X = $V", "let_declaration"),
        ("fn $F($$$P) { $$$B }", "function_item"),
        ("fn m(&self) {}", "function_item"),
        ("use std::fmt::Write;", "use_declaration"),
        ("impl $T for $U { $$$B }", "impl_item"),
        ("Vec<$T>", "generic_type"),
        ("format!($$$A)", "macro_invocation"),
        ("$X", ""),
        ("#[cfg(test)]", "attribute_item"),
        ("Some($X) => $Y", "match_arm"),
    ];
    let found: Vec<_> = cases
        .iter()
        .map(|(snippet, _)| (*snippet, kind(Language::Rust, snippet)))
        .collect();
    let expected: Vec<_> = cases
        .iter()
        .map(|(snippet, kind)| (*snippet, kind.to_string()))
        .collect();
    assert_eq!(found, expected);
    for snippet in ["} fn g() {", "a; b", "fn (", ""] {
        assert!(kind(Language::Rust, snippet).starts_with("refused"), "{snippet}");
    }
}
