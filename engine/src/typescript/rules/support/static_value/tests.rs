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
        let declarator = view
            .nodes()
            .filter(|node| {
                node.is("VariableDeclarator") && node.node("id").and_then(|id| id.name()).as_deref() == Some("value")
            })
            .last()
            .expect("value");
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
    assert_eq!(
        value_of("const value = `${[1, [2, null]]}|${{}}|${undefined}|${1e21}|${-0}`;"),
        text("1,2,|[object Object]|undefined|1e+21|0")
    );
    assert_eq!(value_of("const value = ('ab' as string)!.length;"), Some(Js::Num(2.0)));
    assert_eq!(value_of("const xs = ['a']; xs.push('b'); const value = xs[0];"), None);
    assert_eq!(value_of("const value = /a/ + '';"), text("/a/"));
    assert_eq!(value_of("const value = /(?<a>.)(?<a>.)/;"), None);
}

#[test]
fn numbers_follow_the_javascript_coercions() {
    assert_eq!(value_of("const value = '0x10' * 1;"), Some(Js::Num(16.0)));
    assert_eq!(value_of("const value = ' 12 ' - 2;"), Some(Js::Num(10.0)));
    assert_eq!(
        value_of("const value = +'1_0';").map(|found| matches!(found, Js::Num(number) if number.is_nan())),
        Some(true)
    );
    assert_eq!(value_of("const value = '2' > '10';"), Some(Js::Bool(true)));
    assert_eq!(value_of("const value = 2 > '10';"), Some(Js::Bool(false)));
    assert_eq!(value_of("const value = null == undefined;"), Some(Js::Bool(true)));
    assert_eq!(value_of("const value = '1' == 1;"), Some(Js::Bool(true)));
    assert_eq!(value_of("const value = -1 >>> 28;"), Some(Js::Num(15.0)));
    assert_eq!(value_of("const value = typeof null;"), text("object"));
    assert_eq!(value_of("const value = 0 || '' || 'x';"), text("x"));
    assert_eq!(value_of("const value = null ?? 'y';"), text("y"));
}

#[test]
fn allowed_calls_give_what_javascript_gives() {
    assert_eq!(
        value_of("const value = ['a', null, ['b', 1]].join('|');"),
        text("a||b,1")
    );
    assert_eq!(
        value_of("const value = String.fromCharCode(97, 65633) + String.fromCodePoint(128512);"),
        text("aa😀")
    );
    assert_eq!(value_of(r"const value = String.raw`\d+${1}\n`;"), text(r"\d+1\n"));
    assert_eq!(
        value_of("const value = '😀ab'.slice(-2) + 'abc'.substr(-2, 1) + 'abc'.substring(2, 0);"),
        text("abbab")
    );
    assert_eq!(
        value_of("const value = 'abca'.lastIndexOf('a', 2) + 'abc'.indexOf('') + '😀'.codePointAt(0);"),
        Some(Js::Num(128512.0))
    );
    assert_eq!(
        value_of("const value = ' \\u00a0x\\ufeff'.trim().padStart(3, 'yz').toUpperCase();"),
        text("YZX")
    );
    assert_eq!(
        value_of("const value = [1, 2].concat(3, [4]).slice(1).includes(4) && /a/gi.flags;"),
        text("gi")
    );
    assert_eq!(
        value_of("const value = 'x'.charCodeAt(5);").map(|found| matches!(found, Js::Num(number) if number.is_nan())),
        Some(true)
    );
    assert_eq!(
        value_of("const value = 'a'.at(-1) + 'ab'.endsWith('a', 1) + [NaN].includes(NaN) + [NaN].indexOf(NaN);"),
        text("atruetrue-1")
    );
}

#[test]
fn expressions_and_sets_are_built_as_javascript_builds_them() {
    assert_eq!(
        value_of("const value = `^${new RegExp('a/[/]', 'mg').source}$`;"),
        text(r"^a\/[/]$")
    );
    assert_eq!(
        value_of("const value = String(RegExp('a', 'yg')) + new RegExp('');"),
        text("/a/gy/(?:)/")
    );
    assert_eq!(
        value_of("const value = String(new RegExp(/a/g)) + new RegExp(/a/g, 'i');"),
        text("/a/g/a/i")
    );
    assert_eq!(value_of("const value = new RegExp('a', 'gg');"), None);
    assert_eq!(
        value_of("const A = /a/g; A.lastIndex = 1; const value = A.source;"),
        None
    );
    assert_eq!(
        value_of("const S = new Set(['b', 'a', 'b']); const value = [...S].join('|') + S.size;"),
        text("b|a2")
    );
    let map = "const M = new Map([['a', 1], ['b', 2], ['a', 3]]);";
    assert_eq!(
        value_of(&format!("{map} const value = [...M.keys()].join('|') + M.size;")),
        text("a|b2")
    );
    assert_eq!(
        value_of(&format!("{map} const value = [...M].join('|') + [...M.values()];")),
        text("a,3|b,23,2")
    );
    assert_eq!(value_of("const value = new Map(['a']);"), None);
}

#[test]
fn values_eslint_utils_finds_and_the_engine_does_not_are_marked() {
    let unsure = |text: &str| {
        super::calls::take_unsure();
        let found = value_of(text);
        (found, super::calls::take_unsure())
    };
    assert_eq!(unsure("const value = Math.max(1, 2);"), (None, true));
    assert_eq!(unsure("const value = Math.random();"), (None, false));
    assert_eq!(unsure("const value = 'a'.normalize();"), (None, true));
    assert_eq!(unsure("const value = new Date(0);"), (None, true));
    assert_eq!(unsure("const value = new Set([{}]);"), (None, true));
    assert_eq!(unsure("const value = new RegExp('(?i:a)');"), (None, true));
    assert_eq!(
        unsure("const p = f(); const value = new RegExp(p).source;"),
        (None, false)
    );
    assert_eq!(unsure("const value = 'ab'.repeat(2);"), (None, false));
}

/// A known upstream bug that is not copied: eslint-utils looks the names of an initializer up from the scope of the
/// use, so it gives 2 for the first text, where JavaScript gives 1.
#[test]
fn names_in_an_initializer_are_read_where_it_stands() {
    assert_eq!(
        value_of("const x = 1; const a = x; { const x = 2; const value = a; }"),
        Some(Js::Num(1.0))
    );
    assert_eq!(
        value_of("const x = 1; { const x = 2; const a = x; { const x = 3; const value = a + x; } }"),
        Some(Js::Num(5.0))
    );
}
