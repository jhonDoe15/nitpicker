use super::{Js, static_value};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::View;
use oxc_semantic::SemanticBuilder;

/// The static value of the initializer of the last `const value` in `text`.
fn value_of(text: &str) -> Option<Js> {
    crate::typescript::with_parsed("a.ts", text, |file| {
        let built = SemanticBuilder::new().with_build_nodes(true).build(file.program);
        let view = View::of(file.program, file.halves);
        let scopes = Scopes::of(&built.semantic, &view);
        let declarator = view.nodes().filter(|node| node.is("VariableDeclarator") && node.node("id").and_then(|id| id.name()).as_deref() == Some("value")).last().expect("value");
        static_value(&scopes, declarator.node("init").expect("init"))
    })
}

fn text(found: &str) -> Option<Js> {
    Some(Js::Str(found.to_string()))
}

#[test]
fn strings_join_through_operators_templates_and_constants() {
    assert_eq!(value_of("const value = 'Na' + 'N';"), text("NaN"));
    assert_eq!(value_of("const value = `N${'a'}N`;"), text("NaN"));
    assert_eq!(value_of("const N = 'NaN'; const value = N;"), text("NaN"));
    assert_eq!(value_of("let n = 'Na'; const value = n + 'N';"), text("NaN"));
    assert_eq!(value_of("let n = 'Na'; n += 'N'; const value = n;"), None);
    assert_eq!(value_of("const value = String(NaN);"), text("NaN"));
    assert_eq!(value_of("const value = 0 / 0 + '';"), text("NaN"));
    assert_eq!(value_of("const value = `${[1, [2, null]]}|${{}}|${undefined}|${1e21}|${-0}`;"), text("1,2,|[object Object]|undefined|1e+21|0"));
    assert_eq!(value_of("const value = ('ab' as string)!.length;"), Some(Js::Num(2.0)));
    assert_eq!(value_of("const xs = ['a']; xs.push('b'); const value = xs[0];"), None);
    assert_eq!(value_of("const value = /a/ + '';"), text("/a/"));
    assert_eq!(value_of("const value = /(?<a>.)(?<a>.)/;"), None);
}

#[test]
fn numbers_follow_the_javascript_coercions() {
    assert_eq!(value_of("const value = '0x10' * 1;"), Some(Js::Num(16.0)));
    assert_eq!(value_of("const value = ' 12 ' - 2;"), Some(Js::Num(10.0)));
    assert_eq!(value_of("const value = +'1_0';").map(|found| matches!(found, Js::Num(number) if number.is_nan())), Some(true));
    assert_eq!(value_of("const value = '2' > '10';"), Some(Js::Bool(true)));
    assert_eq!(value_of("const value = 2 > '10';"), Some(Js::Bool(false)));
    assert_eq!(value_of("const value = null == undefined;"), Some(Js::Bool(true)));
    assert_eq!(value_of("const value = '1' == 1;"), Some(Js::Bool(true)));
    assert_eq!(value_of("const value = -1 >>> 28;"), Some(Js::Num(15.0)));
    assert_eq!(value_of("const value = typeof null;"), text("object"));
    assert_eq!(value_of("const value = 0 || '' || 'x';"), text("x"));
    assert_eq!(value_of("const value = null ?? 'y';"), text("y"));
}
