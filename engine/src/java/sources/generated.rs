//! Whether a Java or Kotlin file was written by a program, as `adapters/generated/generated-sources.mts` decides.
use super::configs;
use crate::project::limits::files::{has_header, has_marker};
use crate::project::patterns::js_regex;
use crate::typescript::lint_facts::lexical;
use regex::Regex;
use serde::Deserialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const HEAD_BYTES: u64 = 16 * 1024;
const PACKAGE_ROOTS: [&str; 2] = ["java", "kotlin"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Roots {
    build_output: String,
    generated_looking: String,
    vendored_folders: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Texts {
    annotation_owners: Vec<String>,
    foreign_origins: Vec<String>,
}

struct Rules {
    build_output: Regex,
    generated_looking: Regex,
    vendored: Vec<String>,
    annotation: Regex,
    foreign_origins: Vec<Regex>,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let roots = include_str!("../../../../languages/java/gradle/generated/generated-roots.json");
    let roots: Roots = serde_json::from_str(roots).expect("the roots of generated sources");
    let texts = include_str!("../../../../shared/limits/generator-texts.json");
    let texts: Texts = serde_json::from_str(texts).expect("the texts of generators");
    let owners = texts.annotation_owners.join("|");
    Rules {
        build_output: js_regex(&roots.build_output, false),
        generated_looking: js_regex(&roots.generated_looking, false),
        vendored: roots.vendored_folders,
        annotation: js_regex(
            &format!(
                r#"(?m)^[ \t]*@(?:(?:javax|jakarta)\.annotation\.(?:processing\.)?)?Generated\s*\([\s{{]*(?:value\s*=[\s{{]*)?"(?:{owners})"#
            ),
            false,
        ),
        foreign_origins: (texts.foreign_origins.iter())
            .map(|source| js_regex(source, true))
            .collect(),
    }
});

fn is_vendored(file: &str) -> bool {
    let folders: Vec<&str> = file.split('/').collect();
    let folders = &folders[..folders.len().saturating_sub(1)];
    let vendored = folders
        .iter()
        .position(|folder| RULES.vendored.iter().any(|name| name == folder));
    vendored.is_some_and(|at| !folders[..at].iter().any(|folder| PACKAGE_ROOTS.contains(folder)))
}

fn head(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(HEAD_BYTES).read_to_end(&mut bytes))
        .map_err(|problem| format!("cannot read {}: {problem}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn has_marked_head(text: &str, file: &str) -> bool {
    has_header(text, |line| {
        RULES.foreign_origins.iter().any(|origin| origin.is_match(line))
    }) || RULES.annotation.is_match(text)
        || (RULES.generated_looking.is_match(file) && has_marker(text))
}

pub struct Generated {
    root: PathBuf,
    configured: Vec<String>,
}

impl Generated {
    pub fn of(root: &Path) -> Result<Generated, String> {
        Ok(Generated {
            root: lexical(root),
            configured: configs::directories(&lexical(root))?,
        })
    }

    /// `file` is relative to the project root, with `/`.
    pub fn holds(&self, file: &str) -> Result<bool, String> {
        if !(file.ends_with(".java") || file.ends_with(".kt")) {
            return Ok(false);
        }
        if RULES.build_output.is_match(file)
            || is_vendored(file)
            || self.configured.iter().any(|prefix| file.starts_with(prefix.as_str()))
        {
            return Ok(true);
        }
        let path = self.root.join(file);
        Ok(path.exists() && has_marked_head(&head(&path)?, file))
    }
}
