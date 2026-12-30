//! Which files of a feature the rest of the project may use, by language.
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

static INDEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^index\.[cm]?[jt]sx?$").expect("a file name"));

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Python,
    Jvm,
    Go,
    TypeScript,
    Rust,
}

/// Whether the file is the module its folder is named after.
fn is_folder_module(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    ["mod.rs", "lib.rs", "main.rs"].contains(&name)
}

/// How many names lead from the feature to the Rust module of a file below it.
fn rust_depth(inside: &str) -> usize {
    let inside = inside.strip_prefix("src/").unwrap_or(inside);
    let module = if is_folder_module(inside) {
        inside.rsplit_once('/').map_or("", |(folder, _)| folder)
    } else {
        inside.strip_suffix(".rs").unwrap_or(inside)
    };
    if module.is_empty() {
        0
    } else {
        module.split('/').count()
    }
}

impl Face {
    /// The file whose folders say where the module is: a Rust module belongs into the folder it is named after.
    pub(super) fn place(self, file: &str) -> Cow<'_, str> {
        match file.strip_suffix(".rs") {
            Some(module) if self == Face::Rust && !is_folder_module(file) => Cow::Owned(format!("{module}/mod.rs")),
            _ => Cow::Borrowed(file),
        }
    }

    /// Whether the file is public, by its path below the feature's folder.
    pub(super) fn is_public(self, inside: &str) -> bool {
        if self == Face::Rust {
            return rust_depth(inside) <= 1;
        }
        !inside.contains('/')
            && match self {
                Face::Python => ["__init__.py", "__init__.pyi"].contains(&inside) || !inside.starts_with('_'),
                Face::TypeScript => INDEX.is_match(inside),
                _ => true,
            }
    }

    pub(super) fn describe(self, directory: &str) -> String {
        match self {
            Face::Python => format!(
                "{directory}/__init__.py (re-export names or sub-packages there) or a module directly in {directory}/ \
                 not starting with \"_\""
            ),
            Face::Jvm => format!("a class directly in {directory}/"),
            Face::Go => format!("the package directly in {directory}/"),
            Face::TypeScript => format!("{directory}/index.ts"),
            Face::Rust => format!("the root module of {directory} or a module directly under it"),
        }
    }
}
