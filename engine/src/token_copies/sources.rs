//! The files of a scan, as tokens. The program reads a file's tokens twice, once to count them; one time is enough,
//! since both readings differ only in the code that `ignorePattern` leaves out.
use super::settings::Settings;
use cpd_core::detect::PreparedSource;
use cpd_core::models::DetectionToken;
use cpd_finder::walker::walk;
use cpd_tokenizer::tokenizer::{TokenizeOptions, code_ignore_ranges, tokenize_format_to_detection};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Sources {
    pub read: Vec<Source>,
    /// The folders that names are given from, with their links resolved.
    pub roots: Vec<PathBuf>,
    /// The texts of files that are not on disk, by name.
    pub texts: HashMap<String, String>,
}

pub struct Source {
    pub lines: u64,
    pub tokens: PreparedSource,
}

struct Reader<'s> {
    settings: &'s Settings,
    options: TokenizeOptions,
    left_out: Vec<regex::Regex>,
}

impl<'s> Reader<'s> {
    fn new(settings: &'s Settings) -> Reader<'s> {
        let patterns = settings.ignore_pattern.iter();
        Reader {
            settings,
            options: settings.tokenizing(),
            left_out: patterns.filter_map(|pattern| regex::Regex::new(pattern).ok()).collect(),
        }
    }

    fn has_fitting_length(&self, text: &str) -> bool {
        let breaks = memchr::memchr_iter(b'\n', text.as_bytes()).count();
        let lines = breaks + usize::from(!text.is_empty() && !text.ends_with('\n'));
        lines >= self.settings.min_lines && self.settings.max_lines.is_none_or(|most| lines <= most)
    }

    /// The tokens of one file, or nothing when it is too short, too long or has too few of them to hold a copy.
    fn source(&self, name: String, format: &str, text: &str) -> Option<Source> {
        crate::engine::cancel::before_file();
        if !self.has_fitting_length(text) {
            return None;
        }
        let mut tokens = tokenize_format_to_detection(format, text, &self.options);
        let lines = tokens.iter().map(|token| token.start.line).max().unwrap_or(0);
        let enough = |tokens: &[DetectionToken]| tokens.len() >= self.settings.min_tokens;
        if !enough(&tokens) {
            return None;
        }
        let ranges = code_ignore_ranges(text, &self.left_out);
        tokens.retain(|token| {
            ranges
                .iter()
                .all(|[start, end]| token.range[0] >= *end || token.range[1] <= *start)
        });
        enough(&tokens).then(|| Source {
            lines: u64::from(lines),
            tokens: PreparedSource::from_detection_tokens(name, format.to_string(), &tokens),
        })
    }
}

fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// The folder that names below `path` are given from: the path itself, or the folder of a file.
fn root(path: &Path) -> PathBuf {
    let path = resolved(path);
    match path.parent() {
        Some(folder) if path.is_file() => folder.to_path_buf(),
        _ => path,
    }
}

/// The files that the settings' paths, patterns and the git ignore files leave.
pub fn on_disk(settings: &Settings) -> Sources {
    let reader = Reader::new(settings);
    let read = walk(&settings.walk())
        .into_par_iter()
        .filter_map(|file| {
            let text = String::from_utf8(std::fs::read(&file.path).ok()?).ok()?;
            reader.source(resolved(&file.path).to_string_lossy().into_owned(), &file.format, &text)
        })
        .collect();
    Sources {
        read,
        roots: settings.path.iter().map(|path| root(path)).collect(),
        texts: HashMap::new(),
    }
}

/// Texts by their names in the project, as if they lay in a folder that is scanned whole.
pub fn in_memory(settings: &Settings, texts: HashMap<String, String>) -> Sources {
    let (reader, ignored) = (Reader::new(settings), settings.ignored());
    let read = texts
        .par_iter()
        .filter_map(|(name, text)| {
            let format = settings.format_of(name, text.len())?;
            let kept = !ignored.is_match(Path::new(".").join(name));
            kept.then(|| reader.source(name.clone(), format, text)).flatten()
        })
        .collect();
    Sources {
        read,
        roots: Vec::new(),
        texts,
    }
}
