//! What the application as a whole says about validation, read from the text of every file without its comments.
use crate::typescript::resolve::Modules;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

macro_rules! patterns {
    ($($(#[$note:meta])* $name:ident = $pattern:expr;)*) => {
        $($(#[$note])* static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).expect("pattern"));)*
    };
}

patterns! {
    /// A text, which is kept, or a comment.
    COMMENT = r#""(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`|(//[^\n]*|/\*[\s\S]*?\*/)"#;
    /// Something other than NestJS's own pipe that may check what a handler takes.
    OTHER_CHECK = r"\b(?:PipeTransform|useGlobalPipes|UsePipes|APP_PIPE|\w+ValidationPipe|createParamDecorator)\b";
    BY_HAND = r#"import\s*\{[^}]*\b(?:validate\w*|Validator)\b[^}]*\}\s*from\s*['"]class-validator['"]"#;
    WHOLE_PACKAGE = r#"import\s*\*\s*as\s+(\w+)\s+from\s*['"]class-validator['"]"#;
    NEST_PIPE = r"\bValidationPipe\b";
    FOR_ALL = r"\b(?:useGlobalPipes|APP_PIPE)\b";
    OPTIONS = r"\bValidationPipe\s*\(\s*(?:\{[^}]*\.\.\.\s*)?([A-Za-z_$][\w$]*)";
    IMPLICIT = r"\benableImplicitConversion\b(?:\s*:\s*(true|false)\b)?";
    STRICT = r"\bforbidUnknownValues\b(?:\s*:\s*(true|false)\b)?";
    STRIPS = r"\bwhitelist\b(?:\s*:\s*(true|false)\b)?";
    REFUSES = r"\bforbidNonWhitelisted\b(?:\s*:\s*(true|false)\b)?";
    KEEPS_NAMED = r"\btransformOptions\b[^;]{0,400}?\bexcludeExtraneousValues\b(?:\s*:\s*(true|false)\b)?";
    WORD = r"\b[A-Z]\w*";
    CREATED = r"\bNestFactory\s*\.\s*create\s*[(<]";
    LISTENS = r"\.\s*listen\s*\(";
    IMPORT = r#"\bimport\s+([^;'"]*?)\s*from\s*['"]([^'"]+)['"]"#;
    BARE_IMPORT = r#"\b(?:import|require)\s*\(?\s*['"]([^'"]+)['"]"#;
    MODULE_NAME = r"\b\w*Module\b";
    /// A class that is handed to a function, or to a pipe as what its items are. What a pipe on a parameter reads says
    /// nothing about the class in other places.
    HANDED = r"@\w+\(\s*new\s+ParseArrayPipe\s*\(\s*\{\s*items\s*:\s*\w+|(@?)\b([\w.]+)\s*\(\s*([A-Z]\w*)\s*[,)]|\b(?:items|metatype|expectedType)\s*:\s*([A-Z]\w*)";
}
/// Calls that take a class without checking anything against it.
const PLAIN_CALLS: [&str; 7] =
    ["PartialType", "PickType", "OmitType", "IntersectionType", "getSchemaPath", "forwardRef", "getRepositoryToken"];
const HARMLESS_SCOPES: [&str; 9] = [
    "@nestjs/",
    "@nestjs-modules/",
    "@golevelup/",
    "@sentry/",
    "@willsoto/",
    "@nestjsx/",
    "@fastify/",
    "@opentelemetry/",
    "@prisma/",
];
/// Packages that a file which starts an application often imports, none of which sets up validation.
const HARMLESS: [&str; 41] = [
    "body-parser",
    "class-transformer",
    "class-validator",
    "cluster",
    "compression",
    "config",
    "connect-redis",
    "cookie-parser",
    "cookie-session",
    "cors",
    "crypto",
    "csurf",
    "dotenv",
    "dotenv-expand",
    "events",
    "express",
    "express-basic-auth",
    "express-rate-limit",
    "express-session",
    "fastify",
    "fs",
    "helmet",
    "http",
    "https",
    "ioredis",
    "lodash",
    "module-alias",
    "moment",
    "morgan",
    "os",
    "passport",
    "path",
    "pino",
    "process",
    "redis",
    "reflect-metadata",
    "rxjs",
    "source-map-support",
    "typeorm",
    "url",
    "winston",
];

/// The package is NestJS's own, one of its public companions, or a common one that has nothing to do with validation.
pub fn is_harmless(package: &str) -> bool {
    let name = package.split('/').next().unwrap_or(package);
    package.starts_with("node:")
        || HARMLESS_SCOPES.iter().any(|scope| package.starts_with(scope))
        || name.starts_with("nestjs-")
        || name.starts_with("nest-")
        || HARMLESS.contains(&name)
}

#[derive(Default)]
pub struct Signs {
    /// NestJS's own pipe is named.
    pub has_nest_pipe: bool,
    /// NestJS's own pipe is named outside controllers, and some pipe is registered for every handler.
    names_pipe_apart: bool,
    registers_for_all: bool,
    /// Something else may check what a handler takes.
    pub has_other_check: bool,
    pub implicit_conversion: bool,
    /// A pipe refuses objects of no known class: the project's own pipe that calls class-validator, or a setting.
    pub is_strict: bool,
    /// A pipe drops the fields that carry no rule.
    pub strips_unruled: bool,
    /// A pipe refuses requests with fields that carry no rule.
    pub refuses_unruled: bool,
    /// Only fields with `@Expose` get to the handler.
    pub keeps_exposed: bool,
    /// The settings of a pipe come from a package.
    pub has_unknown_options: bool,
    /// The names of classes that are, or may be, checked by a call.
    pub by_hand: HashSet<String>,
    /// Where the application starts, with how likely another place is the real one.
    start: Option<(usize, PathBuf, (usize, usize))>,
    /// What the files that put the application together import, which may set up validation.
    setups: Vec<(PathBuf, String)>,
}

fn set(pattern: &Regex, text: &str) -> bool {
    pattern.captures_iter(text).any(|found| found.get(1).is_none_or(|value| value.as_str() == "true"))
}

/// The text with a space for each byte of a comment, so that places stay the same.
fn without_comments(text: &str) -> String {
    let blank = |comment: &str| comment.bytes().map(|byte| if byte == b'\n' { '\n' } else { ' ' }).collect::<String>();
    COMMENT
        .replace_all(text, |found: &regex::Captures| match found.get(1) {
            Some(comment) => blank(comment.as_str()),
            None => found[0].to_string(),
        })
        .into_owned()
}

fn place(text: &str, at: usize) -> (usize, usize) {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    (text[..at].matches('\n').count() + 1, text[start..at].encode_utf16().count() + 1)
}

/// The sources of the imports that may bring a pipe: all of them where the application is created, and modules.
fn setups(text: &str) -> Vec<String> {
    let creates = CREATED.is_match(text);
    if !creates && !text.contains("@Module(") {
        return Vec::new();
    }
    let imports = IMPORT.captures_iter(text).filter(|found| creates || MODULE_NAME.is_match(&found[1]));
    let mut sources: Vec<String> = imports.map(|found| found[2].to_string()).collect();
    if creates {
        sources.extend(BARE_IMPORT.captures_iter(text).map(|found| found[1].to_string()));
    }
    sources
}

/// The file asks class-validator itself to check something.
fn calls_package(text: &str) -> bool {
    let whole = WHOLE_PACKAGE.captures(text).is_some_and(|found| {
        [".validate", ".Validator"].iter().any(|call| text.contains(&format!("{}{call}", &found[1])))
    });
    whole || BY_HAND.is_match(text)
}

fn checked_names(text: &str) -> HashSet<String> {
    if calls_package(text) {
        return WORD.find_iter(text).map(|word| word.as_str().to_string()).collect();
    }
    HANDED
        .captures_iter(text)
        .filter_map(|found| match (found.get(3), found.get(4)) {
            (Some(class), _)
                if found.get(1).is_some_and(|sign| sign.is_empty()) && !PLAIN_CALLS.contains(&&found[2]) =>
            {
                Some(class)
            }
            (_, given) => given,
        })
        .map(|class| class.as_str().to_string())
        .collect()
}

fn has_unknown_options(text: &str) -> bool {
    OPTIONS.captures_iter(text).any(|found| {
        let name = Regex::new(&format!(r"\b{}\b", regex::escape(&found[1]))).expect("name");
        IMPORT.captures_iter(text).any(|import| name.is_match(&import[1]) && !import[2].starts_with('.'))
    })
}

impl Signs {
    pub fn of(text: &str, file: &Path) -> Signs {
        let text = &without_comments(text);
        let calls = calls_package(text);
        let has_nest_pipe = NEST_PIPE.is_match(text);
        let start = CREATED.find(text).map(|found| {
            let rank = match file.file_stem().and_then(|stem| stem.to_str()) {
                _ if LISTENS.is_match(text) => 0,
                Some("main") => 1,
                _ => 2,
            };
            (rank, file.to_path_buf(), place(text, found.start()))
        });
        Signs {
            has_nest_pipe,
            names_pipe_apart: has_nest_pipe && !super::facts::may_bind(text),
            registers_for_all: FOR_ALL.is_match(text),
            has_other_check: calls || OTHER_CHECK.is_match(text),
            implicit_conversion: set(&IMPLICIT, text),
            is_strict: (calls && text.contains("PipeTransform")) || set(&STRICT, text),
            strips_unruled: set(&STRIPS, text),
            refuses_unruled: set(&REFUSES, text),
            keeps_exposed: set(&KEEPS_NAMED, text),
            has_unknown_options: has_nest_pipe && has_unknown_options(text),
            by_hand: checked_names(text),
            start,
            setups: setups(text).into_iter().map(|source| (file.to_path_buf(), source)).collect(),
        }
    }

    pub fn add(&mut self, other: Signs) {
        self.has_nest_pipe |= other.has_nest_pipe;
        self.names_pipe_apart |= other.names_pipe_apart;
        self.registers_for_all |= other.registers_for_all;
        self.has_other_check |= other.has_other_check;
        self.implicit_conversion |= other.implicit_conversion;
        self.is_strict |= other.is_strict;
        self.strips_unruled |= other.strips_unruled;
        self.refuses_unruled |= other.refuses_unruled;
        self.keeps_exposed |= other.keeps_exposed;
        self.has_unknown_options |= other.has_unknown_options;
        self.by_hand.extend(other.by_hand);
        self.setups.extend(other.setups);
        self.start = [self.start.take(), other.start].into_iter().flatten().min();
    }

    /// NestJS's own pipe runs before every handler.
    pub fn pipes_all(&self) -> bool {
        self.names_pipe_apart && self.registers_for_all
    }

    /// Where the application starts, when no pipe is registered: neither in a file that was read nor, as far as the
    /// imports tell, in a package or a file that was not.
    pub fn unpiped_start(&self, listed: &HashSet<PathBuf>) -> Option<(PathBuf, (usize, usize))> {
        let may_pipe = |(file, source): &(PathBuf, String)| match Modules::shared().followed(source, file) {
            Some(target) => !listed.contains(&target),
            None => !source.ends_with(".json") && !is_harmless(source),
        };
        if self.has_nest_pipe || self.has_other_check || self.setups.iter().any(may_pipe) {
            return None;
        }
        self.start.clone().map(|(_, file, place)| (file, place))
    }
}
