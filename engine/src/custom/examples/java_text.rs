//! Makes a Java file of an example's snippet.
use crate::engine::Language as _;
use tree_sitter::Node;

/// Java wrappings tried in order until the snippet parses: as a file, as class members, as a method body.
const JAVA: &[(&str, &str)] = &[
    ("", ""),
    ("class Example {\n", "\n}\n"),
    ("class Example {\nvoid example() throws Exception {\n", "\n}\n}\n"),
];
/// What a Java file holds at its top, and what its first class holds; the grammar also takes statements in both
/// places, which javac does not.
const DECLARATIONS: &[&str] = &[
    "package_declaration",
    "import_declaration",
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
    "module_declaration",
    "line_comment",
    "block_comment",
];
/// What a class body holds; the grammar also takes statements there.
const MEMBERS: &[&str] = &[
    "field_declaration",
    "method_declaration",
    "constructor_declaration",
    "block",
    "static_initializer",
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
    "line_comment",
    "block_comment",
    ";",
];

/// The snippet as a Java file. One run reads every example as one project, so an example without a package gets a
/// package of its own: two examples that both declare `Orders` must not see each other's members.
pub fn java_text(snippet: &str, number: usize) -> String {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&crate::java::Java.grammar()).expect("grammar");
    for (before, after) in JAVA {
        let text = format!("{before}{snippet}{after}");
        let Some(held) = held_kinds(&mut parser, &text) else {
            continue;
        };
        if !held.iter().all(|kind| DECLARATIONS.contains(&kind.as_str())) {
            continue;
        }
        if held.iter().any(|kind| kind == "package_declaration") {
            return text;
        }
        return format!("package examples.e{number}; {text}");
    }
    format!("package examples.e{number}; {snippet}")
}

/// The kinds of what a file holds at its top, and of what no class body may hold in its first class. None when the
/// text does not parse.
fn held_kinds(parser: &mut tree_sitter::Parser, text: &str) -> Option<Vec<String>> {
    let masked = crate::java::Java.grammar_text(text).unwrap_or_else(|| text.to_string());
    let tree = parser
        .parse(&masked, None)
        .filter(|tree| !tree.root_node().has_error())?;
    let top = named_children(tree.root_node());
    let class = top.iter().find(|child| child.kind() == "class_declaration");
    let body = class.and_then(|class| class.child_by_field_name("body"));
    let misplaced = body
        .map_or_default(named_children)
        .into_iter()
        .map(|member| member_kind(member, &masked))
        .filter(|kind| !MEMBERS.contains(kind));
    Some(
        top.iter()
            .map(Node::kind)
            .chain(misplaced)
            .map(str::to_string)
            .collect(),
    )
}

fn named_children(node: Node) -> Vec<Node> {
    node.named_children(&mut node.walk()).collect()
}

/// The grammar reads `new Order();` in a class body as a method of the type `new`.
fn member_kind(member: Node, text: &str) -> &'static str {
    let returns = member
        .child_by_field_name("type")
        .and_then(|kind| kind.utf8_text(text.as_bytes()).ok());
    if member.kind() == "method_declaration" && returns == Some("new") {
        "statement"
    } else {
        member.kind()
    }
}
