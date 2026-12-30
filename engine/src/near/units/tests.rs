use super::{Functions, Grammar, Hooks, Kinds, Part, Shape, TreeNode, Value, Walker, units};
use crate::engine::source::SourceFile;
use tree_sitter::Node;

struct NoHooks;
impl Hooks for NoHooks {}

/// A grammar the walker has no code for, described by a table alone.
const JAVA: Grammar = Grammar {
    functions: Functions {
        kinds: &["method_declaration"],
        name: "name",
        parameters: "parameters",
        result: "type",
        body: "body",
        modifiers: None,
    },
    skipped: &["line_comment", "block_comment"],
    wildcard: None,
    expressions: &[
        ("identifier", Shape::Name),
        ("decimal_integer_literal", Shape::Literal("number")),
        ("parenthesized_expression", Shape::Inner),
        (
            "binary_expression",
            Shape::Node {
                kind: "binary",
                value: Value::Operator("operator"),
                parts: &[Part::Field("left"), Part::Field("right")],
                snippet: true,
            },
        ),
    ],
    types: Kinds {
        exact: &["integral_type"],
        suffixes: &[],
    },
    statements: &[(
        "return_statement",
        Shape::Node {
            kind: "return",
            value: Value::None,
            parts: &[Part::Child(0)],
            snippet: false,
        },
    )],
    wrappers: &["expression_statement"],
    ignored: &[],
    opaque_statements: Kinds::NONE,
    no_value: &["if_statement", "return_statement"],
    parameter_type: "type",
    parameters: &[("formal_parameter", Part::Field("name"))],
    declares: &[("formal_parameter", "name")],
    pattern_reads: &[],
    upper_case_constants: false,
    identifier: "identifier",
    quotes: &['"'],
    snippet: super::SNIPPET_LENGTH,
};

fn parse(text: &str) -> SourceFile {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .expect("grammar");
    let tree = parser.parse(text, None).expect("tree");
    SourceFile {
        path: "A.java".into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

fn kinds(tree: &TreeNode) -> String {
    let inner: Vec<String> = tree.children.iter().map(kinds).collect();
    let value = tree
        .value
        .as_deref()
        .map_or_else(String::new, |value| format!("={value}"));
    let binding = tree.binding.map_or_else(String::new, |binding| format!("@{binding}"));
    if inner.is_empty() {
        format!("{}{value}{binding}", tree.kind)
    } else {
        format!("{}{value}{binding}({})", tree.kind, inner.join(" "))
    }
}

struct IfHooks;

impl Hooks for IfHooks {
    fn statement(&self, walker: &Walker, node: Node) -> Option<TreeNode> {
        let condition = node
            .child_by_field_name("condition")
            .filter(|_| node.kind() == "if_statement")?;
        Some(walker.at(
            "if",
            node,
            vec![walker.expression(condition), walker.body(node, "consequence")],
        ))
    }
}

#[test]
fn a_table_and_one_hook_give_a_grammar_its_units() {
    let file = parse(
        "class A {\n  int f(int a) {\n    // why\n    if (a > limit) { return a; }\n    return 1;\n  }\n  abstract int g();\n}\n",
    );
    let found = units(&file, "A.java", &JAVA, &IfHooks);
    assert_eq!(found.len(), 1);
    let unit = &found[0];
    assert_eq!(
        (unit.id.as_str(), unit.name.as_str(), unit.start, unit.end),
        ("A.java#f", "f", Some(2), Some(6))
    );
    assert_eq!(
        kinds(&unit.tree),
        "function(type=int parameters(parameter(type=int name=a@bound)) \
         block(if(binary=>(name=a@bound name=limit@free) block(return(name=a@bound))) return(literal=1)))"
    );
    assert_eq!(
        unit.tree.children[2].children[0].children[0].text.as_deref(),
        Some("a > limit")
    );
}

#[test]
fn a_label_that_comes_again_is_numbered() {
    let file = parse("class A {\n  int f(int a) { return a; }\n  int f(int b) { return b; }\n}\n");
    let names: Vec<String> = units(&file, "A.java", &JAVA, &IfHooks)
        .into_iter()
        .map(|unit| unit.id)
        .collect();
    assert_eq!(names, ["A.java#f", "A.java#f#2"]);
}

#[test]
fn tokens_count_words_strings_and_marks() {
    assert_eq!(super::token_count("f(\"a b\", 'c') `d e`", &['"', '\'']), 10);
    assert_eq!(super::token_count("f(\"a b\", 'c') `d e`", &['"', '\'', '`']), 7);
    let quotes = ['"', '\''];
    assert_eq!(
        super::token_count("'\u{e9}\\\u{4e2d}x' \u{e9}\u{a0}\u{4e2d} $a_1", &quotes),
        4
    );
    assert_eq!(super::token_count("'a\\\u{2028}b'", &quotes), 5);
    assert_eq!(super::token_count("it's \\", &quotes), 4);
}

#[test]
fn the_type_a_pattern_matches_is_not_a_name_it_declares() {
    let text = "fn read(value: Input) {\n    let Alpha(item) = value;\n    let shapes::Beta { size: width } = item;\n    keep(shapes, width);\n}\n";
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("grammar");
    let tree = parser.parse(text, None).expect("tree");
    let file = SourceFile {
        path: "a.rs".into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let found = kinds(&units(&file, "a.rs", &crate::rust::units::GRAMMAR, &NoHooks)[0].tree);
    assert!(
        found.contains("expression=tuple_struct_pattern(name=Alpha@free name=item@bound)"),
        "{found}"
    );
    assert!(found.contains("name=shapes@free name=width@bound"), "{found}");
}

#[test]
fn a_match_arm_keeps_its_pattern_and_its_guard_apart() {
    let text = "fn read(value: Input) {\n    match value {\n        Alpha(item) if check(item) => keep(item),\n        Some(LIMIT) => stop(),\n        _ => {}\n    }\n}\n";
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("grammar");
    let tree = parser.parse(text, None).expect("tree");
    let file = SourceFile {
        path: "a.rs".into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let found = kinds(&crate::rust::units::units(&file, "a.rs")[0].tree);
    let guarded = "expression=match_pattern(expression=tuple_struct_pattern(name=Alpha@free name=item@bound) call(name=check@free name=item@bound))";
    assert!(found.contains(guarded), "{found}");
    assert!(
        found
            .contains("expression=match_pattern(expression=tuple_struct_pattern(name=Some@free name=LIMIT@free) none)"),
        "{found}"
    );
}
