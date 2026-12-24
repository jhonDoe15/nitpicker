use super::Verdicts;
use super::exports::{Project, package_of};
use super::patterns::{ends_as, without_code_ending};
use crate::typescript::calls::scan::Scanned;
use crate::typescript::context::module::Export;
use std::path::{Path, PathBuf};

const REASON: &str = "imported by a file outside the project";

/// The listed files an import of a file outside them stands for.
fn targets(project: &Project, containing: &Path, source: &str) -> Vec<usize> {
    if source.contains('*') {
        return project.under(containing, source);
    }
    if let Some(found) = project.followed(containing, source).filter(|found| !found.is_empty()) {
        return found;
    }
    let ending = |end: &str, whole: bool| -> Vec<usize> {
        let end = without_code_ending(end);
        let fits = |file: &str| {
            let stem = without_code_ending(file);
            if whole { stem == end || stem.strip_suffix("/index") == Some(end) } else { ends_as(file, end) }
        };
        (0..project.files.len()).filter(|at| fits(&project.files[*at].file)).collect()
    };
    if source.starts_with(['.', '/']) {
        return project.within(containing, source).map(|path| ending(&path, true)).unwrap_or_default();
    }
    let name = package_of(source);
    match source.strip_prefix(&name).and_then(|rest| rest.strip_prefix('/')) {
        Some(rest) if project.own.contains_key(&name) => {
            let last = rest.rsplit('/').next().unwrap_or(rest);
            ending(&format!("/{last}"), false)
        }
        _ => Vec::new(),
    }
}

fn located(project: &Project, file: &str) -> PathBuf {
    let path = project.request.project.join(file);
    path.parent()
        .and_then(|folder| folder.canonicalize().ok())
        .and_then(|folder| Some(folder.join(path.file_name()?)))
        .unwrap_or(path)
}

/// Leaves open the calls of every function that a file outside the listed ones takes.
pub(super) fn refuse(project: &Project, scripts: &[Scanned], verdicts: &mut Verdicts) {
    for script in scripts {
        let containing = located(project, &script.file);
        let imports = script.imports.iter().map(|import| (import.source.as_str(), import.imported.as_deref()));
        let passed = script.exports.iter().filter_map(|export| match export {
            Export::From { imported, source, .. } => Some((source.as_str(), imported.as_deref())),
            Export::Local { .. } => None,
        });
        let loaded = script.loaded.iter().map(|source| (source.as_str(), None));
        for (source, name) in imports.chain(passed).chain(loaded) {
            for at in targets(project, &containing, source) {
                let taken = match name {
                    Some(name) => match project.namespace(at, name) {
                        Some(whole) => whole.iter().flat_map(|at| project.all_shown(*at)).collect(),
                        None => project.function(at, name).into_iter().collect(),
                    },
                    None => project.all_shown(at),
                };
                for function in taken {
                    verdicts.refuse(function, REASON);
                }
            }
        }
    }
}
