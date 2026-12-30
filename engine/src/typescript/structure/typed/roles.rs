//! What each file of the program is to the checks: code that ships or support, and whether its declarations are judged.
use super::workspace::places::{Places, extension};
use super::workspace::{Package, Workspace};
use crate::engine::collation::locale_compare;
use crate::project::glob::Globs;
use crate::typescript::runner::layout::Layout;
use crate::typescript::sibling_files::text::relative;
use crate::typescript::typed::sources::is_declaration_file;
use crate::typescript::typed::{design, unused_api};
use rayon::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

/// Folders of code that only tests and Storybook run, and the stories themselves.
static SUPPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|/)(?:\.storybook|test-support)/|\.(?:stories|story)\.(?:[cm]?[jt]s|[jt]sx)$").expect("a pattern")
});
static GENERATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)@generated|auto-?generated|generated (?:by|from|file)|do not (?:edit|modify)").expect("a pattern")
});
const HEADER_UNITS: usize = 1000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Production,
    Support,
}

pub struct File<'w> {
    /// Its absolute name, and that from the project's folder.
    pub name: &'w str,
    pub path: String,
    pub role: Role,
    pub inside: bool,
    pub owner: Option<&'w Package>,
}

/// The files of a program in its order, without declaration files.
pub struct Files<'w> {
    pub files: Vec<File<'w>>,
    layout: &'w Layout,
}

/// Also the types of a file that is not code, such as `theme.d.css.ts`.
fn is_declaration(name: &str) -> bool {
    let described = name.strip_suffix(".ts").and_then(|stem| stem.rsplit_once('.'));
    is_declaration_file(name) || described.is_some_and(|(stem, kind)| stem.ends_with(".d") && !kind.contains('/'))
}

fn is_support(path: &str, layout: &Layout) -> bool {
    layout.is_test_file(path) || layout.is_test_fixture(&format!("/{path}"), "") || SUPPORT.is_match(path)
}

fn is_generated(file: &str) -> bool {
    let bytes = std::fs::read(file).unwrap_or_default();
    let text = crate::engine::encoding::typescript_lossy(&bytes);
    let mut units = 0;
    let header = text.char_indices().find(|(_, character)| {
        units += character.len_utf16();
        units > HEADER_UNITS
    });
    GENERATED.is_match(&text[..header.map_or(text.len(), |(at, _)| at)])
}

impl<'w> Files<'w> {
    pub fn of(names: &'w [String], places: &Places<'w>, workspace: &'w Workspace) -> Files<'w> {
        let root = &places.root;
        let layout: &'w Layout = &places.project().layout;
        let read = |name: &'w String| {
            let owner = workspace.owner(name);
            let path = relative(root, name);
            let inside = !path.starts_with("..");
            let in_package = owner.is_some_and(|package| is_support(&relative(&package.dir, name), layout));
            let is_support = in_package || ((inside || owner.is_none()) && is_support(&path, layout));
            File {
                name,
                path,
                role: if is_support { Role::Support } else { Role::Production },
                inside,
                owner,
            }
        };
        let sources = names.par_iter().filter(|name| !is_declaration(name));
        Files {
            files: sources.map(read).collect(),
            layout,
        }
    }

    fn is_owned(&self, file: &File) -> bool {
        file.inside && file.role == Role::Production && self.layout.is_source_file(&file.path)
    }

    /// What the check of unused options and props is told of each file.
    pub fn unused_api(&self, react: bool) -> unused_api::Input {
        let is_analyzed = |path: &str| extension(path).contains("ts") || self.layout.javascript;
        let files = self.files.par_iter().map(|file| {
            let given = unused_api::FileInput {
                role: match file.role {
                    Role::Production => "production",
                    Role::Support => "support",
                }
                .to_string(),
                package_dir: file.owner.map(|package| package.dir.clone()),
                ownable: self.is_owned(file) && is_analyzed(&file.path),
            };
            (file.name.to_string(), given)
        });
        unused_api::Input {
            react,
            files: files.collect(),
        }
    }

    /// The files whose design is judged, in the order facts are reported in.
    pub fn designed(&self, framework_defaults: &[String]) -> Result<Vec<(String, design::FileInput)>, String> {
        let defaults = Globs::new(framework_defaults)?;
        let owned = |file: &&File| {
            self.is_owned(file) && !self.layout.is_generated_path(&file.path) && !is_generated(file.name)
        };
        let mut found: Vec<&File> = self.files.par_iter().filter(owned).collect();
        found.par_sort_by(|left, right| locale_compare(left.name, right.name));
        let given = found.into_iter().map(|file| {
            let input = design::FileInput {
                framework_default: defaults.is_match(&file.path),
                path: file.path.clone(),
            };
            (file.name.to_string(), input)
        });
        Ok(given.collect())
    }
}
