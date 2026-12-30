use super::{Binding, Definition};
use crate::typescript::structure::reuse::{Form, definitions_of};
use crate::typescript::tree::Tree;
use crate::typescript::with_tokens;

fn definitions_in(file: &str, code: &str) -> Vec<Definition> {
    with_tokens(file, code, |file| {
        assert!(file.has_tree, "{code}");
        definitions_of(file, &Tree::of(file.program), Form::Compared)
    })
}

fn definitions(code: &str) -> Vec<Definition> {
    definitions_in("a.tsx", code)
}

fn first(code: &str) -> Definition {
    definitions(code).into_iter().next().expect("a definition")
}

fn text(code: &str) -> String {
    first(code).text
}

#[test]
fn layout_comments_quotes_and_export_do_not_change_the_text() {
    let plain = text("const LIMIT = ['a', 1];");
    assert_eq!(
        text("/** limit */\nexport const LIMIT = [\n  \"a\", // first\n  1,\n];"),
        plain
    );
    assert_ne!(text("const LIMIT = ['a', 2];"), plain);
    assert_eq!(
        text("const LIMIT = { a: 1, b: [1, 2,], };"),
        text("const LIMIT = { a: 1, b: [1, 2] }")
    );
}

#[test]
fn the_text_is_made_of_the_tokens_of_parameters_and_body() {
    let sum = first("/** sum */\nfunction sum(a: number,) {\n  return a + 1;\n}");
    assert_eq!(sum.tokens[..5], ["a", ":", "number", "{", "return"]);
    assert_eq!(sum.text, format!("function|{}", sum.tokens.join(" ")));
}

#[test]
fn a_function_is_the_same_as_a_declaration_and_as_an_expression() {
    let declared = text("function total(a: number) { return a + 1; }");
    assert_eq!(
        text("export const total = function (a: number) {\n  return a + 1;\n};"),
        declared
    );
    for other in [
        "function total(a: number) { return a + 2; }",
        "function total(a: string) { return a + 1; }",
        "async function total(a: number) { return a + 1; }",
        "const total = (a: number) => { return a + 1; };",
        "function total(a: string): string;\nfunction total(a: number) { return a + 1; }",
    ] {
        assert_ne!(text(other), declared, "{other}");
    }
}

#[test]
fn the_type_of_a_constant_function_counts() {
    let typed = first("const total: Calc = (a: number) => a + 1;");
    assert_eq!(typed.tokens[..3], ["Calc", "a", ":"]);
    assert_ne!(typed.text, text("const total = (a: number) => a + 1;"));
}

#[test]
fn an_alias_is_compared_by_its_type() {
    let id = text("export type Id = { value: string };");
    assert_eq!(text("type Id = {\n  value: string;\n}"), id);
    assert_ne!(text("type Id = { value: number };"), id);
}

#[test]
fn untyped_tokens_are_those_of_the_code_without_its_types() {
    let untyped = "class Store extends Base {
  items = new Map();
  constructor(seed) { super(); this.items = seed; }
  get(key, fallback) { return this.items.get(key) ?? fallback; }
}
function pick(store, key) {
  const found = store.get(key, []);
  return found.length > 0 ? found : undefined;
}";
    let typed = "export abstract class Store<T> extends Base<T> implements Shelf {
  private readonly items: Map<string, T> = new Map<string, T>();
  declare size: number;
  [key: string]: unknown;
  constructor(seed: Map<string, T>);
  public constructor(seed: Map<string, T>) { super(); this.items = seed; }
  override get<K extends string>(key: K, fallback?: T): T | undefined {
    return this.items.get(key) ?? fallback;
  }
}
function pick(store: Store<string[]>, key: string): string[] | undefined;
function pick<T>(store: Store<T[]>, key: string): T[] | undefined {
  type Found = T[];
  const found: Found = store.get<string>(key, [] as T[])! satisfies Found;
  return found.length > 0 ? <Found>found : undefined;
}";
    let (typed, untyped) = (definitions_in("a.ts", typed), definitions_in("a.js", untyped));
    let tokens = |found: &[Definition]| -> Vec<Vec<String>> { found.iter().map(|one| one.tokens.clone()).collect() };
    let without: Vec<Vec<String>> = typed.iter().map(|one| one.untyped_tokens.clone()).collect();
    assert_eq!(without, tokens(&untyped));
    assert_ne!(tokens(&typed), tokens(&untyped));
}

