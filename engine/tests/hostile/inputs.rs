//! The hostile inputs, written for TypeScript and for Java. A scalable input takes a size: the nesting depth, the
//! number of pieces in a chain, of statements on one line or of functions.

#[derive(Clone, Copy, PartialEq)]
pub enum Language {
    TypeScript,
    Java,
}

pub const SCALABLE: &[&str] = &[
    "parentheses",
    "brackets",
    "braces",
    "plus chain",
    "number chain",
    "read and number chain",
    "boolean chain",
    "mixed chain",
    "nested plus",
    "long line",
    "methods",
    "big file",
];

pub const FIXED: &[&str] = &[
    "empty",
    "binary bytes",
    "invalid UTF-8",
    "byte order mark",
    "CRLF",
    "lone CR",
    "NUL characters",
    "unterminated string",
    "unterminated comment",
    "unterminated template",
    "cut-off escape",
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
        (Language::TypeScript, "number chain") => format!("export const x = {};\n", numbers(size, " + ")),
        (Language::TypeScript, "read and number chain") => {
            format!("const y = 1;\nexport const x = y + {};\n", numbers(size, " + "))
        }
        (Language::TypeScript, "boolean chain") => format!("export const x = {};\n", vec!["true"; size].join(" && ")),
        (Language::TypeScript, "mixed chain") => format!(
            "export const x = {};\n",
            vec!["\"<b>\" + v + \"</b>\""; size].join(" + ")
        ),
        (Language::TypeScript, "nested plus") => format!(
            "export const x = {}\"z\"{};\n",
            "\"a\" + (".repeat(size),
            ")".repeat(size)
        ),
        (Language::TypeScript, "long line") => format!("let a = 0; {}\n", "a += 1; ".repeat(size)),
        (Language::TypeScript, "methods") => format!(
            "export class A {{\n{}}}\n",
            (0..size)
                .map(|at| format!("  f{at}(a: number) {{ return a + {at}; }}\n"))
                .collect::<String>()
        ),
        (Language::TypeScript, "big file") => (0..size)
            .map(|at| format!("export function f{at}(a: number): number {{ return a * {at} + 1; }}\n"))
            .collect(),
        (Language::Java, "parentheses") => {
            format!("class A {{ Object x = {}1{}; }}\n", "(".repeat(size), ")".repeat(size))
        }
        (Language::Java, "brackets") => format!("class A {{ int[] x = {}{}; }}\n", "{".repeat(size), "}".repeat(size)),
        (Language::Java, "braces") => format!(
            "class A {{ void f() {{ {}{} }} }}\n",
            "{ ".repeat(size),
            "} ".repeat(size)
        ),
        (Language::Java, "plus chain") => format!("class A {{ String x = {}; }}\n", vec!["\"a\""; size].join(" + ")),
        (Language::Java, "number chain") => format!("class A {{ int x = {}; }}\n", numbers(size, " + ")),
        (Language::Java, "read and number chain") => {
            format!("class A {{ int y = 1; int x = y + {}; }}\n", numbers(size, " + "))
        }
        (Language::Java, "boolean chain") => {
            format!("class A {{ boolean x = {}; }}\n", vec!["true"; size].join(" && "))
        }
        (Language::Java, "mixed chain") => format!(
            "class A {{ Object v; String x = {}; }}\n",
            vec!["\"<b>\" + v + \"</b>\""; size].join(" + ")
        ),
        (Language::Java, "nested plus") => format!(
            "class A {{ String x = {}\"z\"{}; }}\n",
            "\"a\" + (".repeat(size),
            ")".repeat(size)
        ),
        (Language::Java, "long line") => {
            format!("class A {{ void f() {{ int a = 0; {}}} }}\n", "a += 1; ".repeat(size))
        }
        (Language::Java, "methods") => format!(
            "class A {{\n{}}}\n",
            (0..size)
                .map(|at| format!("  int f{at}(int a) {{ return a + {at}; }}\n"))
                .collect::<String>()
        ),
        (Language::Java, "big file") => {
            let classes: String = (0..size)
                .map(|at| format!("  static final class C{at} {{ int f(int a) {{ return a * {at} + 1; }} }}\n"))
                .collect();
            format!("class A {{\n{classes}}}\n")
        }
        _ => panic!("no scalable input {name}"),
    };
    text.into_bytes()
}

