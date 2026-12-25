use super::{Node, Parser};
use crate::engine::Language;
use std::collections::HashMap;
use std::fmt::Arguments;
use tree_sitter_library as library;

type Theirs<'t> = library::Node<'t>;

/// How many children of a node are compared, as each step back through them starts over in the library.
const CHILDREN: usize = 200;

/// The grammar puts an empty `;` after the `1`.
const MISSING_TOKEN: &str = "class A { int f() { return 1 } }";

/// One file read both ways: the nodes of both trees in the same order, and the place of each by its id.
struct Pair<'t> {
    theirs: Vec<Theirs<'t>>,
    ours: Vec<Node<'t>>,
    places: HashMap<usize, usize>,
    own_places: HashMap<usize, usize>,
}

fn all_of(root: Theirs<'_>) -> Vec<Theirs<'_>> {
    let mut found = Vec::new();
    let mut cursor = root.walk();
    loop {
        found.push(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return found;
            }
        }
    }
}

/// How many levels the deepest node lies below the root, by a walk of the library's tree.
fn depth_of(root: Theirs<'_>) -> usize {
    let mut cursor = root.walk();
    let mut deepest = 0;
    loop {
        deepest = deepest.max(cursor.depth() as usize);
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return deepest;
            }
        }
    }
}

impl<'t> Pair<'t> {
    fn new(root: Theirs<'t>, own_root: Node<'t>) -> Pair<'t> {
        let theirs = all_of(root);
        let mut ours = Vec::new();
        crate::engine::source::walk(own_root, |node| ours.push(node));
        assert_eq!(theirs.len(), ours.len());
        let places = theirs
            .iter()
            .enumerate()
            .map(|(place, node)| (node.id(), place))
            .collect();
        let own_places = ours
            .iter()
            .enumerate()
            .map(|(place, node)| (node.id(), place))
            .collect();
        Pair {
            theirs,
            ours,
            places,
            own_places,
        }
    }

    fn same(&self, their: Option<Theirs>, our: Option<Node>, at: Arguments) {
        let place = their.map(|node| self.places[&node.id()]);
        assert_eq!(place, our.map(|node| self.own_places[&node.id()]), "{at}");
    }

    fn same_itself(&self, their: Theirs, our: Node, at: Arguments) {
        assert_eq!((their.kind(), their.kind_id()), (our.kind(), our.kind_id()), "{at}");
        assert_eq!(their.byte_range(), our.byte_range(), "{at}");
        let points = [their.start_position(), their.end_position()].map(|point| (point.row, point.column));
        let own_points = [our.start_position(), our.end_position()].map(|point| (point.row, point.column));
        assert_eq!(points, own_points, "{at}");
        let flags = [
            their.is_named(),
            their.is_extra(),
            their.is_missing(),
            their.is_error(),
            their.has_error(),
        ];
        let own_flags = [
            our.is_named(),
            our.is_extra(),
            our.is_missing(),
            our.is_error(),
            our.has_error(),
        ];
        assert_eq!(flags, own_flags, "{at}");
        assert_eq!(their.child_count(), our.child_count(), "{at}");
        assert_eq!(their.named_child_count(), our.named_child_count(), "{at}");
    }

    fn same_field(&self, their: Theirs, our: Node, field: &str, at: Arguments) {
        self.same(their.child_by_field_name(field), our.child_by_field_name(field), at);
        let (mut cursor, mut own_cursor) = (their.walk(), our.walk());
        let mut own = our.children_by_field_name(field, &mut own_cursor);
        for child in their.children_by_field_name(field, &mut cursor) {
            self.same(Some(child), own.next(), at);
        }
        assert_eq!(own.next(), None, "{at}");
    }

    fn same_lowest(&self, start: usize, end: usize, at: Arguments) {
        let (root, own_root) = (self.theirs[0], self.ours[0]);
        let own = own_root.descendant_for_byte_range(start, end);
        self.same(root.descendant_for_byte_range(start, end), own, at);
        let own = own_root.named_descendant_for_byte_range(start, end);
        self.same(root.named_descendant_for_byte_range(start, end), own, at);
    }

    /// The library's own steps to the siblings, which pass over an empty one (see `missing_token_is_a_sibling`).
    fn same_siblings(&self, their: Theirs, our: Node, at: Arguments) {
        let empty = |child: Node| child.byte_range().is_empty();
        let beside_empty = our
            .parent()
            .is_some_and(|above| above.children(&mut above.walk()).any(empty));
        if beside_empty {
            return;
        }
        self.same(their.next_sibling(), our.next_sibling(), at);
        self.same(their.prev_sibling(), our.prev_sibling(), at);
        self.same(their.next_named_sibling(), our.next_named_sibling(), at);
        self.same(their.prev_named_sibling(), our.prev_named_sibling(), at);
    }

    fn same_children(&self, their: Theirs, our: Node, at: Arguments) {
        let mut cursor = their.walk();
        let below: Vec<Theirs> = their.children(&mut cursor).collect();
        for (index, child) in below.iter().enumerate().take(CHILDREN) {
            let number = index as u32;
            let own = our.child(number).expect("a child");
            self.same(Some(*child), Some(own), at);
            assert_eq!(
                their.field_name_for_child(number),
                our.field_name_for_child(number),
                "{at} {index}"
            );
            assert_eq!(own.parent(), Some(our), "{at}");
            self.same(index.checked_sub(1).map(|before| below[before]), own.prev_sibling(), at);
            self.same(below.get(index + 1).copied(), own.next_sibling(), at);
        }
        let named: Vec<Theirs> = below.into_iter().filter(|node| node.is_named()).collect();
        for (index, child) in named.iter().enumerate().take(CHILDREN) {
            let own = our.named_child(index as u32).expect("a named child");
            self.same(Some(*child), Some(own), at);
            self.same(
                index.checked_sub(1).map(|before| named[before]),
                own.prev_named_sibling(),
                at,
            );
            self.same(named.get(index + 1).copied(), own.next_named_sibling(), at);
        }
    }
}

