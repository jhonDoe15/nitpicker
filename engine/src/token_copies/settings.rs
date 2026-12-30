//! What to scan. A setting that is left out has the default of the detector's library.
use cpd_finder::orchestrate::RunConfig;
use cpd_finder::walker::WalkConfig;
use cpd_tokenizer::formats::get_format_by_extension;
use cpd_tokenizer::tokenizer::{Mode, TokenizeOptions};
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const MEGABYTE: u64 = 1024 * 1024;
const UNITS: [(&str, u64); 7] = [
    ("gb", 1024 * MEGABYTE),
    ("g", 1024 * MEGABYTE),
    ("mb", MEGABYTE),
    ("m", MEGABYTE),
    ("kb", 1024),
    ("k", 1024),
    ("b", 1),
];

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The absolute folder that `path` starts from.
    pub project: PathBuf,
    pub path: Vec<PathBuf>,
    pattern: Option<String>,
    format: Vec<String>,
    ignore: Vec<String>,
    pub ignore_pattern: Vec<String>,
    pub ignore_case: bool,
    no_gitignore: bool,
    mode: String,
    pub min_tokens: usize,
    pub min_lines: usize,
    pub max_lines: Option<usize>,
    max_size: Option<String>,
    /// The share of copied lines, in percent, above which the scan fails.
    pub threshold: Option<f64>,
    pub renamed: Option<Renamed>,
}

/// The second scan, over the listed files with their names and values blanked.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Renamed {
    pub files: Vec<String>,
    pub min_tokens: usize,
    pub min_lines: usize,
}

impl Default for Settings {
    fn default() -> Settings {
        let usual = RunConfig::default();
        Settings {
            project: PathBuf::from("."),
            path: vec![PathBuf::from(".")],
            pattern: usual.pattern,
            format: usual.formats,
            ignore: usual.ignore,
            ignore_pattern: usual.code_ignore_patterns,
            ignore_case: usual.ignore_case,
            no_gitignore: usual.no_gitignore,
            mode: String::new(),
            min_tokens: usual.min_tokens,
            min_lines: usual.min_lines,
            max_lines: usual.max_lines,
            max_size: None,
            threshold: None,
            renamed: None,
        }
    }
}

/// `100kb` in bytes; nothing for a text the detector's program does not read as a size either.
fn bytes(size: &str) -> Option<u64> {
    let lower = size.trim().to_lowercase();
    let ends = |(end, unit): &(&str, u64)| Some((lower.strip_suffix(end)?, *unit));
    let (digits, unit) = UNITS.iter().find_map(ends).unwrap_or((&lower, 1));
    let number = digits.parse::<f64>().ok().filter(|number| *number >= 0.0)?;
    Some((number * unit as f64).round() as u64)
}

impl Settings {
    pub fn for_renamed(&self, renamed: &Renamed) -> Settings {
        Settings {
            pattern: None,
            min_tokens: renamed.min_tokens,
            min_lines: renamed.min_lines,
            renamed: None,
            ..self.clone()
        }
    }

    /// The largest file that is read. The default lives in the detector's program, not in its library.
    fn largest(&self) -> u64 {
        self.max_size.as_deref().and_then(bytes).unwrap_or(MEGABYTE)
    }

    pub fn walk(&self) -> WalkConfig {
        WalkConfig {
            paths: self.path.clone(),
            extensions: self.format.clone(),
            ignore_patterns: self.ignore.clone(),
            max_size: Some(self.largest()),
            no_gitignore: self.no_gitignore,
            pattern: self.pattern.clone(),
            ..WalkConfig::default()
        }
    }

    pub fn tokenizing(&self) -> TokenizeOptions {
        TokenizeOptions {
            ignore_case: self.ignore_case,
            ..TokenizeOptions::new(self.mode.parse::<Mode>().unwrap_or_default())
        }
    }

    /// The walker's glob set for `ignore`: each glob counts at any depth.
    pub fn ignored(&self) -> GlobSet {
        let mut globs = GlobSetBuilder::new();
        for glob in &self.ignore {
            let glob = glob.trim_start_matches('/');
            for glob in [Glob::new(glob), Glob::new(&format!("**/{glob}"))]
                .into_iter()
                .flatten()
            {
                globs.add(glob);
            }
        }
        globs.build().unwrap_or_default()
    }

    /// The format of a file that is no longer than the largest one and of a kind that is asked for.
    pub fn format_of(&self, file: &str, length: usize) -> Option<&'static str> {
        let extension = Path::new(file).extension()?.to_str()?;
        get_format_by_extension(extension).filter(|format| {
            length as u64 <= self.largest()
                && (self.format.is_empty() || self.format.iter().any(|asked| asked == format))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::bytes;

    #[test]
    fn a_size_is_read_as_the_program_reads_it() {
        let sizes = ["100kb", "1.5MB", " 2g ", "300", "12b", "100 kb", "-1k", "", "big"];
        let read = [
            Some(102_400),
            Some(1_572_864),
            Some(2_147_483_648),
            Some(300),
            Some(12),
            None,
            None,
            None,
            None,
        ];
        assert_eq!(sizes.map(bytes), read);
    }
}
