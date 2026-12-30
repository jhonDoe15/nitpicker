//! How deep the folders of a project may go.
use super::files::{File, Folders};
use super::{LIMITS, Over};
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::{Entry, escape_glob};
use crate::project::rows::Row;

/// How a language says it.
pub struct Wording<'w> {
    pub subject: &'w str,
    /// The folder the levels are counted from.
    pub below: &'w str,
    pub advice: &'w str,
}

/// The folders of files that are deeper than `limit`. `depth` gives how deep the folder of a file is, `None` for one
/// that is not counted.
pub fn rows(
    files: &[File],
    (limit, wording): (usize, &Wording),
    exceptions: &Exceptions,
    depth: impl Fn(&str) -> Option<usize>,
) -> Vec<Row> {
    let known = &LIMITS.sizes.folder_depth;
    let mut folders = Folders::default();
    for file in files.iter().filter(|file| file.is_checked()) {
        if !exceptions.excepts(&known.rule, &[file.path, file.folder()])
            && depth(file.path).is_some_and(|depth| depth > limit)
        {
            folders.count(file);
        }
    }
    let row = |(folder, kind, files): (&str, &str, usize)| {
        let value = depth(&format!("{folder}/_"))?;
        let glob = format!("{}/**", escape_glob(folder));
        let mut row = Over {
            path: folder,
            identity: format!("folder-depth:{kind}:{value}"),
            key: format!("folder-depth:{kind}"),
            value,
            limit,
            text: &known.text,
            values: &[
                ("subject", wording.subject),
                ("below", wording.below),
                ("advice", wording.advice),
            ],
            advice: [None; 2],
            offered: Entry {
                rule: &known.rule,
                glob: Some(&glob),
                ..Entry::default()
            },
        }
        .row();
        row.ratchet.iter_mut().for_each(|ratchet| {
            ratchet.path_is_folder = true;
            ratchet.folder_files = Some(files);
        });
        Some(row)
    };
    folders.each().filter_map(row).collect()
}
