//! The limits of a file and its folder: the lines of a file, the characters of a line and the files of a folder.
mod generated;
pub use generated::{has_header, has_marker};
mod wrapping;

use super::{LIMITS, Over, threshold};
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::{Entry, escape_glob};
use crate::project::identity::{Occurrences, hash};
use crate::project::js_trim;
use crate::project::rows::Row;
use generated::is_generated;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::HashMap;
use wrapping::{can_wrap, leading_comment_lines};

const TEST: &str = "test";
const SOURCE: &str = "source";
const FIXTURE_FOLDERS: [&str; 4] = ["fixtures", "__fixtures__", "__fixtures", "fixtures__"];

#[derive(Clone)]
pub struct File<'f> {
    pub path: &'f str,
    pub is_test: bool,
}

/// How many files each folder has, those of tests apart, in the order the first of them came.
#[derive(Default)]
pub struct Folders<'f> {
    known: HashMap<(&'f str, bool), usize>,
    counts: Vec<(&'f str, bool, usize)>,
}

impl<'f> File<'f> {
    fn kind(is_test: bool) -> &'static str {
        if is_test { TEST } else { SOURCE }
    }

    /// The folder of the file, `.` for the project's own.
    pub fn folder(&self) -> &'f str {
        self.path.rsplit_once('/').map_or(".", |(folder, _)| folder)
    }

    /// Whether the limits apply: not to the data of tests and to what a build writes.
    pub fn is_checked(&self) -> bool {
        let is_data = |path: &str| {
            let mut folders: Vec<&str> = path.split('/').collect();
            folders.pop();
            folders.iter().any(|folder| FIXTURE_FOLDERS.contains(folder))
        };
        let is_built = self.path.starts_with("build/generated/") || self.path.contains("/build/generated/");
        !is_built && !(self.is_test && is_data(self.path))
    }
}

impl<'f> Folders<'f> {
    pub fn count(&mut self, file: &File<'f>) {
        let key = (file.folder(), file.is_test);
        let at = *self.known.entry(key).or_insert_with(|| {
            self.counts.push((key.0, key.1, 0));
            self.counts.len() - 1
        });
        self.counts[at].2 += 1;
    }

    /// Each folder, the kind of its files and how many there are.
    pub fn each(&self) -> impl Iterator<Item = (&'f str, &'static str, usize)> {
        (self.counts.iter()).map(|(folder, is_test, files)| (*folder, File::kind(*is_test), *files))
    }
}

/// The lines of a text, without what ends them.
pub fn lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let ended = lines.len() - 1;
    for line in &mut lines[..ended] {
        *line = line.strip_suffix('\r').unwrap_or(line);
    }
    lines
}

fn line_count(text: &str) -> usize {
    let ends = text.bytes().filter(|byte| *byte == b'\n').count();
    ends + usize::from(!text.is_empty() && !text.ends_with('\n'))
}

/// Whether the line has more than `limit` characters as JavaScript counts them. A line has no more of them than bytes.
fn is_long(line: &str, limit: usize) -> bool {
    line.len() > limit && line.encode_utf16().count() > limit
}

struct Checked<'c> {
    thresholds: &'c Value,
    exceptions: &'c Exceptions,
}

impl Checked<'_> {
    fn threshold(&self, name: &str, default: usize) -> usize {
        threshold(self.thresholds, name, default)
    }

    fn too_many_lines(&self, file: &File, text: &str) -> Option<Row> {
        let known = &LIMITS.sizes.file_lines;
        let limit = if file.is_test {
            self.threshold("testFileLines", known.test_limit)
        } else {
            self.threshold("fileLines", known.limit.limit)
        };
        let value = line_count(text);
        let rule = &known.limit.rule;
        (value > limit && !self.exceptions.excepts(rule, &[file.path])).then(|| {
            Over {
                path: file.path,
                identity: format!("file-lines:{value}"),
                key: "file-lines".to_string(),
                value,
                limit,
                text: &known.limit.text,
                values: &[],
                advice: [None; 2],
                offered: Entry {
                    rule,
                    path: file.path,
                    ..Entry::default()
                },
            }
            .row()
        })
    }

    fn long_lines(&self, file: &File, text: &str) -> Vec<Row> {
        let known = &LIMITS.sizes.line_length;
        let limit = self.threshold("lineLength", known.limit);
        if !text.split('\n').any(|line| is_long(line, limit))
            || self.exceptions.excepts(&known.rule, &[file.path])
            || is_generated(text)
        {
            return Vec::new();
        }
        let lines = lines(text);
        let header = leading_comment_lines(&lines);
        let mut same = Occurrences::default();
        let long = lines.iter().enumerate().skip(header).filter_map(|(at, line)| {
            let value = line.chars().count();
            (is_long(line, limit) && value > limit && can_wrap(line, limit)).then_some((at, *line, value))
        });
        let row = |(at, line, value): (usize, &str, usize)| {
            let digest = hash(js_trim(line));
            let occurrence = same.next(&digest);
            Over {
                path: file.path,
                identity: format!("line:{digest}:occurrence:{occurrence}"),
                key: "long-line".to_string(),
                value,
                limit,
                text: &known.text,
                values: &[],
                advice: [None; 2],
                offered: Entry {
                    rule: &known.rule,
                    path: file.path,
                    ..Entry::default()
                },
            }
            .row()
            .line(at + 1)
        };
        long.map(row).collect()
    }

    fn full_folders(&self, files: &[&File]) -> Vec<Row> {
        let known = &LIMITS.sizes.folder_files;
        let limit = self.threshold("folderFiles", known.limit);
        let mut folders = Folders::default();
        (files.iter())
            .filter(|file| !self.exceptions.excepts(&known.rule, &[file.path, file.folder()]))
            .for_each(|file| folders.count(file));
        let row = |(folder, kind, value): (&str, &str, usize)| {
            let glob = match folder {
                "." => "*".to_string(),
                folder => format!("{}/*", escape_glob(folder)),
            };
            let mut row = Over {
                path: folder,
                identity: format!("folder-files:{kind}:{value}"),
                key: format!("folder-files:{kind}"),
                value,
                limit,
                text: &known.text,
                values: &[("kind", kind)],
                advice: [None; 2],
                offered: Entry {
                    rule: &known.rule,
                    glob: Some(&glob),
                    ..Entry::default()
                },
            }
            .row();
            row.ratchet.iter_mut().for_each(|ratchet| ratchet.path_is_folder = true);
            row
        };
        folders.each().filter(|(_, _, files)| *files > limit).map(row).collect()
    }
}

/// The findings on lines of files, then on characters of lines, then on files of folders.
pub fn rows<Text: AsRef<str>>(
    files: &[File],
    text: impl Fn(&str) -> Result<Text, String> + Sync,
    (thresholds, exceptions): (&Value, &Exceptions),
) -> Result<Vec<Row>, String> {
    let checked = Checked { thresholds, exceptions };
    let files: Vec<&File> = files.iter().filter(|file| file.is_checked()).collect();
    let read = files.par_iter().map(|file| {
        let text = text(file.path)?;
        let text = text.as_ref();
        Ok((checked.too_many_lines(file, text), checked.long_lines(file, text)))
    });
    let (of_files, of_lines): (Vec<_>, Vec<_>) = read.collect::<Result<Vec<_>, String>>()?.into_iter().unzip();
    let mut found: Vec<Row> = of_files.into_iter().flatten().collect();
    found.extend(of_lines.into_iter().flatten());
    found.extend(checked.full_folders(&files));
    Ok(found)
}
