use crate::engine::memory::counted::{Made, allocations};
use crate::engine::source::SourceFile;
use crate::java::pmd::tree::PmdTree;
use crate::java::pmd::xpath::eval::{Focus, Machine, Seen};
use crate::java::pmd::xpath::parse::{Expr, Parser};
use crate::java::pmd::xpath::value::Item;
use crate::java::types::project::build;
use crate::java::types::scope::{FileScope, Resolver};

const CALLS: usize = 400;

fn source() -> String {
    let calls: String = (0..CALLS)
        .map(|at| format!("    if (ready) {{ list.add(\"{at}\"); }}\n"))
        .collect();
    format!("class Shop {{\n  java.util.List<String> list;\n  boolean ready;\n  void fill() {{\n{calls}  }}\n}}\n")
}

fn with_machine<T>(text: &str, ask: impl FnOnce(&Machine) -> T) -> T {
    let tree = crate::engine::runner::parse_text(text, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(text, &tree);
    let file = SourceFile {
        path: "Shop.java".into(),
        text: text.into(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let project = build(std::slice::from_ref(&file), &crate::engine::Options::default());
    let scope = FileScope::of(&file);
    let resolver = Resolver::new(&project.index, &file, &scope);
    let tree = PmdTree::build(&file, file.tree.root_node(), &resolver);
    let machine = Machine::new(&tree, &file, &resolver);
    let answer = ask(&machine);
    assert_eq!(*machine.trouble.borrow(), None);
    answer
}

fn nodes(machine: &Machine, query: &Expr) -> Vec<u32> {
    let focus = Focus {
        item: Some(&Item::Node(0)),
        position: 1,
        size: 1,
    };
    let found = machine.eval(query, &focus, &mut Vec::new());
    found
        .items()
        .iter()
        .filter_map(|item| if let Item::Node(id) = item { Some(*id) } else { None })
        .collect()
}

fn parsed(query: &str) -> Expr {
    Parser::parse(query, Vec::new()).expect("query").0
}

fn asked(query: &str) -> (usize, Made) {
    let query = parsed(query);
    with_machine(&source(), |machine| {
        nodes(machine, &query);
        let (found, made) = allocations(|| nodes(machine, &query));
        (found.len(), made)
    })
}

fn few(query: &str, wanted: usize) {
    let (found, made) = asked(query);
    assert_eq!(found, wanted, "{query}");
    let made = made.count;
    assert!(made < CALLS / 4, "{query}: {made} allocations for {CALLS} calls");
}

#[test]
fn an_attribute_is_compared_where_it_is() {
    few("//MethodCall[@MethodName = 'remove']", 0);
    few("//MethodCall[@MethodName = ('remove', 'clear')]", 0);
}

#[test]
fn a_question_about_a_step_builds_no_list() {
    few("//MethodCall[ancestor::ForStatement]", 0);
    few("//MethodCall[ArgumentList[Lambda]]", 0);
    few("//MethodCall[not(ancestor::IfStatement[@Else = false()])]", 0);
}

#[test]
fn a_question_stops_at_the_first_hit() {
    let query = "//ClassBody[.//*[starts-with(@MethodName, 'a')]]";
    let (found, made) = asked(query);
    assert_eq!(found, 1);
    assert!(made.bytes < CALLS * size_of::<Item>(), "{made:?} for a first hit");
}

#[test]
fn a_known_pattern_signature_and_type_are_looked_up_without_a_copy() {
    let plain = asked("//VariableAccess[starts-with(@Name, 'b')]").1.count;
    for asks in ["matches(@Name, '^b')", "pmd-java:typeIs('java.lang.Runnable')"] {
        let made = asked(&format!("//VariableAccess[{asks}]")).1.count;
        assert!(
            made < plain + CALLS / 4,
            "{made} allocations with {asks}, {plain} without"
        );
    }
    let called = asked("//MethodCall[starts-with(@MethodName, 'b')]").1.count;
    let signed = asked("//MethodCall[pmd-java:matchesSig('java.lang.Runnable#run()')]")
        .1
        .count;
    assert!(
        signed < called + CALLS / 4,
        "{signed} allocations with a signature, {called} without"
    );
}

#[test]
fn a_predicate_that_asks_for_a_place_is_judged_with_the_whole_step() {
    let alone = |predicate: &str| match parsed(&format!("self::*[{predicate}]")) {
        Expr::Step(_, _, predicates) => predicates.one_by_one,
        other => panic!("{other:?}"),
    };
    for predicate in [
        "1",
        "last()",
        "position() = 2",
        "not(position() = 1)",
        "@Image = last()",
        "count(B)",
        "if (@Image) then 1 else 2",
    ] {
        assert!(!alone(predicate), "{predicate}");
    }
    for predicate in [
        "@Image = 'x'",
        "B",
        "not(B[1])",
        "@Image = 'x' and C",
        "@Image is @Name",
        "some $a in B satisfies $a/@Image",
    ] {
        assert!(alone(predicate), "{predicate}");
    }
}

#[test]
fn both_ways_find_the_same_nodes() {
    let text =
        "class A { int a; int b; void m() { if (a > 1) { a = b; } else { b = a; } int c = a; } class B { int a; } }";
    let axes = [
        "self",
        "child",
        "descendant",
        "descendant-or-self",
        "parent",
        "ancestor",
        "ancestor-or-self",
        "following-sibling",
        "preceding-sibling",
        "following",
        "preceding",
    ];
    with_machine(text, |machine| {
        let mut some = 0;
        for axis in axes {
            for test in ["*", "node()", "VariableAccess", "Block", "ClassBody", "text()"] {
                for predicate in [
                    "",
                    "[@Image = 'a']",
                    "[*]",
                    "[ancestor::Block]",
                    "[@Image != 'a'][not(*)]",
                    "[1]",
                    "[last()]",
                ] {
                    for query in [
                        format!("//*/{axis}::{test}{predicate}"),
                        format!("//*[{axis}::{test}{predicate}]"),
                    ] {
                        let query = parsed(&query);
                        let quick = nodes(machine, &query);
                        machine.seen.replace(Some(Seen::default()));
                        let long = nodes(machine, &query);
                        machine.seen.replace(None);
                        assert_eq!(quick, long, "{query:?}");
                        some += usize::from(!quick.is_empty());
                    }
                }
            }
        }
        assert!(some > 300, "{some} queries found something");
    });
}

/// Methods `m0` to `m39`, each of the first ten twice with other parameters, and calls of some, one of them missing.
fn many_methods() -> String {
    let method = |at: usize| format!("  void m{at}(int a) {{ m{}(a); m{}(); }}\n", at + 1, at % 10);
    let methods: String = (0..40).map(method).collect();
    let overloads: String = (0..10).map(|at| format!("  void m{at}() {{ m{at}(1); }}\n")).collect();
    format!("class A {{\n  int m1;\n{methods}{overloads}  class B {{ void m1() {{ }} }}\n}}\n")
}

#[test]
fn children_are_the_same_by_an_attribute_as_one_by_one() {
    let conditions = [
        "[@Name = 'm3']",
        "[@Name = ('m12', 'm3', 'gone', 'm3')]",
        "[@Name = $name]",
        "[@Name = $call/@MethodName][FormalParameters/@Size = 1]",
        "[@Name = $call/@MethodName and @Arity = 0]",
        "[@Name = $call/ancestor::ClassBody/FieldDeclaration/VariableDeclarator/VariableId/@Name]",
        "[@Name = $none]",
        "[@Name = 'm3'][@Name != $name]",
        "[@Arity = 1]",
        "[@Name = 'm3' or @Name = 'm4']",
    ];
    with_machine(&many_methods(), |machine| {
        let mut some = 0;
        for condition in conditions {
            for test in ["MethodDeclaration", "*"] {
                let step = format!("ancestor::ClassBody[1]/{test}{condition}");
                for body in [step.clone(), format!("(.)[{step}]"), format!("(.)[count({step}) = 1]")] {
                    let query = parsed(&format!(
                        "//MethodCall/(let $call := ., $name := @MethodName, $none := () return {body})"
                    ));
                    let quick = nodes(machine, &query);
                    machine.seen.replace(Some(Seen::default()));
                    let long = nodes(machine, &query);
                    machine.seen.replace(None);
                    assert_eq!(quick, long, "{query:?}");
                    some += usize::from(!quick.is_empty());
                }
            }
        }
        assert!(some > 30, "{some} queries found something");
    });
}

#[test]
fn a_name_asked_for_again_does_not_visit_every_child() {
    let query = parsed(
        "//MethodCall[let $call := . return exists(ancestor::ClassBody[1]/MethodDeclaration[@Name = $call/@MethodName])]",
    );
    with_machine(&many_methods(), |machine| {
        let calls = nodes(machine, &parsed("//MethodCall")).len();
        nodes(machine, &query);
        let (found, made) = allocations(|| nodes(machine, &query).len());
        assert_eq!(found, calls - 1);
        assert!(made.count < calls * 20, "{made:?} for {calls} calls");
    });
}

#[test]
fn a_step_is_narrowed_only_where_that_leaves_few_children() {
    with_machine(&many_methods(), |machine| {
        let body = Item::Node(nodes(machine, &parsed("//ClassBody"))[0]);
        let likely = |step: &str| {
            let Expr::Step(axis, test, predicates) = parsed(step) else {
                panic!("a step");
            };
            let found = machine.likely(&body, (axis, &test), &predicates, &mut Vec::new());
            found.map(|found| found.len())
        };
        assert_eq!(
            likely("MethodDeclaration[@Name = ('m3', 'm12', 'gone', 'm3')]"),
            Some(3)
        );
        assert_eq!(likely("MethodDeclaration[@Name = 'gone']"), Some(0));
        assert_eq!(likely("ClassDeclaration[@SimpleName = 'm3']"), Some(0));
        assert_eq!(likely("MethodDeclaration[@Visibility = 'package']"), None);
        assert_eq!(likely("MethodDeclaration[@Arity = 1]"), None);
        assert_eq!(likely("MethodDeclaration[@Image = 'm3']"), None);
        assert_eq!(likely("*[@Name = 'm3']"), None);
    });
}

#[test]
fn a_name_that_is_no_text_is_still_an_error() {
    with_machine(&many_methods(), |machine| {
        for value in ["1", "(1, 'm3')", "true()"] {
            nodes(
                machine,
                &parsed(&format!("//ClassBody/MethodDeclaration[@Name = {value}]")),
            );
            let trouble = machine.trouble.take();
            assert!(
                trouble.is_some_and(|text| text.starts_with("cannot compare a string")),
                "{value}"
            );
        }
    });
}
