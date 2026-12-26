//! Overloads picked by what a lambda returns, and members of values typed by a type variable.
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

const BOUNDS: &str = "interface List<E> { E get(int at); }
interface Named { Text name(); }
class Text { int length() { return 0; } }
class Box<T> { T value; T open() { return value; } }
class Shop<E extends List<Text>> {
  E held;
  E mine() { return held; }
  <T> void unbounded(T item) { item.hashCode(); }
  <T extends List<Text>> void generic(T item) { item.get(0).length(); }
  <T extends U, U extends List<Text>> void chained(T item) { item.get(0).length(); }
  <T extends Box<Text>> void field(T box) { box.value.length(); box.open().length(); }
  <T extends Named & List<Text>> void both(T item) { item.get(0).length(); item.name().length(); }
  void own() { held.get(0).length(); mine().get(0).length(); }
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

fn parsed(path: &str, source: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(source, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(source, &tree);
    SourceFile {
        path: path.to_string(),
        text: source.to_string(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

/// Each call of the file with the class that declares the method picked and that method's first parameter.
fn picked(source: &str, symbolic: bool) -> Vec<(String, Option<String>)> {
    let file = parsed("Shop.java", source);
    let project = build(std::slice::from_ref(&file), &crate::engine::Options::default());
    let scope = FileScope::of(&file);
    let resolver = Resolver::new(&project.index, &file, &scope);
    let resolver = if symbolic { resolver.symbolic() } else { resolver };
    let mut all = vec![];
    calls(file.tree.root_node(), &mut all);
    all.into_iter()
        .map(|call| {
            let found = resolver.resolve_call(call).map(|found| {
                let first = found
                    .method
                    .parameters
                    .first()
                    .map_or(String::new(), super::model::Type::name);
                format!("{}({first})", found.declaring)
            });
            (file.text_of(call).to_string(), found)
        })
        .collect()
}

#[test]
fn a_lambda_result_the_function_cannot_take_rules_the_overload_out() {
    let found = picked(LOGGING, false);
    let warnings: Vec<Option<&str>> = found
        .iter()
        .filter(|(call, _)| call.starts_with("logger.warn"))
        .map(|(_, to)| to.as_deref())
        .collect();
    let plain = Some("Logger(Supplier)");
    let message = Some("Logger(MessageSupplier)");
    assert_eq!(
        warnings,
        [
            plain, plain, plain, plain, plain, plain, message, message, message, message, message, message, message
        ]
    );
}

#[test]
fn members_of_a_type_variable_come_from_its_bounds() {
    let wanted = [
        "java.lang.Object()",
        "Text()",
        "List(int)",
        "Text()",
        "List(int)",
        "Text()",
        "Text()",
        "Box()",
        "Text()",
        "List(int)",
        "Text()",
        "Named()",
        "Text()",
        "List(int)",
        "Text()",
        "List(int)",
        "Shop()",
    ];
    for symbolic in [false, true] {
        let found: Vec<Option<String>> = picked(BOUNDS, symbolic).into_iter().map(|(_, to)| to).collect();
        assert_eq!(found, wanted.map(|to| Some(to.to_string())), "symbolic: {symbolic}");
    }
}

const INVARIANT: &str = "interface Iterable<T> {}
interface Collection<E> extends Iterable<E> {}
interface List<E> extends Collection<E> {}
interface Named {}
class Text {}
class Loud extends Text {}
class Names implements List<Text> {}
class Bare implements List {}
class Out {
  void bound(Collection<Text> values) {}
  void bound(Object value) {}
  void field(Collection<Text> values, String name) {}
  void field(Iterable<?> values, String name) {}
  void wide(Collection<? extends Text> values) {}
  void wide(Iterable<?> values) {}
  void low(Collection<? super Loud> values) {}
  void low(Iterable<?> values) {}
  void boxed(Collection<Text> values) {}
  void boxed(Object... values) {}
  void deep(List<List<Text>> values) {}
  void deep(Iterable<?> values) {}
  void only(Collection<Text> values) {}
  <T> void open(Collection<T> values) {}
  <T> void open(Iterable<?> values) {}
}
class Shop {
  List<Text> texts; List<Loud> louds; List<Integer> numbers; List raw; Names names; Bare bare;
  List<List<Loud>> nested; List<List<Text>> same;
  <X> List<X> any() { return null; }
  <X> List<X> any(X one) { return null; }
  List<Loud> loud(int size) { return null; }
  <X extends Collection<Text>> void one(Out out, X values) { out.bound(values); }
  <X extends Named & Collection<Text>> void two(Out out, X values) { out.bound(values); }
  void run(Out out) {
    out.field(texts, \"a\"); out.field(louds, \"a\"); out.field(raw, \"a\"); out.field(names, \"a\"); out.field(bare, \"a\"); out.field(any(), \"a\");
    out.wide(louds); out.wide(numbers); out.wide(raw);
    out.low(texts); out.low(louds); out.low(numbers);
    out.boxed(texts); out.boxed(louds);
    out.deep(same); out.deep(nested);
    out.only(louds);
    out.open(louds);
    out.field(loud(1), \"a\"); out.field(any(new Text()), \"a\");
  }
}
";

#[test]
fn an_overload_whose_type_arguments_differ_does_not_apply() {
    let found = picked(INVARIANT, false);
    let first: Vec<(&str, String)> = found
        .iter()
        .filter(|(call, _)| call.starts_with("out."))
        .map(|(call, to)| (call.as_str(), to.clone().unwrap_or_default()))
        .collect();
    let wanted = [
        "Collection",
        "Collection",
        "Collection",
        "Iterable",
        "Collection",
        "Collection",
        "Collection",
        "Collection",
        "Collection",
        "Iterable",
        "Collection",
        "Collection",
        "Collection",
        "Iterable",
        "Collection",
        "java.lang.Object[]",
        "List",
        "Iterable",
        "Collection",
        "Collection",
        "Iterable",
        "Collection",
    ];
    for ((call, to), wanted) in first.iter().zip(wanted) {
        assert_eq!(*to, format!("Out({wanted})"), "{call}");
    }
    assert_eq!(first.len(), wanted.len());
}

const TARGETS: &str = "interface Params {}
interface Builder { Builder start(String name); Builder field(String name, boolean on); }
interface Content { Builder write(Builder builder, Params params); default boolean fragment() { return true; } }
interface Reference { int length(); byte get(int at); }
class Compressed {
  Compressed(Content content) {}
  Compressed(Content content, Params params) {}
  Compressed(Reference bytes) {}
  Compressed(byte[] bytes) {}
  Compressed(String text) {}
}
interface Message { Message properties(); }
interface Poster { Message post(Message message); }
interface Correlation {}
class Template {
  void send(Object message) {}
  void send(String key, Object message) {}
  void send(String key, Object message, Poster poster) {}
  void send(String exchange, String key, Object message) {}
  void send(Object message, Poster poster, Correlation data) {}
}
interface Named { default boolean matches(Message text) { return false; } }
interface Kind extends Named { default boolean matches(Address address) { return true; } boolean matches(String name); }
interface Held<T> { void hold(T item); default void drop(T item) {} }
interface Filled extends Held<String> { default void hold(String item) {} void fill(String item); }
class Search { Search by(Kind kind) { return this; } Search fill(Filled filled) { return this; } void run() {} }
interface Address { boolean local(); }
interface Filter { boolean matches(Address address); }
class Shop {
  static final Compressed FIELD;
  boolean plain(String name) { return true; }
  static { FIELD = new Compressed((builder, params) -> builder.start(\"a\").field(\"b\", false).start(\"c\")); }
  void targets(Template template, Filter ours) {
    Filter result = null;
    result = (address) -> ours.matches(address) && address.local();
    template.send(\"foo\", \"text\", (message) -> { message.properties(); return message; });
    template.send(\"foo\", null, (message) -> message.properties());
    new Search().by(\"a\"::equals).by(this::plain).by((name) -> name.isEmpty()).fill((item) -> item.trim()).run();
  }
}
";

#[test]
fn a_lambda_takes_its_parameter_types_from_the_place_it_stands_in() {
    let found = picked(TARGETS, false);
    let missing: Vec<&String> = found
        .iter()
        .filter(|(_, to)| to.is_none())
        .map(|(call, _)| call)
        .collect();
    assert_eq!(missing, Vec::<&String>::new());
}

#[test]
fn a_chain_of_any_length_is_typed() {
    let chain = ".start(\"a\").field(\"b\", false)".repeat(200);
    let source = TARGETS.replace(".start(\"a\").field(\"b\", false)", &chain);
    for symbolic in [false, true] {
        let found = picked(&source, symbolic);
        assert!(found.len() > 400);
        let missing = found.iter().filter(|(_, to)| to.is_none()).count();
        assert_eq!(missing, 0, "symbolic: {symbolic}");
    }
}

#[test]
fn a_static_import_brings_in_a_member_type_the_named_class_inherits() {
    let holder = "package q; public class Holder implements Marked { public @interface Nullable {} private static class Hidden {} static class Near {} }";
    let files = |import: &str, wide: &str| {
        let user = format!("package a; {import} {wide} class A {{}}");
        [
            ("A.java", user.as_str()),
            ("Holder.java", holder),
            ("Marked.java", "package q; public interface Marked { class Tag {} }"),
            ("Sub.java", "package q; public class Sub extends Holder {}"),
            ("Nullable.java", "package w; public @interface Nullable {}"),
            ("Hidden.java", "package w; public class Hidden {}"),
            ("Near.java", "package w; public class Near {}"),
            ("Tag.java", "package w; public class Tag {}"),
        ]
        .map(|(path, source)| parsed(path, source))
    };
    let resolved = |import: &str, wide: &str, name: &str| {
        let files = files(import, wide);
        let project = build(&files, &crate::engine::Options::default());
        let scope = FileScope::of(&files[0]);
        let resolver = Resolver::new(&project.index, &files[0], &scope);
        resolver.class_name(files[0].tree.root_node(), name)
    };
    let named = |import: &str, name: &str| resolved(import, "import w.*;", name);
    for name in ["Nullable", "Tag"] {
        let owner = if name == "Tag" { "q.Marked" } else { "q.Holder" };
        assert_eq!(
            named(&format!("import static q.Sub.{name};"), name),
            Some(format!("{owner}.{name}"))
        );
        assert_eq!(
            resolved("import static q.Sub.*;", "", name),
            Some(format!("{owner}.{name}"))
        );
    }
    assert_eq!(
        named("import static q.Holder.Nullable;", "Nullable").as_deref(),
        Some("q.Holder.Nullable")
    );
    for name in ["Hidden", "Near"] {
        assert_eq!(
            named(&format!("import static q.Sub.{name};"), name),
            Some(format!("w.{name}"))
        );
    }
}

const SELF_BOUNDED: &str = "abstract class Scanner<E, I extends Scanner<E, I>.Base, J extends @Named Comparable<J>> {
  abstract class Base { E entry; }
  I iterator;
  J other;
  void read() {
    iterator.entry.hashCode();
    other.hashCode();
  }
}
@interface Named {}
";

#[test]
fn a_bound_that_names_its_own_variable_through_an_inner_class_or_an_annotation_ends() {
    for symbolic in [false, true] {
        assert_eq!(picked(SELF_BOUNDED, symbolic).len(), 2, "symbolic: {symbolic}");
    }
}

const CIRCULAR: &str = "class One<T extends T> { T value; void read() { value.hashCode(); } }
class Two<A extends B, B extends A> { A value; void read() { value.hashCode(); } }
class Three<A extends B, B extends C, C extends A> { A value; void read() { value.hashCode(); } }
class Marked<T extends @Named T> { T value; void read() { value.hashCode(); } }
class Several<A extends B & Runnable, B extends A & Runnable> { A value; void read() { value.hashCode(); } }
@interface Named {}
";

#[test]
fn bounds_that_go_round_in_a_circle_end() {
    for symbolic in [false, true] {
        assert_eq!(picked(CIRCULAR, symbolic).len(), 5, "symbolic: {symbolic}");
    }
}
