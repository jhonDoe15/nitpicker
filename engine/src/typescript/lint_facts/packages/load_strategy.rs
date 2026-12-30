//! `no-multiple-collection-joins`: how MikroORM loads relations where the file is, from its driver and configuration.
use super::dependencies::{Listed, nearest};
use crate::typescript::lint_facts::project::Project;
use crate::typescript::lint_facts::{Asked, Fact};
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

const MONGO: &str = "@mikro-orm/mongodb";
const SQL: [&str; 10] = [
    "better-sqlite",
    "knex",
    "libsql",
    "mariadb",
    "mssql",
    "mysql",
    "oracledb",
    "postgresql",
    "sql",
    "sqlite",
];
const VERSION_DEFAULT: &str = "version-default";
const NOT_JOINED: &str = "not-joined";

static TEXT_OR_COMMENT: LazyLock<Regex> = LazyLock::new(|| {
    let source = concat!(
        r#"(?<text>'(?:[^'\\\n]|\\[^\n\r\u{2028}\u{2029}])*'|"(?:[^"\\\n]|\\[^\n\r\u{2028}\u{2029}])*""#,
        r"|`(?s:[^`\\]|\\.)*`)|(?s:/\*.*?\*/)|//[^\n\r\u{2028}\u{2029}]*"
    );
    Regex::new(source).expect("pattern")
});
static SETTING: LazyLock<Regex> = LazyLock::new(|| {
    let source = format!(r#"(?-u:\b)loadStrategy(?-u:\b)['"]?{SPACE}*(?:[:=]{SPACE}*(?<value>[^,;}}\n]*))?"#);
    Regex::new(&source).expect("pattern")
});
static JOINED: LazyLock<Regex> = LazyLock::new(|| {
    let source =
        format!(r#"^(?:'joined'|"joined"|`joined`|[A-Za-z0-9_]+\.JOINED)(?:{SPACE}+as{SPACE}+const)?{SPACE}*$"#);
    Regex::new(&source).expect("pattern")
});

#[derive(Clone, Copy, PartialEq)]
enum Driver {
    Unknown,
    Mongo,
    Sql,
    Several,
}

fn driver_of(listed: &Listed) -> Driver {
    let lists = |name: &str| listed.runtime.contains(name) || listed.development.contains(name);
    let sql = SQL.iter().any(|name| lists(&format!("@mikro-orm/{name}")));
    match (lists(MONGO), sql) {
        (true, true) => Driver::Several,
        (true, false) => Driver::Mongo,
        (false, true) => Driver::Sql,
        (false, false) => Driver::Unknown,
    }
}

fn driver_around(project: &Project, folder: &Path) -> Driver {
    let mut next = Some(folder.to_path_buf());
    while let Some(package) = next.and_then(|folder| nearest(&project.manifests, &folder)) {
        let driver = package.listed.as_ref().map_or(Driver::Unknown, driver_of);
        if driver != Driver::Unknown {
            return driver;
        }
        next = package.folder.parent().map(Path::to_path_buf);
    }
    Driver::Unknown
}

/// The values the configuration files beside the package give the strategy; empty for one without a value.
fn settings_in(folder: &Path) -> Vec<String> {
    let names = ["", "src/"].into_iter().flat_map(|inside| {
        ["ts", "js", "mjs", "cjs"].map(|extension| folder.join(format!("{inside}mikro-orm.config.{extension}")))
    });
    let mut settings = Vec::new();
    for file in names.filter(|file| file.is_file()) {
        let text = crate::engine::encoding::read_typescript(&file).unwrap_or_default();
        let code = TEXT_OR_COMMENT.replace_all(&text, "$text");
        let value = |found: regex::Captures| found.name("value").map_or("", |value| value.as_str()).to_string();
        settings.extend(SETTING.captures_iter(&code).map(value));
    }
    settings
}

fn strategy_in(project: &Project, folder: &Path) -> &'static str {
    let driver = driver_around(project, folder);
    if driver == Driver::Mongo {
        return "never-joined";
    }
    let Some(package) = nearest(&project.manifests, folder).filter(|package| package.listed.is_some()) else {
        return VERSION_DEFAULT;
    };
    let settings = settings_in(&package.folder);
    if settings.is_empty() {
        if driver == Driver::Several {
            NOT_JOINED
        } else {
            VERSION_DEFAULT
        }
    } else if settings.iter().all(|value| JOINED.is_match(value)) {
        "joined"
    } else {
        NOT_JOINED
    }
}

pub fn facts(asked: &Asked) -> Result<Vec<Fact>, String> {
    let folder = Path::new(asked.file).parent().unwrap_or(Path::new("/"));
    let strategy = asked
        .project
        .strategies
        .of(&folder.to_string_lossy(), || strategy_in(asked.project, folder));
    Ok(vec![("load-strategy", strategy.to_string())])
}