/// The numbers from 0 up to `size`, joined by `operator`.
fn numbers(size: usize, operator: &str) -> String {
    (0..size).map(|at| at.to_string()).collect::<Vec<_>>().join(operator)
}

/// About `megabytes` of ordinary code in one file.
pub fn big_file(language: Language, megabytes: usize) -> Vec<u8> {
    let line = if language == Language::Java { 80 } else { 70 };
    scalable(language, "big file", megabytes * 1_000_000 / line)
}

pub fn fixed(language: Language, name: &str) -> Vec<u8> {
    let ts = language == Language::TypeScript;
    let code = |body: &str| {
        if ts {
            body.to_string()
        } else {
            format!("class A {{ {body} }}")
        }
    };
    let declared = |value: &str| {
        code(&if ts {
            format!("const s = {value};\n")
        } else {
            format!("String s = {value};\n")
        })
    };
    match name {
        "empty" => Vec::new(),
        "binary bytes" => (0..=255u8).cycle().take(16_384).collect(),
        "invalid UTF-8" => [
            declared("\"a").into_bytes(),
            vec![0xff, 0xfe, 0xc3, 0x28],
            b"\";\n".to_vec(),
        ]
        .concat(),
        "byte order mark" => [vec![0xef, 0xbb, 0xbf], declared("\"a\"").into_bytes()].concat(),
        "CRLF" => code(&if ts {
            "const a = 1;\r\nconst b = `x\r\ny`;\r\n".to_string()
        } else {
            "int a = 1;\r\nString b = \"x\";\r\n".to_string()
        })
        .into_bytes(),
        "lone CR" => code(&if ts {
            "const a = 1;\rconst b = 2;\r".to_string()
        } else {
            "int a = 1;\rint b = 2;\r".to_string()
        })
        .into_bytes(),
        "NUL characters" => [declared("\"a").into_bytes(), vec![0], b"b\";\n".to_vec(), vec![0, 0]].concat(),
        "unterminated string" => declared("\"abc").trim_end_matches(['}', ' ', '\n']).as_bytes().to_vec(),
        "unterminated comment" => format!("{}/* never closed\n", code("")).into_bytes(),
        "unterminated template" => {
            if ts {
                b"const s = `abc ${1 + ".to_vec()
            } else {
                b"class A { String s = \"\"\"\n  never closed\n".to_vec()
            }
        }
        "cut-off escape" => format!("{}// \\u", code("")).into_bytes(),
        "over-deep parentheses" => scalable(language, "parentheses", OVER_DEEP),
        "over-deep brackets" => scalable(language, "brackets", OVER_DEEP),
        "over-deep braces" => scalable(language, "braces", OVER_DEEP),
        "over-deep conditionals" => chain(language, "x = ", "a ? b : ", "c"),
        "over-deep arrows" => chain(
            language,
            "f = ",
            if language == Language::TypeScript {
                "a => "
            } else {
                "a -> "
            },
            "1",
        ),
        "over-deep assignments" => chain(language, "x = ", "a = ", "1"),
        "over-deep else if" => chain(language, "if (a) {}", " else if (a) {}", ""),
        _ => panic!("no fixed input {name}"),
    }
}

/// One statement in a function: `start`, then `link` repeated `OVER_LONG` times, then `end`.
fn chain(language: Language, start: &str, link: &str, end: &str) -> Vec<u8> {
    let statement = format!(
        "{start}{}{end};",
        link.repeat(OVER_LONG[usize::from(language == Language::Java)])
    );
    let text = match language {
        Language::TypeScript => format!("let x, f;\nfunction g() {{ {statement} }}\n"),
        Language::Java => format!("class A {{ Object x, f; void g() {{ {statement} }} }}\n"),
    };
    text.into_bytes()
}
