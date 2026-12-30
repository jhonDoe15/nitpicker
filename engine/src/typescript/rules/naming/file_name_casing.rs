//! `file-name-casing`: a file named in another casing than its folder's majority, or the project's casing when the
//! folder has no clear majority. The caller works out the casing and the generated paths and passes them in.
use super::project_parts;
use crate::typescript::rules::Context;
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "file-name-casing";
const PIN_EXAMPLE: &str = r#""conventions": { "typescript.fileNames": "camelCase" }"#;
/// In the order that a tie is looked at.
pub const CASINGS: [&str; 3] = ["kebab-case", "camelCase", "snake_case"];
const RESERVED_BASES: [&str; 5] = [
    "not-found",
    "global-error",
    "opengraph-image",
    "twitter-image",
    "apple-icon",
];

static GENERATED_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:graphql|gql)\.[^/]+$").expect("pattern"));
static FIXTURE_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|/)(?:fixtures|__fixtures__)/").expect("pattern"));
static PASCAL_CASE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][a-zA-Z0-9]*$").expect("pattern"));
static LOCALE_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?:[a-z]{2,3}[-_][A-Z]{2}|[a-z]{2}[-_][a-z]{2})$").expect("pattern"));
static KEBAB: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9]+(?:-[a-z0-9]+)*$").expect("pattern"));
static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9][a-zA-Z0-9]*$").expect("pattern"));
static SNAKE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9]+(?:_[a-z0-9]+)*$").expect("pattern"));
static COMMENTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?s:/\\*.*?\\*/)|//[^\n\r\u{2028}\u{2029}]*").expect("pattern"));

fn is_generated_segment(segment: &str) -> bool {
    segment.split(['-', '_']).any(|part| {
        part.len() >= 8
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            && part.bytes().any(|byte| byte.is_ascii_digit())
    })
}

fn exports_name(text: &str, name: &str) -> bool {
    let code = COMMENTS.replace_all(text, "");
    let name = regex::escape(name);
    let b = "(?-u:\\b)";
    let declaration = format!(
        r"{b}export{SPACE}+(?:default{SPACE}+)?(?:(?:async{SPACE}+)?function{SPACE}*\*?{SPACE}*|(?:const|let|var){SPACE}+){name}{b}"
    );
    let listed = format!(r"{b}export{SPACE}*\{{[^}}]*{b}{name}{b}[^}}]*\}}");
    let defaulted = format!(r"{b}export{SPACE}+default{SPACE}+{name}{b}");
    [declaration, listed, defaulted]
        .iter()
        .any(|pattern| Regex::new(pattern).is_ok_and(|pattern| pattern.is_match(&code)))
}

fn is_hook_file(base: &str, text: Option<&str>) -> bool {
    let mut characters = base.strip_prefix("use").unwrap_or("").chars();
    characters
        .next()
        .is_some_and(|character| character.is_ascii_uppercase())
        && base.starts_with("use")
        && text.is_none_or(|text| exports_name(text, base))
}

/// Without the file's text, a name like that of a hook is taken for one.
fn is_exempt(file: &str, text: Option<&str>) -> bool {
    if GENERATED_NAME.is_match(file) || FIXTURE_PATH.is_match(file) {
        return true;
    }
    let name = file.rsplit(['/', '\\']).next().unwrap_or("");
    let segments: Vec<&str> = name.split('.').collect();
    let base = segments[0];
    let stem = &segments[..segments.len() - 1];
    base.is_empty()
        || base.starts_with(['_', '+', '$', '@', '(', '#', '~'])
        || base.contains(['[', ']'])
        || base.ends_with('_')
        || RESERVED_BASES.contains(&base)
        || stem.iter().skip(1).any(|segment| *segment == "config")
        || PASCAL_CASE.is_match(base)
        || is_hook_file(base, text)
        || LOCALE_CODE.is_match(base)
        || stem.iter().any(|segment| is_generated_segment(segment))
}

fn fits(base: &str, casing: &str) -> bool {
    match casing {
        "kebab-case" => KEBAB.is_match(base),
        "camelCase" => CAMEL.is_match(base),
        "snake_case" => SNAKE.is_match(base),
        _ => false,
    }
}

/// The casing that the name of a file speaks for: the one it fits, when it fits no other.
pub fn vote(name: &str) -> Option<&'static str> {
    if is_exempt(name, None) {
        return None;
    }
    let base = name.split('.').next().unwrap_or("");
    let mut fitting = CASINGS.into_iter().filter(|casing| fits(base, casing));
    fitting.next().filter(|_| fitting.next().is_none())
}

pub fn check(context: &mut Context) {
    let setting = |key: &str| context.setting(&format!("{RULE}.{key}")).map(str::to_string);
    if setting("generated").as_deref() == Some("true") {
        return;
    }
    let casing = setting("casing").unwrap_or_else(|| "kebab-case".to_string());
    let folder = setting("folder").as_deref() == Some("true");
    let file = project_parts(context.display()).join("/").replace('\\', "/");
    let name = file.rsplit('/').next().unwrap_or("").to_string();
    let base = name.split('.').next().unwrap_or("");
    if is_exempt(&file, Some(context.file.text)) || fits(base, &casing) {
        return;
    }
    let message = if folder {
        format!(
            "File name \"{name}\" is not {casing}, which most other files in this folder use. Rename it. An exception fits only when the name is deliberate."
        )
    } else {
        format!(
            "File name \"{name}\" is not {casing}, which this project uses for file names. Rename it, pin a different casing with {PIN_EXAMPLE} in nitpicker.config.json. An exception fits only when the name is deliberate."
        )
    };
    context.report_at(RULE, 0, message);
}