#[test]
fn parentheses_that_only_a_type_needs_go_with_it() {
    let pairs = [
        (
            "function f(this: Window, a: number[], b: boolean, c: number) {
  declare const hidden: number;
  return a.map((x: number): number => b ? (x as number) : (c satisfies number)).map((y) => y + 1);
}",
            "function f(a, b, c) { return a.map(x => b ? x : c).map((y) => y + 1); }",
        ),
        (
            "function f() { function g(this: Window) {} }",
            "function f() { function g() {} }",
        ),
        (
            "function f() { function g(this: Window, a) {} }",
            "function f() { function g(a) {} }",
        ),
    ];
    for (typed, plain) in pairs {
        let [typed_tokens, tokens] =
            [("a.ts", typed), ("a.js", plain)].map(|(file, code)| definitions_in(file, code).remove(0).untyped_tokens);
        assert_eq!(typed_tokens, tokens, "{typed}");
    }
}

#[test]
fn chains_conditionals_and_comparisons_are_no_types() {
    let at = "function at(list, index) { return list?.[index] ?? (index < 0 ? !list : list > 1); }";
    let at = definitions_in("a.js", at).remove(0);
    assert_eq!(at.untyped_tokens, at.tokens);
}

/// The names the last definition reads from outside, and what each one is.
fn free(code: &str) -> Vec<(String, String)> {
    let last = definitions(code).pop().expect("a definition");
    let binding = |binding| match binding {
        Binding::Import { specifier, imported } => format!("{specifier}#{imported}"),
        Binding::Local { .. } => "local".to_string(),
    };
    last.free
        .into_iter()
        .map(|free| (free.name, binding(free.binding)))
        .collect()
}

#[test]
fn a_free_name_is_an_import_or_a_declaration_of_the_file() {
    let owned = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, of)| (name.to_string(), of.to_string()))
            .collect()
    };
    let count = "import { db } from './db';\nconst limit = 3;\nfunction count() { return db.size + limit; }";
    assert_eq!(free(count), owned(&[("db", "./db#db"), ("limit", "local")]));
    let own = "import { item, size } from './db';
function count(item: number) { const total = item + Math.max(1, 2); return { size: total }.size; }";
    assert_eq!(free(own), []);
    let all = "import one, * as two from './a';\nimport { three as four } from './b';
export const f = () => [one, two, four];";
    let expected = [("four", "./b#three"), ("one", "./a#default"), ("two", "./a#*")];
    assert_eq!(free(all), owned(&expected));
}

#[test]
fn a_default_export_is_marked_and_measured() {
    let page = first("export default function Page() {\n  return 1;\n}\n");
    assert_eq!(
        (&*page.name, page.exported, page.is_default, page.lines, page.size),
        ("Page", true, true, 3, 5)
    );
    assert!(!first("export function Page() {}").is_default);
}

#[test]
fn every_named_statement_that_can_be_compared_is_a_definition() {
    let code = "export function a() {}
const b = () => 1;
export const c = 1;
type D = string;
export class E {}
interface F {}
enum G {}
let h = 1;
function overload(): void;
export default function () {}";
    let found = definitions(code);
    let found: Vec<_> = found
        .iter()
        .map(|one| (&*one.name, one.kind, one.exported, one.line))
        .collect();
    let expected = [
        ("a", "function", true, 1),
        ("b", "function", false, 2),
        ("c", "const", true, 3),
        ("D", "type", false, 4),
        ("E", "class", true, 5),
        ("F", "interface", false, 6),
        ("G", "enum", false, 7),
    ];
    assert_eq!(found, expected);
    let nothing = definitions_in("a.d.ts", "export as namespace Foo;\nnamespace N {}\n");
    assert_eq!(nothing.len(), 0);
}

#[test]
fn a_literal_is_made_of_plain_values_only() {
    let is_literal = |value: &str| first(&format!("const X = {value};")).literal;
    for value in [
        "1",
        "'text'",
        "10n",
        "true",
        "/ab+/u",
        "`plain`",
        "-1",
        "[1, 'a', [true]]",
        "{ a: 1, 'b-c': 'x', 2: [3] }",
        "{ a: 1 } as const",
        "[1, 2] satisfies number[]",
    ] {
        assert!(is_literal(value), "{value}");
    }
    for value in [
        "compute()",
        "`a${b}`",
        "other",
        "[...items]",
        "{ a }",
        "{ [key]: 1 }",
        "{ method() {} }",
        "new Date()",
        "null",
    ] {
        assert!(!is_literal(value), "{value}");
    }
}

#[test]
fn a_function_in_memo_or_forward_ref_may_be_a_component() {
    let code = "const A = memo(function () { return null; });
const B = React.forwardRef((props, ref) => null);
const C = memo(forwardRef(() => null));
const D = other(() => null);
const E = 5;";
    let found: Vec<bool> = definitions(code).iter().map(|one| one.component).collect();
    assert_eq!(found, [true, true, true, false, false]);
}

#[test]
fn markup_text_is_trimmed_and_a_generator_is_marked() {
    let found = definitions("function View() {\n  return <p>  one\n   two </p>;\n}\nfunction* steps() {}\n");
    assert!(found[0].tokens.iter().any(|token| token == "one two"));
    assert_eq!(found[1].text, "function:gen|{ }");
}
