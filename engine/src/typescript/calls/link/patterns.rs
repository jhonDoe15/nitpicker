use super::exports::{Project, Target};
use std::path::Path;

const CODE: [&str; 13] =
    ["js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte", "astro", "mdx", "*"];

fn without_code_ending(path: &str) -> &str {
    path.rsplit_once('.').filter(|(_, ending)| CODE.contains(ending)).map_or(path, |(stem, _)| stem)
}

/// Whether a file can end the way the pattern does after its last open part.
fn ends_as(file: &str, pattern: &str) -> bool {
    let end = pattern.rsplit('*').next().unwrap_or_default();
    let end = without_code_ending(end);
    let stem = without_code_ending(file);
    let folder = stem.strip_suffix("/index").unwrap_or(stem);
    end.contains(['{', '(', '[']) || stem.ends_with(end) || folder.ends_with(end)
}

impl Project<'_> {
    /// The files a path with open parts (`*`) can load: those under its fixed start that end as it does.
    pub fn under(&self, from: usize, pattern: &str) -> Vec<usize> {
        let prefix = pattern.split('*').next().unwrap_or_default();
        let fits: Box<dyn Fn(&str) -> bool> = if prefix.trim_start_matches('!').starts_with(['.', '/']) {
            let start = self.relative(from, prefix);
            Box::new(move |file| file.starts_with(&start))
        } else {
            if matches!(self.target(from, prefix.trim_end_matches('/')), Target::Library) {
                return Vec::new();
            }
            let rest = prefix.split_once('/').map_or(prefix, |(_, rest)| rest).to_string();
            Box::new(move |file| file.contains(&rest))
        };
        (0..self.files.len())
            .filter(|at| {
                let file = self.files[*at].file.as_str();
                fits(file) && ends_as(file, pattern)
            })
            .collect()
    }

    fn relative(&self, from: usize, prefix: &str) -> String {
        let folder = Path::new(&self.files[from].file).parent().unwrap_or(Path::new(""));
        let mut parts: Vec<&str> = folder.to_str().unwrap_or_default().split('/').filter(|p| !p.is_empty()).collect();
        if prefix.starts_with('/') {
            parts.clear();
        }
        for part in prefix.split('/') {
            match part {
                "." | "" | "!." => {}
                ".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }
        parts.join("/")
    }
}
