//! Tests of the view.
use super::table::{decode_references, has_valid_escapes};
use super::*;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn finds_escapes_typescript_estree_calls_invalid() {
    assert!(has_valid_escapes(r"C:\dir \u{zz} \u0041 \x41 \n"));
    assert!(!has_valid_escapes(r"\u00"));
    assert!(!has_valid_escapes(r"\xZ"));
    assert!(!has_valid_escapes(r"\\x"));
    assert!(!has_valid_escapes(r"a\u"));
}

#[test]
fn children_follow_typescript_estree_key_order() {
    // Keys are written in oxc's order (block, handler, finalizer); typescript-estree sorts them.
    let json = r#"{"type":"Program","start":0,"end":9,"body":[{"type":"TryStatement","start":0,"end":9,"block":{"type":"BlockStatement","start":0,"end":1,"body":[]},"handler":{"type":"CatchClause","start":2,"end":3,"param":null,"body":{"type":"BlockStatement","start":2,"end":3,"body":[]}},"finalizer":{"type":"BlockStatement","start":4,"end":5,"body":[]}}]}"#;
    let view = View::of_json(json.to_string(), Halves::of("x"));
    let statement = view.program().nodes("body")[0];
    let kinds = |nodes: Vec<Node>| nodes.iter().map(|node| (node.kind().to_string(), node.start())).collect::<Vec<_>>();
    let expected = vec![("BlockStatement".to_string(), 0), ("BlockStatement".to_string(), 4), ("CatchClause".to_string(), 2)];
    assert_eq!(kinds(statement.children()), expected);
    let walked = kinds(statement.descendants());
    assert_eq!(walked[0], ("TryStatement".to_string(), 0));
    assert_eq!(walked[1..4], expected[..]);
}

#[test]
fn text_keeps_strings_with_a_lone_surrogate() {
    let json = r#"{"type":"Program","start":0,"end":9,"body":[{"type":"ExpressionStatement","start":0,"end":9,"expression":{"type":"Literal","start":0,"end":8,"value":"a\ud800b\ud83d\ude00\n","raw":"x"}}]}"#;
    let view = View::of_json(json.to_string(), Halves::of("x"));
    let literal = view.program().nodes("body")[0].node("expression").unwrap();
    assert_eq!(literal.text("value").as_deref(), Some("a\u{fffd}b\u{1f600}\n"));
}

#[test]
fn decodes_the_references_typescript_estree_knows() {
    let halves = Halves::of("x");
    assert_eq!(decode_references("&#x41;&#66;&quot;&nbsp;|", halves), "AB\"\u{a0}|");
    assert_eq!(decode_references("&nosuch; &#1114112; &amp &;", halves), "&nosuch; &#1114112; &amp &;");
}

/// Sources whose ESTree shape oxc's serializer decides in its own code: parentheses, the program span with leading
/// comments, literals of every kind, template parts, JSX text and attributes, TS-only nodes and fields.
const SHAPES: &[(&str, &str)] = &[
    ("a.ts", "// lead\n/** doc */\n'use strict';\nconst a = (1 + (2)) * ((b as any)!);\nlabel: for (;;) break label;\n"),
    ("b.ts", "let r = /a[b]\\d+/giu, n = 10n, f = 1.5e300, h = 0xff, s = 'q\\'\\u{1F600}\\ud800\\n', u = undefined, i = -Infinity;"),
    ("c.ts", "const t = tag`a\\x${1}\\u{41}${2}\\unicode`; const p = `plain ${`nested ${x}`}`;"),
    ("d.tsx", "const e = <A.B c=\"&amp;&#x41;&nosuch;\" {...d} e={<f />}>text &lt; {g}<>{/* c */}</></A.B>;"),
    ("e.ts", "export default abstract class C<T extends U = V> implements I { private readonly x?: T; declare y: number; #z = 1; static { } constructor(public q: string) { super(); } abstract m(): void; get g() { return this.#z; } @dec() n<K>(this: C<K>, ...rest: K[]): asserts rest is K[] {} }"),
    ("f.ts", "enum E { A = 1, B } namespace N.M { export type X = { [k: string]: number } | [a: string, b?: number, ...c: boolean[]]; } declare module 'm' { export = x; } import type { A as B } from 'a' with { type: 'json' }; export * as ns from 'b';"),
    ("g.ts", "type F = <T,>(a: T) => T extends infer U extends string ? keyof typeof a : never; let o: { new (): X; (a: 1): `x${string}` }; type M<T> = { readonly [K in keyof T]-?: T[K] }; function over(a: 1): void; function over(a: unknown) {} using res = open(); const sat = {} satisfies object; let v = <number>w;"),
    ("h.js", "async function* g() { for await (const [a, , ...b] of c) yield* d?.e?.[f]?.(g); } a ??= b ||= c &&= d; import('x'); function nt() { return new.target; } import.meta; x = { __proto__: 1, a, [b]: c, get d() {}, async *e() {} };"),
];

fn tables(name: &str, source: &str) -> (Table, Table) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::from_path(name).unwrap()).parse();
    assert!(parsed.diagnostics.is_empty(), "{name}: {:?}", parsed.diagnostics);
    (build::build(&parsed.program), json::read(parsed.program.to_estree_json(true, true)))
}

#[test]
fn the_built_view_is_the_view_read_from_json() {
    for (name, source) in SHAPES {
        let (built, read) = tables(name, source);
        assert_eq!(json::difference(&built, &read), None, "{name}");
        assert!(built.nodes.len() > 10, "{name}");
    }
}

#[test]
fn a_difference_names_the_node() {
    let (mut built, read) = tables("a.ts", "f(1);");
    let last = built.nodes.len() - 1;
    built.nodes[last].start += 1;
    assert!(json::difference(&built, &read).unwrap().starts_with(&format!("node {last} (Literal")));
}

#[test]
fn the_built_view_keeps_the_values_typescript_estree_computes() {
    let source = "const t = tag`\\unicode`, s = '\\ud800', e = <a b=\"&amp;&#x41;\" />;";
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let view = View::of(&parsed.program, Halves::of(source));
    let values: Vec<Node> = view.nodes().filter(|node| node.is("TemplateElement") || node.is("Literal") || node.is("JSXAttribute")).collect();
    let Value::Node(part) = values.iter().find(|node| node.is("TemplateElement")).unwrap().get("value") else { panic!("no value") };
    assert_eq!(view.at(part).get("cooked"), Value::Null);
    let lone = values.iter().find(|node| node.is("Literal") && node.text("raw").as_deref() == Some("'\\ud800'")).unwrap();
    assert_eq!(view.utf16(lone.get("value")), Some(vec![0xd800]));
    let attribute = values.iter().find(|node| node.is("JSXAttribute")).unwrap().node("value").unwrap();
    assert_eq!(attribute.text("value").as_deref(), Some("&A"));
}

#[test]
fn memo_makes_each_fact_once_per_view() {
    let json = r#"{"type":"Program","start":0,"end":0,"body":[]}"#;
    let view = View::of_json(json.to_string(), Halves::of(""));
    let made = std::cell::Cell::new(0);
    let count = |view: &View| view.memo(|_| {
        made.set(made.get() + 1);
        made.get()
    });
    assert_eq!((*count(&view), *count(&view)), (1, 1));
    assert_eq!(*view.memo(|_| "other"), "other");
    assert_eq!(made.get(), 1);
}
