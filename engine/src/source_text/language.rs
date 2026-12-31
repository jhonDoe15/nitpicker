#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Python,
    JavaScript,
    Java,
    Kotlin,
    Go,
}

#[derive(Clone, Copy)]
pub struct StringKind {
    pub close: &'static str,
    pub multiline: bool,
    pub escapes: bool,
    pub interpolation: Option<&'static str>,
    pub doubled_braces: bool,
    pub block: bool,
    pub template: bool,
}

pub const fn single(close: &'static str) -> StringKind {
    StringKind {
        close,
        multiline: false,
        escapes: true,
        interpolation: None,
        doubled_braces: false,
        block: false,
        template: false,
    }
}

const fn block(close: &'static str) -> StringKind {
    let mut kind = single(close);
    kind.multiline = true;
    kind.block = true;
    kind
}

const PYTHON_OPERATORS: &str = "**= //= >>= <<= ... -> := ** // == != <= >= << >> += -= *= /= %= &= |= ^= @=";
const JAVASCRIPT_OPERATORS: &str =
    ">>>= ... === !== **= <<= >>= >>> &&= ||= ??= => == != <= >= && || ?? ?. ++ -- += -= *= /= %= &= |= ^= ** << >>";
const JAVA_OPERATORS: &str = ">>>= <<= >>= >>> ... -> :: == != <= >= && || ++ -- += -= *= /= %= &= |= ^= << >>";
const KOTLIN_OPERATORS: &str = "!== === ..< ?. ?: !! :: .. -> == != <= >= && || ++ -- += -= *= /= %=";
const GO_OPERATORS: &str = "&^= <<= >>= ... &^ <- := == != <= >= && || ++ -- += -= *= /= %= &= |= ^= << >>";

impl Language {
    pub fn of(path: &str) -> Option<Language> {
        let (_, extension) = path.rsplit_once('.')?;
        match extension {
            "py" | "pyi" => Some(Language::Python),
            "js" | "jsx" | "ts" | "tsx" | "cjs" | "cjsx" | "cts" | "ctsx" | "mjs" | "mjsx" | "mts" | "mtsx" => {
                Some(Language::JavaScript)
            }
            "java" => Some(Language::Java),
            "kt" | "kts" => Some(Language::Kotlin),
            "go" => Some(Language::Go),
            _ => None,
        }
    }

    pub fn operator(self, rest: &str) -> &str {
        let list = match self {
            Language::Python => PYTHON_OPERATORS,
            Language::JavaScript => JAVASCRIPT_OPERATORS,
            Language::Java => JAVA_OPERATORS,
            Language::Kotlin => KOTLIN_OPERATORS,
            Language::Go => GO_OPERATORS,
        };
        let length = rest.chars().next().map_or(0, char::len_utf8);
        let found = list.split(' ').find(|operator| rest.starts_with(operator));
        &rest[..found.map_or(length, str::len)]
    }

    pub fn openers(self) -> &'static [&'static str] {
        match self {
            Language::Python => &["'''", "\"\"\"", "'", "\""],
            Language::JavaScript => &["'", "\"", "`"],
            Language::Java => &["\"\"\"", "\"", "'"],
            Language::Kotlin => &["\"\"\"", "\"", "'", "`"],
            Language::Go => &["\"", "'", "`"],
        }
    }

    pub fn string_kind(self, opener: &str) -> StringKind {
        match (self, opener) {
            (Language::Python, "'''") => block("'''"),
            (_, "\"\"\"") => {
                let mut kind = block("\"\"\"");
                if self == Language::Kotlin {
                    kind.escapes = false;
                    kind.interpolation = Some("${");
                }
                kind
            }
            (_, "'") => single("'"),
            (Language::Kotlin, "\"") => StringKind {
                interpolation: Some("${"),
                ..single("\"")
            },
            (_, "\"") => single("\""),
            (Language::JavaScript, _) => StringKind {
                interpolation: Some("${"),
                template: true,
                ..block("`")
            },
            (Language::Kotlin, _) => StringKind {
                escapes: false,
                ..single("`")
            },
            _ => StringKind {
                multiline: true,
                escapes: false,
                ..single("`")
            },
        }
    }

    pub fn line_comment(self) -> &'static str {
        match self {
            Language::Python => "#",
            _ => "//",
        }
    }

    pub fn has_block_comments(self) -> bool {
        self != Language::Python
    }

    pub fn quote_agnostic(self) -> bool {
        matches!(self, Language::Python | Language::JavaScript)
    }
}
