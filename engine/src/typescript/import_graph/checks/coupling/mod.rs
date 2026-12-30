//! How the files of each source root depend on each other: numbers, and dependencies that point the wrong way.
mod folders;
mod places;
#[cfg(test)]
mod tests;

use super::view::View;
use crate::project::coupling::{self, Files, stability};
use crate::project::features::usage::{self, Importers};
use crate::project::features::{Face, Roles, typescript};
use crate::project::glob::Globs;
use crate::project::rows::Row;
use crate::project::{by_code_units, exceptions::Exceptions};
use crate::typescript::runner::Project;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::{PROJECT_ROOT, below_root};
use places::Outside;

/// Folders whose files stand in for others.
const STAND_INS: [&str; 4] = ["__mocks__", "__fixtures__", "fixtures", "stories"];
const STORIES: [&str; 1] = ["**/*.{stories,story}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}"];

/// Tells the code that ships from mocks, fixtures and stories.
struct Shipped(Globs);

impl Shipped {
    fn takes(&self, file: &str) -> bool {
        !file.split('/').any(|part| STAND_INS.contains(&part)) && !self.0.is_match(file)
    }
}

struct Check<'c, 'g> {
    view: &'c View<'g>,
    layout: &'c Layout,
    exceptions: Exceptions,
    shipped: Shipped,
    roles: Roles,
    /// The roles for the cycles between folders, which take the folders of features only from what the policy names.
    named_roles: Roles,
    outside: Outside,
}

impl Check<'_, '_> {
    fn is_shipped(&self, file: &str, root: &str) -> bool {
        (self.layout.is_source_file(file) || self.layout.is_source_under_root(file, root))
            && self.shipped.takes(below_root(file, root).unwrap_or(file))
    }

    fn shared_usage(&self, root: &str) -> Vec<Row> {
        let targets: Vec<(&str, Vec<&str>)> = self
            .view
            .files
            .iter()
            .filter(|file| self.is_shipped(file.source, root))
            .map(|file| {
                let targets = file.imports.iter().map(|import| self.outside.in_project(import.target));
                (file.source, targets.collect())
            })
            .collect();
        let mut importers = Importers::default();
        for (source, targets) in &targets {
            for target in targets {
                importers.add(source, target);
            }
        }
        let files: Vec<&str> = targets
            .iter()
            .map(|(file, _)| *file)
            .filter(|file| below_root(file, root).is_some())
            .collect();
        usage::rows(&files, &importers, (&self.roles, &self.exceptions))
    }

    fn rows(&self, root: &str) -> Vec<Row> {
        let mut names: Vec<&str> = self
            .view
            .files
            .iter()
            .map(|file| file.source)
            .filter(|file| self.layout.is_source_under_root(file, root))
            .collect();
        names.sort_by(|left, right| by_code_units(left, right));
        let places = places::places(&names, &self.roles, root);
        let mut edges = self.view.edges(root);
        edges.retain(|edge| places.places.contains_key(edge.source) && places.places.contains_key(edge.target));
        let files = Files { names, edges };
        let packages = coupling::packages(&files, |file| places::package_of(file, root));
        let mut rows = coupling::summary_rows(&files, packages.len());
        rows.extend(coupling::file_rows(&files));
        rows.extend(coupling::package_rows(&packages));
        rows.extend(stability::rows(&files, &places));
        rows.extend(self.shared_usage(root));
        rows.extend(folders::rows(
            &files,
            &self.named_roles,
            (&self.exceptions, &self.shipped),
        ));
        rows
    }
}

/// The findings of each source root that exists. With several, those of a whole root say which.
pub fn findings(view: &View, project: &Project) -> Result<Vec<Row>, String> {
    let (policy, layout) = (&project.policy, &project.layout);
    let named = crate::project::features::FeatureLayout::read(policy.at(&["layout"]))?;
    let check = Check {
        view,
        layout,
        exceptions: project.exceptions()?,
        shipped: Shipped(Globs::new(&STORIES)?),
        roles: Roles::new(&typescript::layout_of(policy, layout)?, Face::TypeScript)?,
        named_roles: Roles::new(&named, Face::TypeScript)?,
        outside: Outside::new(view, &project.root)?,
    };
    let roots = project.existing_roots(&layout.source_roots);
    let several = roots.len() > 1;
    let mut found = Vec::new();
    for root in roots {
        let mut rows = check.rows(root);
        for row in rows.iter_mut().filter(|row| several && row.path == PROJECT_ROOT) {
            row.identity = format!("{root}|{}", row.identity);
        }
        found.append(&mut rows);
    }
    Ok(found)
}