/// Compares everything a node answers with what the parser library answers; gives the number of nodes.
fn compare(name: &str, text: &str, grammar: &library::Language) -> usize {
    let mut parser = library::Parser::new();
    parser.set_language(grammar).expect("grammar");
    let tree = parser.parse(text, None).expect("tree");
    let mut own = Parser::new();
    own.set_language(grammar).expect("grammar");
    let flat = own.parse(text, None).expect("flat tree");
    let pair = Pair::new(tree.root_node(), flat.root_node());
    assert_eq!(depth_of(tree.root_node()), flat.depth(), "{name}");
    let fields: Vec<&str> = (1..=grammar.field_count() as u16)
        .filter_map(|id| grammar.field_name_for_id(id))
        .collect();
    for (their, our) in pair.theirs.iter().zip(&pair.ours) {
        pair.same_itself(*their, *our, format_args!("{name}: {our:?}"));
        for field in &fields {
            pair.same_field(*their, *our, field, format_args!("{name}: {our:?} {field}"));
        }
        let (start, end) = (their.start_byte(), their.end_byte());
        for (start, end) in [(start, end), (start, start), (end, end), (start + 1, end)] {
            pair.same_lowest(start, end, format_args!("{name}: {our:?} {start} {end}"));
        }
        pair.same_siblings(*their, *our, format_args!("{name}: {our:?}"));
        pair.same_children(*their, *our, format_args!("{name}: {our:?}"));
    }
    if !tree.root_node().has_error() {
        assert_eq!(tree.root_node().to_sexp(), flat.root_node().to_sexp(), "{name}");
    }
    pair.ours.len()
}

