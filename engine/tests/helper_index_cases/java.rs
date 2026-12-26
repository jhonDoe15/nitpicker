use super::{Case, Cases};

type Call = (Case, &'static str, &'static str, &'static str);

fn class(package: &str, name: &str, imports: &str, extends: &str, body: &str) -> (String, String) {
    let path = format!("src/main/java/{package}/{name}.java");
    (
        path,
        format!("package {package};\n{imports}\npublic class {name} {extends} {{\n{body}\n}}\n"),
    )
}

fn classes(name: &'static str, found: Vec<(String, String)>) -> Case {
    Case { name, files: found }
}

fn pair(name: &'static str, imports: [&str; 2], extends: [&str; 2], body: &str) -> Case {
    let one = class("p", "A", imports[0], extends[0], body);
    classes(name, vec![one, class("p", "B", imports[1], extends[1], body)])
}

fn copies() -> Vec<Case> {
    let plain = ["", ""];
    let inherited = ["extends S", "extends T"];
    vec![
        pair(
            "inherited method",
            plain,
            inherited,
            "public static int f(int a) { return base(a) + 1; }",
        ),
        pair(
            "inherited field",
            plain,
            inherited,
            "public static int f(int a) { return a * K + 1; }",
        ),
        pair(
            "nested class",
            plain,
            plain,
            "public static Object f(int a) { return new Node(a); } static class Node { Node(int x) {} }",
        ),
        pair(
            "wildcards",
            ["import java.util.*;", "import java.sql.*;"],
            plain,
            "public static Object f(int a) { return new Date(a); }",
        ),
        pair(
            "nested constant",
            plain,
            plain,
            "public static int f(int a) { return Cfg.K + a; } static class Cfg { static final int K = 1; }",
        ),
        pair(
            "nested parameter type",
            plain,
            plain,
            "public static int f(Node n) { return n.v * 3; } static class Node { int v; }",
        ),
        pair(
            "bound of another type",
            plain,
            plain,
            "public static <T extends Node> int f(T n) { return n.v * 3; } static class Node { int v; }",
        ),
        pair(
            "returns its parameter",
            plain,
            plain,
            "public static int f(int a) { return a; }",
        ),
    ]
}

fn called(name: &'static str, helper: (&str, &str), caller: &str, answer: &'static str) -> Call {
    let files = vec![
        (format!("src/main/java/{}.java", helper.0), helper.1.to_string()),
        ("src/main/java/q/R.java".to_string(), caller.to_string()),
    ];
    (
        classes(name, files),
        "src/main/java/q/R.java",
        "src/main/java/p/H.java#H.h(int)",
        answer,
    )
}

fn calls() -> Vec<Call> {
    let plain = "package q;\npublic class R { public static int r(int q) { return q; } }\n";
    let body = "public static int h(int a) { return Math.abs(a) * 31; }";
    let public = format!("package p;\npublic class H {{ {body} }}\n");
    let hidden = format!("package p;\nclass H {{ {body} }}\n");
    let back = format!("package p;\nimport q.R;\npublic class H {{ {body} }}\n");
    let wild = "package q;\nimport p.*;\npublic class R { public static int r(int q) { return q; } }\n";
    let full = "package p;\npublic class H { public static int h(int a) { return Math.abs(a) * q.R.K; } }\n";
    let constant = "package q;\npublic class R { public static final int K = 1; }\n";
    vec![
        called("public", ("p/H", &public), plain, "yes static p.H.h"),
        called("hidden class", ("p/H", &hidden), plain, "no not-visible"),
        called("wildcard back edge", ("p/H", &back), wild, "no cycle"),
        called("qualified back edge", ("p/H", full), constant, "no cycle"),
    ]
}

pub fn java() -> Cases {
    let helper = class(
        "p",
        "H",
        "",
        "",
        "public static int h(String a) { return a.trim().length() * 31; }",
    );
    let user = class(
        "p",
        "U",
        "",
        "",
        "static int u(String q) { log(); return q.trim().length() * 31; }",
    );
    let spelled = classes("plain", vec![helper, user]);
    let early = vec![
        class(
            "p",
            "H",
            "",
            "",
            "public static void h(java.util.List<Integer> a) { if (a.size() > 0) return; a.add(1); }",
        ),
        class(
            "p",
            "U",
            "",
            "",
            "static void u(java.util.List<Integer> q) { if (q.size() > 0) return; q.add(1); q.add(2); }",
        ),
    ];
    Cases {
        copies: copies(),
        expressions: vec![classes("early return", early)],
        spelled: vec![spelled],
        calls: calls(),
    }
}
