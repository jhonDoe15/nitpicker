//! A cached type must not depend on which expression was asked about first: an answer computed while a guard refused
//! part of the work (a call already being resolved, an argument already being looked at) is not stored.
use super::project::build;
use super::scope::{FileScope, Resolver};
use crate::engine::source::SourceFile;
use tree_sitter::Node;

const SOURCE: &str = "import java.util.stream.Collector;
class Shop {
  void collectors() {
    Collector.of(
        () -> new int[1],
        (a, t) -> a[0]++,
        (a, b) -> a,
        a -> a[0]);
    Collector.of(
        () -> new StringBuilder(),
        (a, t) -> a.append(t),
        (a, b) -> a,
        a -> a.toString());
  }
}
";

fn expressions<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.kind().ends_with("_expression") || node.kind() == "method_invocation" || node.kind() == "identifier" {
        out.push(node);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        expressions(child, out);
    }
}

#[test]
fn types_do_not_depend_on_the_order_of_the_questions() {
    let tree = crate::engine::runner::parse_text(SOURCE, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(SOURCE, &tree);
    let file = SourceFile { path: "Shop.java".to_string(), text: SOURCE.to_string(), tree, names, lone_returns: Vec::new() };
    let project = build(std::slice::from_ref(&file), &crate::engine::Options::default());
    let scope = FileScope::of(&file);
    let mut all = vec![];
    expressions(file.tree.root_node(), &mut all);
    let forward = Resolver::exact(&project.index, &file, &scope);
    let backward = Resolver::exact(&project.index, &file, &scope);
    let first: Vec<String> = all.iter().map(|node| format!("{:?}", forward.type_of(*node))).collect();
    let mut second: Vec<String> = all.iter().rev().map(|node| format!("{:?}", backward.type_of(*node))).collect();
    second.reverse();
    for (index, node) in all.iter().enumerate() {
        assert_eq!(first[index], second[index], "`{}` at row {}", file.text_of(*node), node.start_position().row + 1);
    }
}
