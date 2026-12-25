use super::{Case, Cases, case};

type Call = (Case, &'static str, &'static str, &'static str);

const PACKAGE: (&str, &str) = (
    "Cargo.toml",
    "[package]\nname = \"c\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
);
const BOTH: (&str, &str) = ("src/lib.rs", "pub mod a;\npub mod b;\n");
const H: &str = "pub fn h(a: i64) -> i64 { a * 7 + 2 }\n";
const G: &str = "pub fn g(a: i64) -> i64 { a * 7 + 2 }\n";

fn pair(name: &'static str, one: &str, other: &str, body: &str) -> Case {
    let written = |before: &str| format!("{before}pub fn f(a: i64, b: i64) -> i64 {{ {body} }}\n");
    case(
        name,
        &[
            PACKAGE,
            BOTH,
            ("src/a.rs", &written(one)),
            ("src/b.rs", &written(other)),
        ],
    )
}

fn alike(name: &'static str, one: &str, other: &str) -> Case {
    case(name, &[PACKAGE, BOTH, ("src/a.rs", one), ("src/b.rs", other)])
}

fn typed() -> Vec<Case> {
    let maker = |owner: &str| {
        format!("pub struct {owner}(i64); impl {owner} {{ pub fn make(a: i64) -> Self {{ Self(a * 7) }} }}\n")
    };
    let bounded = "pub trait V { fn v(&self) -> i64; }\npub fn f<T: V>(t: T) -> i64 { t.v() * 2 }\n";
    let owned = "pub struct N(pub i64);\npub fn f(n: &N) -> i64 { n.0 * 3 }\n";
    let given = "pub fn f(a: i64) -> i64 { a }\n";
    vec![
        alike("Self of another type", &maker("P"), &maker("Q")),
        alike("bound of another trait", bounded, bounded),
        alike("parameter of another type", owned, owned),
        alike("returns its parameter", given, given),
    ]
}

fn copies() -> Vec<Case> {
    let traited = |result: u8| {
        format!("trait G {{ fn go(self) -> i64; }} impl G for i64 {{ fn go(self) -> i64 {{ {result} }} }}\n")
    };
    vec![
        pair(
            "inline module",
            "mod helpers { pub fn go(a: i64) -> i64 { a } }\n",
            "mod helpers { pub fn go(a: i64) -> i64 { -a } }\n",
            "helpers::go(a) + b",
        ),
        pair(
            "self path",
            "const K: i64 = 1;\n",
            "const K: i64 = 2;\n",
            "self::K + a + b",
        ),
        pair("constant", "const K: i64 = 1;\n", "const K: i64 = 2;\n", "K + a + b"),
        pair("private trait", &traited(1), &traited(2), "a.go() + b"),
        pair(
            "associated constant",
            "struct W; impl W { const K: i64 = 1; }\n",
            "struct W; impl W { const K: i64 = 2; }\n",
            "W::K + a + b",
        ),
    ]
}

fn called(name: &'static str, library: &str, helper: &str, answer: &'static str) -> Call {
    let files = [PACKAGE, ("src/lib.rs", library), ("src/a.rs", helper), ("src/b.rs", G)];
    (case(name, &files), "src/b.rs", "src/a.rs#h", answer)
}

fn calls() -> Vec<Call> {
    let open = "pub mod a;\npub mod b;\n";
    let flagged = "#[cfg(feature = \"x\")]\npub mod a;\npub mod b;\n";
    let conditional = format!("#[cfg(unix)]\n{H}");
    let mut private = called(
        "private type",
        open,
        &format!("struct S;\nimpl S {{ {H} }}\n"),
        "unknown restricted-visibility",
    );
    private.2 = "src/a.rs#S::h";
    vec![
        called("public", open, H, "yes c::a::h"),
        called("conditional function", open, &conditional, "unknown conditional-build"),
        called("conditional module", flagged, H, "unknown module-chain-not-open"),
        private,
    ]
}

pub fn rust() -> Cases {
    let spelled = case(
        "plain",
        &[
            PACKAGE,
            BOTH,
            ("src/a.rs", "pub fn h(a: &str) -> usize { a.trim().len() * 31 }\n"),
            (
                "src/b.rs",
                "pub fn u(q: &str) -> usize { dbg!(q); q.trim().len() * 31 }\n",
            ),
        ],
    );
    let early = case(
        "early return",
        &[
            PACKAGE,
            BOTH,
            (
                "src/a.rs",
                "pub fn h(a: &mut Vec<i64>) { if a.len() > 1 { return; } a.push(1); }\n",
            ),
            (
                "src/b.rs",
                "pub fn u(q: &mut Vec<i64>) { if q.len() > 1 { return; } q.push(1); q.push(2); }\n",
            ),
        ],
    );
    Cases {
        copies: copies().into_iter().chain(typed()).collect(),
        expressions: vec![early],
        spelled: vec![spelled],
        calls: calls(),
    }
}
