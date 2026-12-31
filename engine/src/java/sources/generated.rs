//! Whether a Java or Kotlin file was written by a program, as `adapters/generated/generated-sources.mts` decides.
use super::{configs, lexical};
use crate::project::limits::files::{has_header, has_marker};
use crate::project::patterns::js_regex;
use regex::Regex;
use serde::Deserialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const HEAD_BYTES: u64 = 16 * 1024;
const VENDORED: [&str; 5] = ["json-shade", "shaded", "vendored", "third_party", "thirdparty"];
const PACKAGE_ROOTS: [&str; 2] = ["java", "kotlin"];
const ANNOTATION_OWNERS: [&str; 13] = [
    r"org\.mapstruct\.ap\.",
    r"dagger\.",
    r"com\.google\.auto\.",
    r"org\.immutables\.",
    r"com\.querydsl\.",
    r"by gRPC proto compiler",
    r"org\.hibernate\.jpamodelgen\.",
    r"org\.openapitools\.codegen\.",
    r"io\.swagger\.codegen",
    r"org\.jooq\.codegen\.",
    r"com\.squareup\.",
    r"io\.micronaut\.",
    r"androidx\.room\.",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Roots {
    build_output: String,
}

static BUILD_OUTPUT: LazyLock<Regex> = LazyLock::new(|| {
    let roots = include_str!("../../../../languages/java/gradle/generated/generated-roots.json");
    let roots: Roots = serde_json::from_str(roots).expect("the roots of generated sources");
    js_regex(&roots.build_output, false)
});

static ANNOTATION: LazyLock<Regex> = LazyLock::new(|| {
    let owners = ANNOTATION_OWNERS.join("|");
    js_regex(
        &format!(
            r#"(?m)^[ \t]*@(?:(?:javax|jakarta)\.annotation\.(?:processing\.)?)?Generated\s*\([\s{{]*(?:value\s*=[\s{{]*)?"(?:{owners})"#
        ),
        false,
    )
});
static LOOKS_GENERATED: LazyLock<Regex> = LazyLock::new(|| {
    js_regex(
        r"(?:^|/)(?:generated|generated-sources|generated-test-sources|gen)/|(?:^|/)src/[^/]+/generated/",
        false,
    )
});
static FOREIGN_ORIGIN: LazyLock<Regex> = LazyLock::new(|| {
    js_regex(
        r"^Copyright \(C\) \d{4}(?:[-,] ?\d{4})* The Android Open Source Project$",
        true,
    )
});

fn is_vendored(file: &str) -> bool {
    let folders: Vec<&str> = file.split('/').collect();
    let folders = &folders[..folders.len().saturating_sub(1)];
    let vendored = folders.iter().position(|folder| VENDORED.contains(folder));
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
    has_header(text, |line| FOREIGN_ORIGIN.is_match(line))
        || ANNOTATION.is_match(text)
        || (LOOKS_GENERATED.is_match(file) && has_marker(text))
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
        if BUILD_OUTPUT.is_match(file)
            || is_vendored(file)
            || self.configured.iter().any(|prefix| file.starts_with(prefix.as_str()))
        {
            return Ok(true);
        }
        let path = self.root.join(file);
        Ok(path.exists() && has_marked_head(&head(&path)?, file))
    }
}