/// Compares every `step`th file of the test folders, and the texts of `more`.
fn compare_all(folder: &str, step: usize, language: &dyn Language, more: &[&str]) {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(folder);
    let paths = crate::engine::runner::collect_files(&[tests], language);
    let named = |path: &std::path::PathBuf| Some((path.display().to_string(), std::fs::read_to_string(path).ok()?));
    let read = paths.iter().step_by(step).filter_map(named);
    let written = more.iter().map(|text| (format!("{text:?}"), text.to_string()));
    let nodes: usize = read
        .chain(written)
        .map(|(name, text)| compare(&name, &text, &language.grammar()))
        .sum();
    assert!(nodes > 10_000, "{nodes} nodes");
}

#[test]
fn java_nodes_answer_as_the_parser_library_does() {
    let broken = [
        "",
        "\n\n",
        "class A { void f( { = ) } ) @@ class",
        "class A { int x = ; é }\n// end",
        "class A { int f( return 1 } }",
        MISSING_TOKEN,
        "class int f() String name = 1; } class B extends { }",
    ];
    compare_all("fixtures", 20, &crate::java::Java, &broken);
}

#[test]
fn rust_nodes_answer_as_the_parser_library_does() {
    let broken = [
        "",
        "fn f( { let = 1; ) }",
        "fn f() -> { é }",
        "struct S { a: , }",
        "fn name a: u8) -> { x.f(",
        "#[a] /* b */ fn /* c */ f /* d */ () {}",
    ];
    compare_all("", 1, &crate::rust::Rust, &broken);
}

#[test]
fn missing_token_is_a_sibling() {
    let grammar = crate::java::Java.grammar();
    let mut parser = library::Parser::new();
    parser.set_language(&grammar).expect("grammar");
    let tree = parser.parse(MISSING_TOKEN, None).expect("tree");
    let mut own = Parser::new();
    own.set_language(&grammar).expect("grammar");
    let flat = own.parse(MISSING_TOKEN, None).expect("flat tree");
    let at = MISSING_TOKEN.find('1').expect("the literal");
    let their = tree
        .root_node()
        .descendant_for_byte_range(at, at + 1)
        .expect("their literal");
    let our = flat
        .root_node()
        .descendant_for_byte_range(at, at + 1)
        .expect("our literal");
    let missing = our.next_sibling().expect("the missing token");
    assert_eq!(
        (our.kind(), missing.kind(), missing.is_missing()),
        ("decimal_integer_literal", ";", true)
    );
    assert_eq!(missing.prev_sibling(), Some(our));
    assert_eq!(
        their.parent().map(|above| above.child_count()),
        our.parent().map(|above| above.child_count())
    );
    assert!(
        their.next_sibling().is_none(),
        "the library now gives the missing token too"
    );
}

#[test]
fn every_range_below_every_node_has_the_lowest_node_the_parser_library_gives() {
    let rust = "fn f(a: u8) { let x = (a, 1) ; g!(x);\n // end\n}\n\nstruct S ;  ";
    let languages: [(&str, &dyn Language); 3] = [
        (MISSING_TOKEN, &crate::java::Java),
        (rust, &crate::rust::Rust),
        ("fn f( { let 1", &crate::rust::Rust),
    ];
    for (text, language) in languages {
        let mut parser = library::Parser::new();
        parser.set_language(&language.grammar()).expect("grammar");
        let tree = parser.parse(text, None).expect("tree");
        let mut own = Parser::new();
        own.set_language(&language.grammar()).expect("grammar");
        let flat = own.parse(text, None).expect("flat tree");
        let pair = Pair::new(tree.root_node(), flat.root_node());
        for (start, end) in (0..=text.len()).flat_map(|start| (start..=text.len()).map(move |end| (start, end))) {
            for (their, our) in pair.theirs.iter().zip(&pair.ours) {
                let at = format_args!("{start}..{end} below {our:?} of {text:?}");
                pair.same(
                    their.descendant_for_byte_range(start, end),
                    our.descendant_for_byte_range(start, end),
                    at,
                );
                pair.same(
                    their.named_descendant_for_byte_range(start, end),
                    our.named_descendant_for_byte_range(start, end),
                    at,
                );
            }
        }
    }
}
