use super::BooleanFlagParameter;
use crate::engine::FileRule;
use crate::engine::source::SourceFile;

fn lines(text: &str) -> Vec<usize> {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let file = SourceFile {
        path: "src/a.rs".into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
    };
    let rule = BooleanFlagParameter::default();
    let mut out = Vec::new();
    rule.check(&file, &mut out);
    rule.finish(&(), &mut out);
    out.iter().map(|found| found.line).collect()
}

#[test]
fn reports_a_flag_a_caller_writes_out() {
    assert_eq!(
        lines(
            "pub fn render(compact: bool) -> u8 { if compact { 1 } else { 2 } }\nfn main() { render(true); render(false); }"
        ),
        [1]
    );
    assert_eq!(
        lines(
            "pub fn a(x: u8, on: bool) { if !on && x > 0 { b() } }\nfn main() { crate::a(1, false); crate::a(2, true); }"
        ),
        [1]
    );
}

#[test]
fn stays_silent_when_no_caller_writes_the_value() {
    let one = "pub fn f(on: bool) { if on { a() } }\nfn main() { f(false); f(false); }";
    assert_eq!(lines(one), [0; 0]);
    let mixed = "pub fn f(on: bool) { if on { a() } }\nfn main(c: bool) { f(true); f(c); }";
    assert_eq!(lines(mixed), [0; 0]);
    assert_eq!(
        lines("pub fn render(compact: bool) { if compact { a() } }\nfn main(c: bool) { render(c); }"),
        [0; 0]
    );
    let tested = "pub fn f(on: bool) { if on { a() } }\n#[test]\nfn t() { f(true); f(false); }";
    assert_eq!(lines(tested), [0; 0]);
}

#[test]
fn stays_silent_when_the_value_is_data() {
    for body in [
        "store(on); if on { a() }",
        "S { on }; if on { a() }",
        "println!(\"{on}\"); if on { a() }",
        "let x = on == y;",
    ] {
        let text = format!("pub fn f(on: bool) {{ {body} }}\nfn main() {{ f(true); f(false); }}");
        assert_eq!(lines(&text), [0; 0], "{body}");
    }
}

#[test]
fn stays_silent_on_members_setters_private_and_shared_names() {
    for text in [
        "struct S; impl S { pub fn f(on: bool) { if on { a() } } }\nfn main() { f(true); f(false); }",
        "pub fn set_loud(on: bool) { if on { a() } }\nfn main() { set_loud(true); set_loud(false); }",
        "fn f(on: bool) { if on { a() } }\nfn main() { f(true); f(false); }",
        "pub fn f(on: bool) { if on { a() } }\nmod m { fn f() {} }\nfn main() { f(true); f(false); }",
        "pub fn new(on: bool) { if on { a() } }\nfn main() { Thing::new(true); Thing::new(false); }",
    ] {
        assert_eq!(lines(text), [0; 0], "{text}");
    }
}
