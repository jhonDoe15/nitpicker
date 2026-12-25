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
        above: Default::default(),
        patterns: Default::default(),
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

#[test]
fn stays_silent_when_a_call_may_go_unseen() {
    let f = "pub fn f(on: bool) { if on { a() } }\nfn main(c: bool) { f(true); f(false); ";
    for rest in [
        "v.for_each(f); }",
        "let h = f; h(c); }",
        "call!(f(c)); }",
        "}\nuse m::f as g;",
        "}\nuse other::f;",
        "}\nfn g(f: fn(bool)) {}",
        "}\nextern \"C\" { pub fn f(on: bool); }",
    ] {
        assert_eq!(lines(&format!("{f}{rest}")), [0; 0], "{rest}");
    }
}

#[test]
fn follows_calls_and_imports_through_the_modules_of_the_function() {
    let f = "pub fn f(on: bool) { if on { a() } }\nuse crate::a::{f, g};\n";
    let own = format!("{f}fn main() {{ a::f(true); self::f::<u8>(false); }}");
    assert_eq!(lines(&own), [1]);
    for other in [
        "other::f(true); other::f(false);",
        "Door::<u8>::f(true); <Gate>::f(false);",
    ] {
        assert_eq!(lines(&format!("{f}fn main() {{ {other} }}")), [0; 0], "{other}");
    }
}

#[test]
fn stays_silent_when_the_signature_or_the_arms_fix_the_shape() {
    for function in [
        "#[tauri::command]\npub fn f(on: bool) { if on { a() } }",
        "pub extern \"C\" fn f(on: bool) { if on { a() } }",
        "pub(self) fn f(on: bool) { if on { a() } }",
        "pub fn f(on: bool) { match on { value => b(value) } }",
        "pub fn from_f(on: bool) { if on { a() } }",
    ] {
        let name = if function.contains("from_f") { "from_f" } else { "f" };
        let text = format!("{function}\nfn main() {{ {name}(true); {name}(false); }}");
        assert_eq!(lines(&text), [0; 0], "{function}");
    }
    let arms =
        "#[inline]\npub fn f(on: bool) { match on { true => a(), false => b() } }\nfn main() { f(true); f(false); }";
    assert_eq!(lines(arms), [2]);
}
