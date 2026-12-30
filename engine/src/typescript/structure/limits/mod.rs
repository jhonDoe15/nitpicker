//! The limits of a TypeScript or JavaScript project: the size of its functions, classes, files and folders, and what
//! else each of its files or packages has to have. Every file is parsed once for all of them.
mod classes;
mod functions;
mod parsed;
pub mod refused;
mod sizes;
mod stories;
#[cfg(test)]
mod tests;
mod workspaces;

use super::project::links::Links;
use crate::project::exceptions::Exceptions;
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use rayon::join;
use std::collections::HashSet;

/// What the analyzer finds before and after its rules over the modules of the project.
pub struct Found {
    pub before: Vec<Row>,
    pub after: Vec<Row>,
}

/// The source files of the project, the tests left out.
fn sources(project: &Project) -> Vec<&str> {
    let mut known = HashSet::new();
    let mut files = project.code_files(&project.layout.graph_roots);
    files.retain(|file| project.layout.is_source_file(file) && known.insert(*file));
    files
}

pub fn rows(project: &Project, links: &Links, exceptions: &Exceptions) -> Result<Found, String> {
    let sources = sources(project);
    let measured = functions::by_root(project);
    let files: HashSet<&str> = (sources.iter().copied())
        .chain(measured.iter().flat_map(|(_, files)| files.iter().copied()))
        .collect();
    let read = parsed::read(project, files.into_iter().collect())?;
    let ((functions, sizes), ((classes, scripts), (stories, after))) = join(
        || {
            join(
                || functions::rows(project, &measured, &read),
                || sizes::rows(project, exceptions),
            )
        },
        || {
            join(
                || {
                    join(
                        || classes::rows(project, (&sources, &read), links, exceptions),
                        || sizes::scripts(project, exceptions),
                    )
                },
                || {
                    join(
                        || stories::rows(project, &read, exceptions),
                        || workspaces::rows(project, exceptions),
                    )
                },
            )
        },
    );
    Ok(Found {
        before: [functions?, sizes?, classes, scripts, stories?].concat(),
        after: after?,
    })
}
