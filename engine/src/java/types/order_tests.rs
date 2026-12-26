//! A cached type must not depend on which expression was asked about first: an answer computed while a guard refused
//! part of the work (a call already being resolved, an argument already being looked at) is only given again while the
//! guards that were up when it was asked and refused are up again.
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

fn source_file(source: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(source, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(source, &tree);
    SourceFile {
        path: "Shop.java".to_string(),
        text: source.to_string(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

/// A `Map.ofEntries` table of `count` entries whose values are lambdas with parameters written without types.
fn table(count: usize) -> String {
    let entry = |at: usize| format!("    entry({at}, (out, s) -> {{ out.append(s.length()); out.append({at}); }})");
    let entries: Vec<String> = (0..count).map(entry).collect();
    let head = "import java.util.Map;\nimport java.util.function.BiConsumer;\nimport static java.util.Map.entry;\n";
    let field = "class Shop {\n  static final Map<Integer, BiConsumer<StringBuilder, String>> OUT = Map.ofEntries(\n";
    format!("{head}{field}{});\n}}\n", entries.join(",\n"))
}

/// The type of an expression, and for a lambda the type it is checked against.
fn ask(resolver: &Resolver, node: Node) -> String {
    let target = if node.kind() == "lambda_expression" {
        resolver.lambda_target(node)
    } else {
        None
    };
    let kind = resolver.type_of(node);
    format!("{kind:?} {target:?}")
}

/// The expressions of the file in a shuffled order, the same for the same seed.
fn shuffled<'a>(all: &[Node<'a>], seed: u64) -> Vec<(usize, Node<'a>)> {
    let mut order: Vec<(usize, Node<'a>)> = all.iter().copied().enumerate().collect();
    let mut state = seed;
    for at in (1..order.len()).rev() {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        order.swap(at, (state >> 33) as usize % (at + 1));
    }
    order
}

/// Every expression of the file asked first to last, last to first and in shuffled orders, each order of a fresh
/// resolver: all give the same answers. Returns how many types the resolvers worked out in all orders.
fn same_in_any_order(file: &SourceFile) -> u64 {
    let project = build(std::slice::from_ref(file), &crate::engine::Options::default());
    let scope = FileScope::of(file);
    let mut all = vec![];
    expressions(file.tree.root_node(), &mut all);
    let work = std::cell::Cell::new(0);
    let answers = |order: Vec<(usize, Node)>| {
        let resolver = Resolver::exact(&project.index, file, &scope);
        let mut found = vec![String::new(); all.len()];
        for (at, node) in order {
            found[at] = ask(&resolver, node);
        }
        work.set(work.get() + resolver.steps.get());
        found
    };
    let first = answers(all.iter().copied().enumerate().collect());
    let second = answers(all.iter().copied().enumerate().rev().collect());
    let others: Vec<Vec<String>> = (1..=4).map(|seed| answers(shuffled(&all, seed))).collect();
    for (index, node) in all.iter().enumerate() {
        let shown = format!("`{}` at row {}", file.text_of(*node), node.start_position().row + 1);
        assert_eq!(first[index], second[index], "{shown}");
        for other in &others {
            assert_eq!(first[index], other[index], "{shown}");
        }
    }
    work.get()
}

#[test]
fn types_do_not_depend_on_the_order_of_the_questions() {
    same_in_any_order(&source_file(SOURCE));
}

/// Counted in types worked out, which is the same on every machine. Twice the entries take five to six times the work;
/// typing the entries again for each other entry takes far more.
#[test]
fn the_work_for_a_table_of_lambdas_grows_with_its_size() {
    let (small, large) = (
        same_in_any_order(&source_file(&table(8))),
        same_in_any_order(&source_file(&table(16))),
    );
    assert!(large < 8 * small, "{small} types for 8 entries, {large} for 16");
}

#[test]
fn a_table_of_lambdas_is_typed_in_any_order() {
    let file = source_file(&table(30));
    same_in_any_order(&file);
    let project = build(std::slice::from_ref(&file), &crate::engine::Options::default());
    let scope = FileScope::of(&file);
    let resolver = Resolver::exact(&project.index, &file, &scope);
    let mut all = vec![];
    expressions(file.tree.root_node(), &mut all);
    for node in &all {
        resolver.type_of(*node);
    }
    let lambdas: Vec<Node> = all
        .into_iter()
        .filter(|node| node.kind() == "lambda_expression")
        .collect();
    assert_eq!(lambdas.len(), 30);
    let builder = Some(crate::java::types::model::Type::class("java.lang.StringBuilder"));
    for lambda in lambdas {
        assert_eq!(
            resolver.inferred_parameter(lambda, 0),
            builder,
            "row {}",
            lambda.start_position().row + 1
        );
    }
}

#[test]
fn every_lambda_of_a_table_is_typed_on_a_fresh_resolver() {
    let file = source_file(&table(30));
    let project = build(std::slice::from_ref(&file), &crate::engine::Options::default());
    let scope = FileScope::of(&file);
    let mut all = vec![];
    expressions(file.tree.root_node(), &mut all);
    let lambdas: Vec<Node> = all
        .into_iter()
        .filter(|node| node.kind() == "lambda_expression")
        .collect();
    let builder = Some(crate::java::types::model::Type::class("java.lang.StringBuilder"));
    let resolver = Resolver::exact(&project.index, &file, &scope);
    for lambda in &lambdas {
        assert_eq!(
            resolver.inferred_parameter(*lambda, 0),
            builder,
            "row {}",
            lambda.start_position().row + 1
        );
    }
    let resolver = Resolver::exact(&project.index, &file, &scope);
    for lambda in &lambdas {
        assert!(
            resolver.lambda_target(*lambda).is_some(),
            "row {}",
            lambda.start_position().row + 1
        );
    }
}
