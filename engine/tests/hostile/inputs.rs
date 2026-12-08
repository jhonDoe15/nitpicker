//! The hostile inputs, written for TypeScript and for Java. A scalable input takes a size: the nesting depth, the
//! number of pieces in a chain, of statements on one line or of functions.

#[derive(Clone, Copy, PartialEq)]
pub enum Language {
    TypeScript,
    Java,
}

pub const FIXED: &[&str] = &[
    "over-deep parentheses",
    "over-deep brackets",
    "over-deep braces",
    "over-deep conditionals",
    "over-deep arrows",
    "over-deep assignments",
    "over-deep else if",
];

/// Ordinary code whose brackets do not balance in the text, because of what a regular expression holds. Repeated
/// past the nesting limit, it must still be read.
pub const UNBALANCED: &[&str] = &["export const r = /\\(/;\n", "f(/a\\/\\//);\n", "f({ a: /'/ });\n"];

/// The depth of the over-deep inputs: five times the engine's nesting limit.
const OVER_DEEP: usize = 100_000;

/// The length of the over-deep chains. The TypeScript parser recurses once per link, so its chains go past what
/// a worker's stack fits; tree-sitter parses Java without recursion, so Java's go just past the nesting limit.
const OVER_LONG: [usize; 2] = [2_000_000, 25_000];

pub fn scalable(language: Language, name: &str, size: usize) -> Vec<u8> {
    let text = match (language, name) {
        (Language::TypeScript, "parentheses") => format!("const x = {}1{};\n", "(".repeat(size), ")".repeat(size)),
        (Language::TypeScript, "brackets") => format!("const x = {}{};\n", "[".repeat(size), "]".repeat(size)),
        (Language::TypeScript, "braces") => format!("const x = {}1{};\n", "{a: ".repeat(size), "}".repeat(size)),
        (Language::TypeScript, "plus chain") => format!("export const x = {};\n", vec!["\"a\""; size].join(" + ")),
        (Language::TypeScript, "long line") => format!("let a = 0; {}\n", "a += 1; ".repeat(size)),
        (Language::TypeScript, "methods") => format!("export class A {{\n{}}}\n", (0..size).map(|at| format!("  f{at}(a: number) {{ return a + {at}; }}\n")).collect::<String>()),
        (Language::TypeScript, "big file") => (0..size).map(|at| format!("export function f{at}(a: number): number {{ return a * {at} + 1; }}\n")).collect(),
        (Language::Java, "parentheses") => format!("class A {{ Object x = {}1{}; }}\n", "(".repeat(size), ")".repeat(size)),
        (Language::Java, "brackets") => format!("class A {{ int[] x = {}{}; }}\n", "{".repeat(size), "}".repeat(size)),
        (Language::Java, "braces") => format!("class A {{ void f() {{ {}{} }} }}\n", "{ ".repeat(size), "} ".repeat(size)),
        (Language::Java, "plus chain") => format!("class A {{ String x = {}; }}\n", vec!["\"a\""; size].join(" + ")),
        (Language::Java, "long line") => format!("class A {{ void f() {{ int a = 0; {}}} }}\n", "a += 1; ".repeat(size)),
        (Language::Java, "methods") => format!("class A {{\n{}}}\n", (0..size).map(|at| format!("  int f{at}(int a) {{ return a + {at}; }}\n")).collect::<String>()),
        (Language::Java, "big file") => {
            let classes: String = (0..size).map(|at| format!("  static final class C{at} {{ int f(int a) {{ return a * {at} + 1; }} }}\n")).collect();
            format!("class A {{\n{classes}}}\n")
        }
        _ => panic!("no scalable input {name}"),
    };
    text.into_bytes()
}

pub fn fixed(language: Language, name: &str) -> Vec<u8> {
    match name {
        "over-deep parentheses" => scalable(language, "parentheses", OVER_DEEP),
        "over-deep brackets" => scalable(language, "brackets", OVER_DEEP),
        "over-deep braces" => scalable(language, "braces", OVER_DEEP),
        "over-deep conditionals" => chain(language, "x = ", "a ? b : ", "c"),
        "over-deep arrows" => chain(language, "f = ", if language == Language::TypeScript { "a => " } else { "a -> " }, "1"),
        "over-deep assignments" => chain(language, "x = ", "a = ", "1"),
        "over-deep else if" => chain(language, "if (a) {}", " else if (a) {}", ""),
        _ => panic!("no fixed input {name}"),
    }
}

/// One statement in a function: `start`, then `link` repeated `OVER_LONG` times, then `end`.
fn chain(language: Language, start: &str, link: &str, end: &str) -> Vec<u8> {
    let statement = format!("{start}{}{end};", link.repeat(OVER_LONG[usize::from(language == Language::Java)]));
    let text = match language {
        Language::TypeScript => format!("let x, f;\nfunction g() {{ {statement} }}\n"),
        Language::Java => format!("class A {{ Object x, f; void g() {{ {statement} }} }}\n"),
    };
    text.into_bytes()
}
