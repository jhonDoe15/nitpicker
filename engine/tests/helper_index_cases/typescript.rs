use super::{Case, Cases, case};

const PACKAGE: (&str, &str) = ("package.json", r#"{"name":"a"}"#);
const F: &str = "export function f(a: number) { return a * 7 + 2; }\n";
const G: &str = "export function g(a: number) { return a * 7 + 2; }\n";

fn bound(name: &'static str, one: &str, other: &str) -> Case {
    let body = |function: &str| format!("export function {function}(a: number) {{ return a * K + 2; }}\n");
    case(
        name,
        &[
            PACKAGE,
            ("src/a.ts", &(one.to_string() + &body("f"))),
            ("src/b.ts", &(other.to_string() + &body("g"))),
        ],
    )
}

fn alike(name: &'static str, text: &str) -> Case {
    apart(name, text, text)
}

fn apart(name: &'static str, one: &str, other: &str) -> Case {
    case(
        name,
        &[
            ("package.json", "{\"name\":\"p\"}"),
            ("src/a.ts", one),
            ("src/b.ts", other),
        ],
    )
}

fn copies() -> Vec<Case> {
    vec![
        bound("let", "let K = 1;\n", "let K = 2;\n"),
        bound("enum", "enum K { A = 1 }\n", "enum K { A = 2 }\n"),
        bound("class", "class K {}\n", "class K {}\n"),
        bound("array pattern", "const [K] = [1];\n", "const [K] = [2];\n"),
        bound(
            "object pattern",
            "const { K } = { K: 1 };\n",
            "const { K } = { K: 2 };\n",
        ),
        bound("block var", "{ var K = 1; }\n", "{ var K = 2; }\n"),
        bound("namespace", "namespace K {}\n", "namespace K {}\n"),
        alike(
            "parameter of another type",
            "type N = { v: number };\nexport const f = (n: N) => n.v * 3;\n",
        ),
        alike(
            "constraint of another type",
            "type N = { v: number };\nexport function f<T extends N>(n: T) { return n.v * 3; }\n",
        ),
        apart(
            "optional parameter",
            "export const f = (a: string) => a.trim().length;\n",
            "export const g = (a?: string) => a.trim().length;\n",
        ),
        alike("returns its parameter", "export const f = (a: number) => a;\n"),
        bound(
            "import equals",
            "import K = require('./k1');\n",
            "import K = require('./k2');\n",
        ),
    ]
}

fn inline(name: &'static str, helper: &str, user: &str) -> Case {
    case(name, &[PACKAGE, ("src/h.ts", helper), ("src/u.ts", user)])
}

fn expressions() -> Vec<Case> {
    let user = "export function u(q: any, r: any) { log(); return q.x ? r.deep.y : 0; }\n";
    vec![
        inline(
            "async",
            "export async function h(a: any) { return a.x.y + 1; }\n",
            "export function u(q: any) { log(); return q.x.y + 1; }\n",
        ),
        inline(
            "conditional argument",
            "export function h(a: any, b: any) { return a.x ? b.y : 0; }\n",
            user,
        ),
        inline(
            "effects twice",
            "export function h(a: any) { return a.x + a.y; }\n",
            "export function u() { log(); return next().x + next().y; }\n",
        ),
        inline(
            "assignment",
            "export function h(a: any) { a.x.count += 1; }\n",
            "export function u(q: any) { log(); q.x.count += 1; }\n",
        ),
        inline(
            "early return",
            "export function h(a: any) { if (a.x.y) return 1; use(a); }\n",
            "export function u(q: any) { log(); if (q.x.y) return 1; use(q); more(); }\n",
        ),
        inline(
            "lambda",
            "export function h(a: any) { return a.filter((x: any) => x > 0).length; }\n",
            "export function u(q: any, x: number) { log(); return q.filter((y: any) => x > 0).length; }\n",
        ),
        inline(
            "shadowed global",
            "export function h(a: any) { return JSON.stringify(a.x); }\n",
            "export function u(q: any, JSON: any) { log(); return JSON.stringify(q.x); }\n",
        ),
    ]
}

fn called(
    name: &'static str,
    extra: &[(&str, &str)],
    answer: &'static str,
) -> (Case, &'static str, &'static str, &'static str) {
    let mut files = vec![PACKAGE, ("src/a.ts", F)];
    files.extend_from_slice(extra);
    (case(name, &files), "src/a.ts", "src/b.ts#g", answer)
}

fn cycles() -> Vec<(Case, &'static str, &'static str, &'static str)> {
    let back = |line: &str| format!("{line}\n{G}");
    let (side, require) = (back("import './a';"), back("const x = require('./a');"));
    let (dynamic, bare) = (
        back("export const x = () => import('./a');"),
        back("import { f } from 'src/a';"),
    );
    let (hash, own) = (back("import { f } from '#a';"), back("import { f } from 'a';"));
    let default = "export default function g(a: number) { return a * 7 + 2; }\n";
    let hidden = "export class K { private static g(a: number) { return a * 7 + 2; } }\n";
    let erased = "function g(a: number) { return a * 7 + 2; }\nexport type { g };\n".to_string();
    let mut private = called("private static", &[("src/b.ts", hidden)], "no not-exported");
    private.2 = "src/b.ts#K.g";
    vec![
        called("side effect import", &[("src/b.ts", &side)], "no cycle"),
        called("require", &[("src/b.ts", &require)], "no cycle"),
        called("dynamic import", &[("src/b.ts", &dynamic)], "no cycle"),
        called("base url", &[("src/b.ts", &bare)], "unknown unresolved-import"),
        called("hash alias", &[("src/b.ts", &hash)], "unknown unresolved-import"),
        called("own package", &[("src/b.ts", &own)], "unknown unresolved-import"),
        called(
            "default export",
            &[("src/b.ts", default)],
            "yes default as g from './b'",
        ),
        called("type only export", &[("src/b.ts", &erased)], "no not-exported"),
        private,
    ]
}

fn across(
    name: &'static str,
    other: &str,
    index: &str,
    extra: &[(&str, &str)],
    answer: &'static str,
) -> (Case, &'static str, &'static str, &'static str) {
    let mut files = vec![
        ("a/package.json", r#"{"name":"a","dependencies":{"b":"*"}}"#),
        ("b/package.json", other),
        ("a/src/a.ts", F),
        ("b/src/index.ts", index),
        ("b/src/g.ts", G),
    ];
    files.extend_from_slice(extra);
    (case(name, &files), "a/src/a.ts", "b/src/g.ts#g", answer)
}

fn packages() -> Vec<(Case, &'static str, &'static str, &'static str)> {
    let plain = r#"{"name":"b","main":"src/index.ts"}"#;
    let developing = r#"{"name":"b","main":"src/index.ts","devDependencies":{"a":"*"}}"#;
    let conditional = r#"{"name":"b","exports":{".":{"import":"./dist/index.js"}},"main":"src/index.ts"}"#;
    let (star, refused) = ("export * from './g';\n", "no not-exported-by-package");
    let clash = "export * from './g';\nexport * from './other';\n";
    let other = [("b/src/other.ts", "export function g() { return 1; }\n")];
    let relative = [(
        "b/src/back.ts",
        "import { f } from '../../a/src/a';\nexport const q = f;\n",
    )];
    vec![
        across(
            "imported then exported",
            plain,
            "import { g } from './g';\nexport { g };\n",
            &[],
            "yes g from 'b'",
        ),
        across(
            "conditional exports",
            conditional,
            star,
            &[],
            "unknown package-entry-not-read",
        ),
        across("type export", plain, "export type { g } from './g';\n", &[], refused),
        across("clashing stars", plain, clash, &other, refused),
        across(
            "shadowing local",
            plain,
            "export * from './g';\nexport function g() { return 1; }\n",
            &[],
            refused,
        ),
        across("development cycle", developing, star, &[], "no cycle"),
        across("relative cycle", plain, star, &relative, "no cycle"),
    ]
}

pub fn typescript() -> Cases {
    let spelled = inline(
        "plain",
        "export function h(a: any) { return a.x.y + 1; }\n",
        "export function u(q: any) { log(); return q.x.y + 1; }\n",
    );
    let mut calls = cycles();
    calls.extend(packages());
    Cases {
        copies: copies(),
        expressions: expressions(),
        spelled: vec![spelled],
        calls,
    }
}
