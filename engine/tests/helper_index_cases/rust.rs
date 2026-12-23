use super::{Case, Cases, case};

type Call = (Case, &'static str, &'static str, &'static str);

const PACKAGE: (&str, &str) = ("Cargo.toml", "[package]\nname = \"c\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const BOTH: (&str, &str) = ("src/lib.rs", "pub mod a;\npub mod b;\n");
const H: &str = "pub fn h(a: i64) -> i64 { a * 7 + 2 }\n";
const G: &str = "pub fn g(a: i64) -> i64 { a * 7 + 2 }\n";

fn pair(name: &'static str, one: &str, other: &str, body: &str) -> Case {
    let written = |before: &str| format!("{before}pub fn f(a: i64, b: i64) -> i64 {{ {body} }}\n");
    case(name, &[PACKAGE, BOTH, ("src/a.rs", &written(one)), ("src/b.rs", &written(other))])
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
        pair("self path", "const K: i64 = 1;\n", "const K: i64 = 2;\n", "self::K + a + b"),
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
    let mut private =
        called("private type", open, &format!("struct S;\nimpl S {{ {H} }}\n"), "unknown restricted-visibility");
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
            ("src/b.rs", "pub fn u(q: &str) -> usize { dbg!(q); q.trim().len() * 31 }\n"),
        ],
    );
    let early = case(
        "early return",
        &[
            PACKAGE,
            BOTH,
            ("src/a.rs", "pub fn h(a: &mut Vec<i64>) { if a.len() > 1 { return; } a.push(1); }\n"),
            ("src/b.rs", "pub fn u(q: &mut Vec<i64>) { if q.len() > 1 { return; } q.push(1); q.push(2); }\n"),
        ],
    );
    Cases { copies: copies(), expressions: vec![early], spelled: vec![spelled], calls: calls() }
}
