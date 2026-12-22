//! Overloads picked by what a lambda returns.
use super::project::build;
use super::scope::{FileScope, Resolver};
use crate::engine::source::SourceFile;
use tree_sitter::Node;

const LOGGING: &str = "interface Supplier<T> { T get(); }
class Message {}
class Text {}
interface MessageSupplier { Message get(); }
class Logger {
  void warn(Supplier<?> supplier, Object cause) {}
  void warn(MessageSupplier supplier, Object cause) {}
}
class Shop {
  Message message;
  Text text;
  Object shadowed;
  Message made() { return message; }
  <X> X any() { return null; }
  void log(Logger logger) {
    logger.warn(() -> \"a\" + text, null);
    logger.warn(() -> text, null);
    logger.warn(() -> (Object) message, null);
    logger.warn(() -> { return \"a\"; }, null);
    logger.warn(() -> { return 1; }, null);
    logger.warn(() -> { if (text != null) { return message; } return text; }, null);
    logger.warn(() -> message, null);
    logger.warn(() -> made(), null);
    logger.warn(() -> { interface Named { default Text name() { return null; } } return message; }, null);
    logger.warn(() -> any(), null);
    logger.warn(() -> null, null);
    if (shadowed instanceof Message shadowed) { logger.warn(() -> shadowed, null); }
    logger.warn(() -> { Supplier<Text> inner = () -> { return text; }; return message; }, null);
  }
}
";

fn calls<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.kind() == "method_invocation" {
        out.push(node);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        calls(child, out);
    }
}

/// Each call of the file with the class that declares the method picked and that method's first parameter.
fn picked(source: &str) -> Vec<(String, Option<String>)> {
    let tree = crate::engine::runner::parse_text(source, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(source, &tree);
    let file = SourceFile { path: "Shop.java".to_string(), text: source.to_string(), tree, names, lone_returns: Vec::new() };
    let project = build(std::slice::from_ref(&file), &crate::engine::Options::default());
    let scope = FileScope::of(&file);
    let resolver = Resolver::new(&project.index, &file, &scope);
    let mut all = vec![];
    calls(file.tree.root_node(), &mut all);
    all.into_iter()
        .map(|call| {
            let found = resolver.resolve_call(call).map(|found| {
                let first = found.method.parameters.first().map_or(String::new(), |kind| kind.name());
                format!("{}({first})", found.declaring)
            });
            (file.text_of(call).to_string(), found)
        })
        .collect()
}

#[test]
fn a_lambda_result_the_function_cannot_take_rules_the_overload_out() {
    let found = picked(LOGGING);
    let warnings: Vec<Option<&str>> = found.iter().filter(|(call, _)| call.starts_with("logger.warn")).map(|(_, to)| to.as_deref()).collect();
    let plain = Some("Logger(Supplier)");
    let message = Some("Logger(MessageSupplier)");
    assert_eq!(warnings, [plain, plain, plain, plain, plain, plain, message, message, message, message, message, message, message]);
}
