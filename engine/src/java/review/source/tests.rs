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
