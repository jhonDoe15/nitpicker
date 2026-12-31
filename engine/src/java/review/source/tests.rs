use super::{Source, Span};

fn frames(source: &str, kotlin: bool) -> Vec<String> {
    let source = Source::read(source, kotlin);
    let shown = source.frames.iter().map(|frame| {
        let params: Vec<&str> = frame.params.iter().map(|param| param.name).collect();
        format!("{}({}) {}", frame.name, params.join(","), source.joined(frame.body))
    });
    shown.collect()
}

#[test]
fn reads_java_methods_with_their_parameters() {
    let source = "class A { A(Map<K, V> m) { x(); } @Ann(1) int f(final int a, String... b) throws E \
        { return new B(a); } \
                  abstract int g(); void h() { if (a) { b(); } } }";
    assert_eq!(
        frames(source, false),
        ["A(m) x();", "f(a,b) returnnewB(a);", "h() if(a){b();}"]
    );
}

#[test]
fn reads_kotlin_functions_with_expression_bodies_and_defaults() {
    let source = "fun a(b: Int = 2, c: Map<K, V>) = b +\n 1\nfun interface D { fun e() }\nfun String.f() { g() }";
    assert_eq!(frames(source, true), ["a(b,c) b+1", "f() g()"]);
    let source = Source::read(source, true);
    assert_eq!(
        source.joined(source.frames[0].params[0].default.expect("a default")),
        "2"
    );
}

#[test]
fn finds_the_innermost_method_of_a_token() {
    let source = Source::read(
        "class A { int x; void f() { new B() { void g() { h(); } }; i(); } }",
        false,
    );
    let method = |name: &str| {
        let at = (0..source.len()).find(|at| source.text(*at) == name).expect("the name");
        source.frame_at(at).map(|frame| source.frames[frame].name)
    };
    assert_eq!([method("x"), method("h"), method("i")], [None, Some("g"), Some("f")]);
}

#[test]
fn splits_at_commas_outside_brackets_and_type_arguments() {
    let source = Source::read("a, f(b, c), new M<K, V>(), d", false);
    let parts: Vec<String> = source
        .split(Span::new(0, source.len()))
        .into_iter()
        .map(|part| source.joined(part))
        .collect();
    assert_eq!(parts, ["a", "f(b,c)", "newM<K,V>()", "d"]);
}

#[test]
fn walks_back_over_groups() {
    let source = Source::read("a.b(c, d)[0]", false);
    let steps: Vec<_> = source
        .backward(source.len() - 1)
        .map(|step| (step.end, step.group))
        .collect();
    assert_eq!(steps, [(8, true), (3, true), (2, false), (1, false), (0, false)]);
}

#[test]
fn tells_a_creation_from_a_call() {
    let source = Source::read("new a.B<C>() f()", false);
    assert!(source.is_creation(7));
    assert!(!source.is_creation(10));
}

#[test]
fn takes_parameters_only_from_typed_declarations() {
    assert_eq!(frames("void f(value) { }", false), ["f() "]);
    assert_eq!(frames("fun f(value) = 1", true), ["f() 1"]);
}

#[test]
fn has_no_method_without_a_body_or_a_parameter_list() {
    assert!(frames("fun", true).is_empty());
    assert!(frames("interface A { fun f(): Int; val b: Int }", true).is_empty());
}

#[test]
fn leaves_what_lies_between_parameters_and_body_out_of_a_method() {
    let source = Source::read("void f(int a) throws E { g(); }", false);
    assert_eq!(
        [0, 3, 6, 9].map(|index| source.frame_at(index)),
        [None, Some(0), None, Some(0)]
    );
}

#[test]
fn pairs_no_bracket_with_a_closer_that_nothing_opened() {
    let source = Source::read(") (", false);
    assert_eq!([0, 1, -1, 9].map(|index| source.partner(index)), [-1; 4]);
    assert_eq!((source.opener(9), source.line(9), source.text(-1)), (-1, 0, ""));
}
