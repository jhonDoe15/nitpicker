use super::exports::{Project, Target};
use std::path::{Component, Path};

const CODE: [&str; 12] = [
    "js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte", "astro", "mdx",
];
/// Aliases that by custom stand for the source folder.
const ROOTS: [&str; 4] = ["@", "~", "@@", "~~"];

pub(super) fn without_code_ending(path: &str) -> &str {
    path.rsplit_once('.')
        .filter(|(_, ending)| CODE.contains(ending))
        .map_or(path, |(stem, _)| stem)
}

/// Whether a file, named with or without its `index`, ends in the given text.
pub(super) fn ends_as(file: &str, end: &str) -> bool {
    let stem = without_code_ending(file);
    stem.ends_with(end) || stem.strip_suffix("/index").is_some_and(|folder| folder.ends_with(end))
}

/// The files a path with open parts may load.
enum Start {
    /// Those whose path starts so.
    At(String),
    /// Those with such a folder anywhere, for an alias that is not known.
    Below(String),
    /// Any, so only the end of the path tells.
    Open,
    Nowhere,
}

/// A path without `.` and `..`, keeping an unfinished last part.
fn plain(path: &Path) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(name) => parts.push(name.to_str().unwrap_or_default()),
            _ => {}
        }
    }
    parts.join("/")
}

impl Project<'_> {
    /// Where a path written in `containing` leads, from the project's folder, or nothing when it leaves the project.
    pub(super) fn within(&self, containing: &Path, path: &str) -> Option<String> {
        let folder = containing.parent()?;
        let inside = plain(folder);
        let project = plain(self.request.project);
        let whole = match path.strip_prefix('/') {
            Some(rest) if format!("{inside}/").starts_with(&format!("{project}/")) => format!("{project}/{rest}"),
            Some(_) => return None,
            None => plain(&folder.join(path)),
        };
        let whole = if path.ends_with('/') && !whole.ends_with('/') {
            format!("{whole}/")
        } else {
            whole
        };
        whole.strip_prefix(&format!("{project}/")).map(str::to_string)
    }

    fn start(&self, containing: &Path, prefix: &str) -> Start {
        if prefix.is_empty() || prefix == "/" {
            return Start::Open;
        }
        if prefix.starts_with(['.', '/']) {
            let project = format!("{}/", plain(self.request.project));
            let above = || project.starts_with(&plain(&containing.with_file_name(prefix)));
            return match self.within(containing, prefix) {
                Some(start) => Start::At(start),
                None if above() => Start::Open,
                None => Start::Nowhere,
            };
        }
        let own = self.own.iter().find_map(|(name, folder)| {
            let rest = prefix.strip_prefix(name.as_str())?.strip_prefix('/')?;
            Some(if folder.is_empty() {
                rest.to_string()
            } else {
                format!("{folder}/{rest}")
            })
        });
        if let Some(start) = own {
            return Start::At(start);
        }
        let (head, rest) = prefix.split_once('/').unwrap_or((prefix, ""));
        if prefix.contains(':') || self.is_library(containing, prefix.trim_end_matches('/')) {
            Start::Nowhere
        } else if !rest.is_empty() {
            Start::Below(rest.to_string())
        } else if ROOTS.contains(&head) && prefix.contains('/') {
            Start::At(String::new())
        } else {
            Start::Below(prefix.to_string())
        }
    }

    fn is_library(&self, containing: &Path, source: &str) -> bool {
        let relative = containing
            .strip_prefix(self.request.project)
            .ok()
            .and_then(Path::to_str);
        let from = relative.and_then(|file| self.at.get(file));
        from.is_some_and(|from| matches!(self.target(*from, source), Target::Library))
    }

    /// The files a path with open parts (`*`) can load: those under its fixed start that end as it does.
    pub fn under(&self, containing: &Path, pattern: &str) -> Vec<usize> {
        let (prefix, _) = pattern.split_once('*').unwrap_or((pattern, ""));
        let end = without_code_ending(pattern.rsplit('*').next().unwrap_or_default());
        let start = self.start(containing, prefix);
        let fits = |file: &str| match &start {
            Start::At(start) => file.starts_with(start.as_str()),
            Start::Below(folder) => file.starts_with(folder.as_str()) || file.contains(&format!("/{folder}")),
            Start::Open => end.contains(char::is_alphanumeric),
            Start::Nowhere => false,
        };
        let matching = |at: &usize| fits(&self.files[*at].file) && ends_as(&self.files[*at].file, end);
        (0..self.files.len()).filter(matching).collect()
    }
}
