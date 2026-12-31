use regex::{Regex, RegexSet};
use serde::Deserialize;
use std::sync::LazyLock;

const GLOBAL_NAMES: [&str; 20] = [
    r"^nitpicker\.",
    r"^package(?:-lock)?\.json$",
    r"^npm-shrinkwrap\.json$",
    r"^(?:yarn\.lock|pnpm-lock\.yaml|pnpm-workspace\.yaml|bun\.lockb?)$",
    r"^\.(?:npmrc|yarnrc(?:\.yml)?|nvmrc|node-version|tool-versions|python-version)$",
    r"^[jt]sconfig(?:[.-][^/]*)?\.json$",
    r"^(?:pyproject\.toml|setup\.py|setup\.cfg|tox\.ini|pytest\.ini|mypy\.ini|\.mypy\.ini|\.coveragerc)$",
    r"^\.?(?:ruff|pyrightconfig|importlinter|pylintrc)(?:\.[^/]*)?$",
    r"^(?:requirements|constraints)[^/]*\.(?:txt|in)$",
    r"^(?:Pipfile|Pipfile\.lock|poetry\.lock|uv\.lock|pdm\.lock|MANIFEST\.in)$",
    r"^go\.(?:mod|sum|work|work\.sum)$",
    r"^(?:\.golangci[^/]*|staticcheck\.conf)$",
    r"^(?:[^/]*\.gradle(?:\.kts)?|gradle\.properties|gradle\.lockfile|libs\.versions\.toml)$",
    r"^(?:gradlew|gradlew\.bat|mvnw|mvnw\.cmd|pom\.xml)$",
    r"^(?:Makefile|justfile)$",
    r"^\.?(?:eslintrc|eslint\.config|prettierrc|prettier\.config|prettierignore|eslintignore)(?:\.[^/]*)?$",
    r"^\.?(?:editorconfig|jscpd|knip|dependency-cruiser|stryker|stryker\.conf|babelrc|babel\.config)(?:\.[^/]*)?$",
    r"^(?:vitest|jest|vite|c8rc|nycrc|mocharc)(?:\.[^/]*)?\.(?:[cm]?[jt]s|json|ya?ml|jsonc)$",
    r"^\.(?:c8rc|nycrc|mocharc)(?:\.[^/]*)?$",
    r"^(?:detekt|ktlint|checkstyle|pmd|spotbugs)[^/]*\.(?:xml|ya?ml|conf)$",
];
const CODE_FOLDERS: &str = "src source lib main test tests __tests__ spec specs fixtures __fixtures__ testdata testing \
                            resources e2e __snapshots__ __mocks__ assets public static examples samples data templates";

static GLOBAL: LazyLock<RegexSet> = LazyLock::new(|| RegexSet::new(GLOBAL_NAMES).expect("regex"));
static INERT: LazyLock<Regex> = LazyLock::new(|| {
    let names = "README|LICENSE|LICENCE|NOTICE|AUTHORS|CONTRIBUTORS|CODEOWNERS|CHANGELOG|CHANGES|HISTORY";
    Regex::new(&format!(r"(?i)^(?:{names})(?:\.(?:txt|rst))?$")).expect("regex")
});

#[derive(Deserialize)]
pub struct Inputs {
    scope: String,
    #[serde(default)]
    extensions: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Removed,
    Added,
    Modified,
}

pub struct Change<'a> {
    pub path: &'a str,
    pub kind: Kind,
}

fn split(file: &str) -> (Vec<&str>, &str) {
    let mut folders: Vec<&str> = file.split('/').collect();
    let name = folders.pop().unwrap_or_default();
    (folders, name)
}

fn is_global(file: &str) -> bool {
    let (folders, name) = split(file);
    folders
        .iter()
        .any(|folder| [".nitpicker", ".mvn", "gradle"].contains(folder))
        || folders.first() == Some(&"config")
        || GLOBAL.is_match(name)
}

fn extension(file: &str) -> String {
    let (_, name) = split(file);
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[dot + 1..].to_lowercase(),
        _ => String::new(),
    }
}

fn is_under(file: &str, root: &str) -> bool {
    root == "." || root.is_empty() || file.starts_with(&format!("{root}/")) || file.contains(&format!("/{root}/"))
}

fn is_inert(file: &str, roots: &[String], images: bool) -> bool {
    let (folders, name) = split(file);
    let code = |folder: &&str| CODE_FOLDERS.split(' ').any(|known| known == *folder);
    if folders.iter().any(code) || roots.iter().any(|root| is_under(file, root)) {
        return false;
    }
    let extension = extension(file);
    ["md", "markdown"].contains(&extension.as_str())
        || (images && ["png", "jpg", "jpeg", "gif", "webp", "ico", "bmp"].contains(&extension.as_str()))
        || INERT.is_match(name)
}

fn is_source(inputs: &Inputs, file: &str) -> bool {
    let (_, name) = split(file);
    let extension = extension(file);
    name.starts_with('.') || extension.is_empty() || inputs.extensions.contains(&extension)
}

pub fn touches(
    inputs: Option<&Inputs>,
    change: &Change,
    roots: &[String],
    reads_content: &mut impl FnMut(&Change) -> bool,
) -> bool {
    let file = change.path;
    let Some(inputs) = inputs else {
        return true;
    };
    if inputs.scope == "everything" || is_global(file) {
        return true;
    }
    if !is_inert(file, roots, inputs.scope != "execution") {
        return inputs.scope != "sources" || is_source(inputs, file);
    }
    inputs.scope == "repository" && reads_content(change)
}

#[cfg(test)]
mod tests {
    use super::{Change, Inputs, Kind, touches};

    #[test]
    fn documentation_is_read_only_by_the_repository_checks() {
        let inputs = |scope: &str| Inputs {
            scope: scope.to_string(),
            extensions: vec!["ts".to_string()],
        };
        let change = |path| Change {
            path,
            kind: Kind::Modified,
        };
        let touched = |scope, path| touches(Some(&inputs(scope)), &change(path), &[], &mut |_| true);
        assert!(!touched("execution", "docs/usage.md"));
        assert!(touched("repository", "docs/usage.md"));
        assert!(touched("execution", "src/notes.md"));
        assert!(touched("sources", "gradle/libs.versions.toml"));
        assert!(!touched("sources", "Main.java"));
    }
}
